//! Tache periodique interne de l'audit etendu (T-02-13).
//!
//! Une seule tache `tokio::spawn`, lancee au demarrage depuis `main.rs`, boucle
//! sur `tokio::time::interval(scheduler_interval_secs)`. A chaque tick (logique
//! extraite dans [`run_tick`], testable sans boucle ni socket) :
//!
//! 1. CLOTURE : chaque campagne `open` dont [`trigger::should_close`] est vrai
//!    (au moins 3 reponses OU 7 jours ecoules) passe `closed` via
//!    [`trigger::close_and_mark`].
//! 2. RAPPORT : chaque campagne `closed` voit son rapport etendu genere
//!    (`render_extended_pdf`), un token de partage persiste (`report::token` +
//!    colonne `campaign.report_token`, migration 0006), puis un email envoye au
//!    commanditaire avec le lien `{base_url}/rapport-etendu/{token}`. Le
//!    `report_sent_at` n'est pose QUE si l'envoi reussit (graceful degradation :
//!    un envoi echoue laisse la campagne `closed`, rejouee au tick suivant).
//! 3. PURGE RGPD : [`purge::purge_expired`] efface le nominatif a J+30.
//!
//! Defensif : une erreur sur une campagne est tracee en `error!` et n'interrompt
//! ni le traitement des autres campagnes ni la boucle. Le `now` vient de
//! `Utc::now()`. Voir `specs/02-multi-respondent/plan.md`, "Declenchement differe".

use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::error::AppResult;
use crate::extended::campaign::{self, Campaign, CampaignState};
use crate::extended::consensus::compute_consensus;
use crate::extended::verbatim::extract_verbatims;
use crate::extended::{purge, response, trigger};
use crate::i18n::{Catalog, Locale};
use crate::models::Assessment;
use crate::report::charts::{ChartTheme, DimensionLabels};
use crate::report::extended_charts::heatmap_svg;
use crate::report::pdf::render_extended_pdf;
use crate::report::{ExtendedReportData, ReportData};
use crate::scoring::benchmark::median_scores_for;
use crate::{scoring, AppState};

/// Bilan d'un tick du scheduler. Sert aux tests et au log de fin de tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickReport {
    /// Nombre de campagnes passees `open -> closed` durant ce tick.
    pub closed: usize,
    /// Nombre de rapports etendus generes et envoyes (campagnes `report_sent`).
    pub reports_sent: usize,
    /// Nombre de campagnes purgees (RGPD J+30).
    pub purged: u64,
}

/// Lance la tache de fond du scheduler. Appelee une fois au demarrage.
///
/// La tache est detachee (`tokio::spawn`) et ne bloque jamais l'amorcage du
/// serveur. Elle ne s'arrete pas d'elle-meme : elle vit le temps du process.
pub fn spawn_scheduler(state: AppState) {
    let interval_secs = state.config.scheduler_interval_secs.max(1);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
        tracing::info!(interval_secs, "scheduler de l'audit etendu demarre");
        loop {
            ticker.tick().await;
            let now = Utc::now();
            match run_tick(&state, now).await {
                Ok(report) => {
                    if report.closed > 0 || report.reports_sent > 0 || report.purged > 0 {
                        tracing::info!(
                            closes = report.closed,
                            rapports = report.reports_sent,
                            purges = report.purged,
                            "tick du scheduler termine"
                        );
                    }
                }
                Err(e) => {
                    // Une erreur globale du tick (improbable, les erreurs par
                    // campagne sont deja avalees) ne tue pas la boucle.
                    tracing::error!(erreur = %e, "tick du scheduler en echec, boucle preservee");
                }
            }
        }
    });
}

/// Execute un tick complet : cloture, rapports, purge. Renvoie le bilan.
///
/// Defensif : chaque campagne est traitee independamment. Une erreur sur l'une
/// est tracee et n'empeche pas les autres. Cette fonction est appelee par la
/// boucle ET par les tests (sans boucle ni socket).
pub async fn run_tick(state: &AppState, now: DateTime<Utc>) -> AppResult<TickReport> {
    let mut report = TickReport::default();

    // 1. Cloture des campagnes ouvertes dont le critere est atteint.
    for campaign in campaign::list_by_state(&state.db, CampaignState::Open).await? {
        match close_one(state, &campaign, now).await {
            Ok(true) => report.closed += 1,
            Ok(false) => {}
            Err(e) => tracing::error!(
                campaign_id = %campaign.id,
                erreur = %e,
                "echec de cloture d'une campagne, campagnes suivantes preservees"
            ),
        }
    }

    // 2. Generation et envoi des rapports des campagnes closes.
    for campaign in campaign::list_by_state(&state.db, CampaignState::Closed).await? {
        match process_closed(state, &campaign, now).await {
            Ok(true) => report.reports_sent += 1,
            Ok(false) => {}
            Err(e) => tracing::error!(
                campaign_id = %campaign.id,
                erreur = %e,
                "echec de traitement d'une campagne close, campagnes suivantes preservees"
            ),
        }
    }

    // 3. Purge RGPD a J+30.
    report.purged = purge::purge_expired(state, now).await?;

    Ok(report)
}

/// Clot une campagne ouverte si le critere est atteint. Renvoie `true` si la
/// transition `open -> closed` a eu lieu durant cet appel.
async fn close_one(state: &AppState, campaign: &Campaign, now: DateTime<Utc>) -> AppResult<bool> {
    let counts = response::count_by_role(&state.db, &campaign.id).await?;
    let responses: usize = counts.values().map(|n| *n as usize).sum();
    let new_state = trigger::close_and_mark(&state.db, campaign, responses, now).await?;
    Ok(new_state == CampaignState::Closed && campaign.state == CampaignState::Open)
}

/// Traite une campagne `closed` selon un schema claim-then-send avec revert.
///
/// 1. Valide le pipeline (rendu du PDF etendu) sans encore rien persister.
/// 2. Genere le token de partage et son expiration.
/// 3. Reclame atomiquement la campagne (`campaign::claim_report`) : en une
///    requete, pose `report_sent`, `report_sent_at`, token et expiration sous
///    garde `state = 'closed'`. Si le claim est perdu (`false`), une autre
///    execution a deja traite ce rapport : on renvoie `Ok(false)` sans envoyer.
/// 4. Envoie l'email. En cas d'echec d'envoi, REVERT (`revert_report_claim`) :
///    la campagne redevient `closed` (rejouee au prochain tick) et aucun token de
///    partage vivant ne subsiste sans lien diffuse ; l'erreur est propagee.
///
/// Renvoie `true` si la campagne est passee `report_sent` et l'email envoye.
///
/// Graceful degradation : un echec de rendu, de claim ou d'envoi laisse la
/// campagne `closed` (sans `report_sent_at` ni token vivant), rejouee au prochain
/// tick. Le claim atomique evite par ailleurs le double envoi entre ticks
/// concurrents (futur multi-process).
async fn process_closed(
    state: &AppState,
    campaign: &Campaign,
    now: DateTime<Utc>,
) -> AppResult<bool> {
    let data = build_extended_report_data(state, campaign).await?;
    let pdf = render_extended_pdf(data, state.config.pdf_render_timeout()).await?;
    // Le PDF est rendu ici pour valider le pipeline et tracer sa taille ; il est
    // resservi a la demande par la route publique tokenisee (memes ingredients).
    tracing::debug!(
        campaign_id = %campaign.id,
        taille_pdf = pdf.len(),
        "rapport etendu genere"
    );

    let token = crate::report::token::generate();
    let expires_at = crate::report::token::report_link_expiry(now);

    // Claim atomique : pose l'etat report_sent + token sous garde state='closed'.
    // Un claim perdu signifie qu'une autre execution a deja traite ce rapport.
    if !campaign::claim_report(&state.db, &campaign.id, &token, expires_at, now).await? {
        tracing::debug!(
            campaign_id = %campaign.id,
            "rapport deja reclame par une autre execution, envoi ignore"
        );
        return Ok(false);
    }

    // Email au commanditaire. En cas d'echec, on annule le claim (la campagne
    // redevient closed, aucun token vivant ne subsiste) avant de propager l'erreur.
    if let Err(send_err) = send_report_email(state, campaign, &token).await {
        if let Err(revert_err) = campaign::revert_report_claim(&state.db, &campaign.id).await {
            tracing::error!(
                campaign_id = %campaign.id,
                erreur = %revert_err,
                "echec du revert du claim de rapport apres un envoi en echec"
            );
        }
        return Err(send_err);
    }

    Ok(true)
}

/// Assemble l'`ExtendedReportData` d'une campagne close.
///
/// Reutilise le pipeline solo (`ReportData::build` sur l'audit d'origine) puis y
/// greffe le consensus, les verbatims et la heatmap calcules a partir des
/// reponses agregees. Rendu epingle FR (decision d'alignement 2026-05-31).
async fn build_extended_report_data(
    state: &AppState,
    campaign: &Campaign,
) -> AppResult<ExtendedReportData> {
    let locale = Locale::Fr;

    let responses = response::list_by_campaign(&state.db, &campaign.id).await?;
    let consensus = compute_consensus(&responses);
    let verbatims = extract_verbatims(&responses);

    let labels = DimensionLabels::from_catalog(&Catalog::global().get(locale).report.dimensions);
    let svg = heatmap_svg(&consensus, &ChartTheme::light_paper(), &labels)?;

    let assessment = Assessment::load(&state.db, &campaign.assessment_id).await?;
    let score = scoring::compute(&assessment);
    let medians = median_scores_for(&assessment);
    let recs = scoring::recommendations(&assessment, &score, locale);

    let config = state.config.clone();
    let base = tokio::task::spawn_blocking(move || -> AppResult<ReportData> {
        ReportData::build(
            &config,
            &assessment,
            &score,
            &recs,
            medians.as_ref(),
            locale,
        )
    })
    .await
    .map_err(|e| {
        crate::error::AppError::Internal(anyhow::anyhow!(
            "echec du join spawn_blocking du rapport solo de base : {e}"
        ))
    })??;

    Ok(ExtendedReportData::assemble(
        base, &consensus, &verbatims, svg, locale,
    ))
}

/// Envoie au commanditaire l'email contenant le lien du rapport etendu.
///
/// Si la campagne n'a plus d'email commanditaire (cas anormal pour une campagne
/// close non purgee), on trace un avertissement et on renvoie `Ok(())` sans
/// bloquer. Le corps est minimal et FR (le rapport etendu n'a pas de gabarit
/// email dedie en V1, reuse du chrome d'invitation evitee pour ne pas tromper).
async fn send_report_email(state: &AppState, campaign: &Campaign, token: &str) -> AppResult<()> {
    let Some(to) = campaign.commissioner_email.clone() else {
        tracing::warn!(
            campaign_id = %campaign.id,
            "campagne close sans email commanditaire, envoi du rapport ignore"
        );
        return Ok(());
    };

    let link = format!("{}/rapport-etendu/{}", state.config.base_url, token);
    let msg = crate::email::OutgoingEmail {
        to,
        from: state.config.email_from.clone(),
        reply_to: state.config.email_reply_to.clone(),
        subject: "Votre rapport d'audit AI etendu est pret".to_string(),
        html_body: format!(
            "<p>Bonjour,</p><p>Le rapport d'audit AI etendu de votre entreprise est pret.</p>\
             <p><a href=\"{link}\">Consulter le rapport</a></p>\
             <p>L'equipe Lunatech AI Audit</p>"
        ),
        text_body: format!(
            "Bonjour,\n\nLe rapport d'audit AI etendu de votre entreprise est pret.\n\
             Consulter le rapport : {link}\n\nL'equipe Lunatech AI Audit"
        ),
    };

    state.email.send(&msg).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::email::StubProvider;
    use crate::extended::campaign;
    use crate::extended::invitation::{self, Role};
    use crate::extended::response;
    use chrono::Duration;
    use serde_json::json;
    use std::sync::Arc;

    /// Monte un `AppState` de test : SQLite memoire mono-connexion, migrations,
    /// un audit solo seed, et un `StubProvider` clone pour inspecter les envois.
    async fn state_de_test() -> (AppState, StubProvider) {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture SQLite memoire");
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .expect("migrations");
        sqlx::query(
            "INSERT INTO assessment \
                 (id, siren, company_name, naf_code, size_bucket, answers, enrichment, \
                  completed_at, created_at) \
             VALUES ('a1', '123456789', 'Acme', '62.01Z', 'PE', ?, '{}', \
                  '2026-05-01T10:00:00+00:00', datetime('now'))",
        )
        .bind(answers_complet())
        .execute(&db)
        .await
        .expect("seed assessment");

        let stub = StubProvider::new();
        let state = AppState {
            config: AppConfig::for_tests(),
            db,
            http: reqwest::Client::new(),
            token_cache: Arc::new(tokio::sync::RwLock::new(None)),
            email: Arc::new(stub.clone()),
        };
        (state, stub)
    }

    /// Jeu de reponses solo complet (memes cles que les tests de report.rs).
    fn answers_complet() -> String {
        json!({
            "q3_stage": "pilote",
            "q4_roadmap": "oui",
            "q5_data": "partielles",
            "q6_stack": "cloud",
            "q7_talents": "interne",
            "q8_governance": "charte",
            "q9_culture": "ouverte",
            "q10_budget": "alloue",
            "q12_usecase": "Automatiser le support client.",
            "q13_data": "a_nettoyer",
            "q14_sponsor": "comex",
            "q15_horizon": "3_6"
        })
        .to_string()
    }

    /// Cree une campagne ouverte avec un `opened_at` donne et `n` reponses.
    async fn campagne_ouverte(
        state: &AppState,
        opened_at: DateTime<Utc>,
        n_responses: usize,
    ) -> String {
        let c = campaign::insert(
            &state.db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            opened_at,
        )
        .await
        .unwrap();
        let roles = [
            Role::Decideur,
            Role::Manager,
            Role::Technique,
            Role::Operationnel,
        ];
        for i in 0..n_responses {
            let role = roles[i % roles.len()];
            invitation::insert(&state.db, &c.id, role, Some("invite@example.test"))
                .await
                .unwrap();
            response::insert(
                &state.db,
                &c.id,
                role,
                &json!({"q3_stage": 3, "q7_talents": 3, "q9_culture": 3}),
                Some("un frein observe sur le terrain"),
                Utc::now(),
            )
            .await
            .unwrap();
        }
        c.id
    }

    // CLOTURE PAR VOLUME : 3 reponses => le tick clot la campagne, genere le
    // rapport et capture 1 email commanditaire ; etat final report_sent.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn tick_clot_par_volume_et_envoie_le_rapport() {
        let (state, stub) = state_de_test().await;
        let now = Utc::now();
        let cid = campagne_ouverte(&state, now, 3).await;

        let bilan = run_tick(&state, now).await.expect("tick");
        assert_eq!(bilan.closed, 1, "1 campagne close par volume");
        assert_eq!(bilan.reports_sent, 1, "1 rapport envoye");

        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::ReportSent);
        assert!(c.report_sent_at.is_some());

        let sent = stub.sent();
        assert_eq!(sent.len(), 1, "un email commanditaire");
        assert_eq!(sent[0].to, "boss@example.test");
        assert!(sent[0].html_body.contains("/rapport-etendu/"));

        // Un token de partage est persiste sur la campagne.
        let (token, _exp) = campaign::report_token_of(&state.db, &cid).await.unwrap();
        assert!(token.is_some(), "token de partage pose");
    }

    // CLOTURE PAR DELAI : opened_at recule a J-8, 0 reponse => le tick clot puis
    // envoie le rapport.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn tick_clot_par_delai() {
        let (state, stub) = state_de_test().await;
        let now = Utc::now();
        let cid = campagne_ouverte(&state, now - Duration::days(8), 0).await;

        let bilan = run_tick(&state, now).await.expect("tick");
        assert_eq!(bilan.closed, 1);
        assert_eq!(bilan.reports_sent, 1);

        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::ReportSent);
        assert_eq!(stub.sent().len(), 1);
    }

    // PURGE : une campagne report_sent a J+31 est purgee par le tick.
    #[tokio::test]
    async fn tick_purge_a_j_plus_31() {
        let (state, _stub) = state_de_test().await;
        let now = Utc::now();
        let c = campaign::insert(
            &state.db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            now - Duration::days(40),
        )
        .await
        .unwrap();
        invitation::insert(
            &state.db,
            &c.id,
            Role::Decideur,
            Some("invite@example.test"),
        )
        .await
        .unwrap();
        sqlx::query("UPDATE campaign SET state = 'report_sent', report_sent_at = ? WHERE id = ?")
            .bind((now - Duration::days(31)).to_rfc3339())
            .bind(&c.id)
            .execute(&state.db)
            .await
            .unwrap();

        let bilan = run_tick(&state, now).await.expect("tick");
        assert_eq!(bilan.purged, 1, "1 campagne purgee");

        let purged = campaign::find_by_id(&state.db, &c.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(purged.state, CampaignState::Purged);
        assert!(purged.commissioner_email.is_none());
    }

    // GRACEFUL DEGRADATION : un provider en echec ne pose pas report_sent_at, la
    // campagne reste close et est rejouable au tick suivant.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn tick_envoi_echoue_laisse_la_campagne_close() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        sqlx::query(
            "INSERT INTO assessment \
                 (id, siren, company_name, naf_code, size_bucket, answers, enrichment, \
                  completed_at, created_at) \
             VALUES ('a1', '123456789', 'Acme', '62.01Z', 'PE', ?, '{}', \
                  '2026-05-01T10:00:00+00:00', datetime('now'))",
        )
        .bind(answers_complet())
        .execute(&db)
        .await
        .unwrap();

        let state = AppState {
            config: AppConfig::for_tests(),
            db,
            http: reqwest::Client::new(),
            token_cache: Arc::new(tokio::sync::RwLock::new(None)),
            email: Arc::new(FailingProvider),
        };
        let now = Utc::now();
        let cid = campagne_ouverte(&state, now, 3).await;

        // Le tick clot bien la campagne, mais l'envoi echoue : report_sent_at
        // reste NULL, l'erreur est avalee (run_tick reste Ok).
        let bilan = run_tick(&state, now).await.expect("tick reste ok");
        assert_eq!(bilan.closed, 1);
        assert_eq!(bilan.reports_sent, 0, "aucun rapport marque envoye");

        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::Closed, "campagne rejouable");
        assert!(c.report_sent_at.is_none());
    }

    /// Provider qui echoue toujours, pour eprouver la graceful degradation.
    #[derive(Debug)]
    struct FailingProvider;

    #[axum::async_trait]
    impl crate::email::EmailProvider for FailingProvider {
        async fn send(&self, _msg: &crate::email::OutgoingEmail) -> AppResult<()> {
            Err(crate::error::AppError::EmailSend("relais en echec".into()))
        }
    }
}
