//! Campagne d'invitation rattachee a un audit solo.
//!
//! Ce fichier porte les structs de domaine et les acces base purs (insert,
//! lecture par id). La creation orchestree (`create_from_assessment`, anti-abus
//! et lot d'invitations) est ajoutee par la tache T-02-08.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::email::{templates, OutgoingEmail};
use crate::error::{AppError, AppResult};
use crate::extended::{antiabuse, invitation};
use crate::i18n::Locale;
use crate::report::token;
use crate::AppState;

/// Bornes du lot d'invitations (AC #2). Hors de cet intervalle, on rejette en
/// `InviteCountInvalid`.
const MIN_INVITES: usize = 3;
const MAX_INVITES: usize = 8;

/// Cycle de vie d'une campagne.
///
/// Serialise en minuscules pour coller aux valeurs CHECK de la migration 0005
/// (`open`, `closed`, `report_sent`, `purged`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CampaignState {
    /// Invitations envoyees, en attente de reponses.
    Open,
    /// Critere de cloture atteint, rapport a generer.
    Closed,
    /// Rapport genere et envoye au commanditaire.
    ReportSent,
    /// Donnees nominatives effacees (J+30).
    Purged,
}

impl CampaignState {
    /// Libelle SQL de l'etat, tel que stocke en base (contrainte CHECK).
    pub fn as_str(&self) -> &'static str {
        match self {
            CampaignState::Open => "open",
            CampaignState::Closed => "closed",
            CampaignState::ReportSent => "report_sent",
            CampaignState::Purged => "purged",
        }
    }

    /// Parse un libelle SQL en `CampaignState`. Filet defensif a la relecture.
    pub fn from_str(s: &str) -> AppResult<Self> {
        match s {
            "open" => Ok(CampaignState::Open),
            "closed" => Ok(CampaignState::Closed),
            "report_sent" => Ok(CampaignState::ReportSent),
            "purged" => Ok(CampaignState::Purged),
            other => Err(AppError::BadRequest(format!(
                "etat de campagne inconnu : {other}"
            ))),
        }
    }
}

/// Campagne d'invitation rattachee a un audit solo.
#[derive(Debug, Clone)]
pub struct Campaign {
    pub id: String,
    pub assessment_id: String,
    pub siren: String,
    /// `None` apres purge RGPD.
    pub commissioner_email: Option<String>,
    pub locale: Locale,
    pub state: CampaignState,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub report_sent_at: Option<DateTime<Utc>>,
    pub purged_at: Option<DateTime<Utc>>,
}

/// Insere une campagne en etat `open` et renvoie l'objet cree.
///
/// Acces pur : aucune verification d'anti-abus ici (T-02-08). L'identifiant
/// est un UUID v4. `opened_at` est injecte pour rester testable.
pub async fn insert(
    db: &SqlitePool,
    assessment_id: &str,
    siren: &str,
    commissioner_email: &str,
    locale: Locale,
    opened_at: DateTime<Utc>,
) -> AppResult<Campaign> {
    let id = uuid::Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO campaign \
             (id, assessment_id, siren, commissioner_email, locale, state, opened_at) \
         VALUES (?, ?, ?, ?, ?, 'open', ?)",
    )
    .bind(&id)
    .bind(assessment_id)
    .bind(siren)
    .bind(commissioner_email)
    .bind(locale.as_str())
    .bind(opened_at.to_rfc3339())
    .execute(db)
    .await?;

    Ok(Campaign {
        id,
        assessment_id: assessment_id.to_string(),
        siren: siren.to_string(),
        commissioner_email: Some(commissioner_email.to_string()),
        locale,
        state: CampaignState::Open,
        opened_at,
        closed_at: None,
        report_sent_at: None,
        purged_at: None,
    })
}

/// Lit une campagne par son identifiant. `Ok(None)` si l'id est inconnu.
pub async fn find_by_id(db: &SqlitePool, id: &str) -> AppResult<Option<Campaign>> {
    #[allow(clippy::type_complexity)]
    let row: Option<(
        String,
        String,
        String,
        Option<String>,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT id, assessment_id, siren, commissioner_email, locale, state, \
                opened_at, closed_at, report_sent_at, purged_at \
         FROM campaign WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;

    row.map(map_campaign_row).transpose()
}

/// Colonnes SELECT communes a toutes les lectures de campagne.
const CAMPAIGN_COLUMNS: &str = "id, assessment_id, siren, commissioner_email, locale, state, \
     opened_at, closed_at, report_sent_at, purged_at";

/// Tuple de ligne d'une campagne tel que renvoye par `CAMPAIGN_COLUMNS`.
#[allow(clippy::type_complexity)]
type CampaignRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// Mappe une ligne SQL (colonnes `CAMPAIGN_COLUMNS`) vers un `Campaign`.
fn map_campaign_row(row: CampaignRow) -> AppResult<Campaign> {
    let (
        id,
        assessment_id,
        siren,
        commissioner_email,
        locale,
        state,
        opened_at,
        closed_at,
        report_sent_at,
        purged_at,
    ) = row;
    let parsed_locale = locale.parse().unwrap_or_else(|_| {
        tracing::warn!(
            campaign_id = %id,
            valeur = %locale,
            "locale de campagne illisible, repli sur FR"
        );
        Locale::default()
    });
    Ok(Campaign {
        id,
        assessment_id,
        siren,
        commissioner_email,
        locale: parsed_locale,
        state: CampaignState::from_str(&state)?,
        opened_at: parse_dt(Some(&opened_at))
            .ok_or_else(|| AppError::BadRequest("opened_at illisible en base".to_string()))?,
        closed_at: parse_dt(closed_at.as_deref()),
        report_sent_at: parse_dt(report_sent_at.as_deref()),
        purged_at: parse_dt(purged_at.as_deref()),
    })
}

/// Liste les campagnes dans un etat donne (`open`, `closed`, ...).
///
/// Sert au scheduler (T-02-13) pour balayer les campagnes a clore (`open`) puis
/// celles a traiter (`closed`). Les lectures s'appuient sur les index
/// `idx_campaign_state_*` de la migration 0005.
pub async fn list_by_state(db: &SqlitePool, state: CampaignState) -> AppResult<Vec<Campaign>> {
    let rows: Vec<CampaignRow> = sqlx::query_as(&format!(
        "SELECT {CAMPAIGN_COLUMNS} FROM campaign WHERE state = ? ORDER BY opened_at"
    ))
    .bind(state.as_str())
    .fetch_all(db)
    .await?;

    rows.into_iter().map(map_campaign_row).collect()
}

/// Lit une campagne par son token de partage de rapport. `Ok(None)` si inconnu.
///
/// Le token est celui pose par le scheduler (`set_report_token`) et porte par la
/// colonne `campaign.report_token` (migration 0006), distinct du token solo de la
/// table `assessment`. Sert la route publique `GET /rapport-etendu/:token`.
pub async fn find_by_report_token(db: &SqlitePool, token: &str) -> AppResult<Option<Campaign>> {
    let row: Option<CampaignRow> = sqlx::query_as(&format!(
        "SELECT {CAMPAIGN_COLUMNS} FROM campaign WHERE report_token = ?"
    ))
    .bind(token)
    .fetch_optional(db)
    .await?;

    row.map(map_campaign_row).transpose()
}

/// Lit le token de partage de rapport et son expiration d'une campagne.
///
/// Renvoie `(token, expires_at)` bruts (TEXT), ou `(None, None)` si absent. La
/// route publique controle l'expiration a partir de ces valeurs.
pub async fn report_token_of(
    db: &SqlitePool,
    id: &str,
) -> AppResult<(Option<String>, Option<String>)> {
    let row: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT report_token, report_token_expires_at FROM campaign WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await?;
    Ok(row.unwrap_or((None, None)))
}

/// Pose le token de partage du rapport etendu et son expiration sur la campagne.
///
/// Idempotent au sens ou un nouvel appel ecrase le token precedent. Appele par le
/// scheduler avant l'envoi de l'email, pour que le lien soit servable.
pub async fn set_report_token(
    db: &SqlitePool,
    id: &str,
    token: &str,
    expires_at: DateTime<Utc>,
) -> AppResult<()> {
    sqlx::query("UPDATE campaign SET report_token = ?, report_token_expires_at = ? WHERE id = ?")
        .bind(token)
        .bind(expires_at.to_rfc3339())
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Reclame atomiquement une campagne `closed` pour l'envoi de son rapport.
///
/// En UNE requete `UPDATE ... WHERE id = ? AND state = 'closed'`, pose l'etat
/// `report_sent`, le `report_sent_at`, le token de partage et son expiration.
/// Renvoie `true` si exactement une ligne a ete modifiee (le claim est gagne),
/// `false` si la campagne n'etait plus `closed` (une autre execution a deja
/// reclame ce rapport : aucun envoi a refaire). Ce claim atomique evite le double
/// envoi entre deux ticks concurrents (futur multi-process).
///
/// Le token est pose AVANT l'envoi pour que le lien soit servable, mais sous garde
/// d'etat : en cas d'echec d'envoi, l'appelant doit appeler `revert_report_claim`
/// pour qu'aucun token vivant ne subsiste sans lien diffuse.
pub async fn claim_report(
    db: &SqlitePool,
    id: &str,
    token: &str,
    expires_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> AppResult<bool> {
    let result = sqlx::query(
        "UPDATE campaign \
         SET state = 'report_sent', report_sent_at = ?, \
             report_token = ?, report_token_expires_at = ? \
         WHERE id = ? AND state = 'closed'",
    )
    .bind(now.to_rfc3339())
    .bind(token)
    .bind(expires_at.to_rfc3339())
    .bind(id)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Annule un claim de rapport : ramene la campagne en `closed` et efface le token.
///
/// Appele apres un echec d'envoi consecutif a un `claim_report` reussi. La
/// campagne redevient `closed` (rejouee au prochain tick) et aucun token de
/// partage vivant ne subsiste alors qu'aucun lien n'a ete diffuse.
pub async fn revert_report_claim(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE campaign \
         SET state = 'closed', report_sent_at = NULL, \
             report_token = NULL, report_token_expires_at = NULL \
         WHERE id = ?",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Duree de la fenetre d'une campagne avant cloture automatique (AC #7).
const CAMPAIGN_WINDOW_DAYS: i64 = 7;

/// Cree une campagne depuis un audit solo et envoie le lot d'invitations.
///
/// Orchestration de la tache T-02-08 :
/// 1. valide la taille du lot (3 a 8, sinon `InviteCountInvalid`) ;
/// 2. lit le SIREN de l'audit solo (`assessment`) ;
/// 3. verifie l'anti-abus pour ce SIREN (`check_quota`, sinon
///    `ExtendedAuditQuotaReached`) ;
/// 4. insere la campagne en etat `Open` (`opened_at = now`, echeance a
///    `now + 7 jours`, portee par `deadline`) ;
/// 5. insere une `invitation` par invite avec un token non devinable issu de
///    `report::token::generate` (43 caracteres base64url, plus fort que l'UUID
///    v4 minimal du plan) ;
/// 6. declenche l'envoi des emails d'invitation en fire and forget (voir plus
///    bas).
///
/// `now` est injecte pour la testabilite. La date d'echeance (`now + 7 jours`)
/// n'est pas une colonne dediee : elle est recalculee depuis `opened_at` par le
/// declencheur (`trigger::should_close`, T-02-09). On ne persiste donc que
/// `opened_at`, source de verite unique.
///
/// Envoi fire and forget : pour chaque invite, on compose un `OutgoingEmail` et
/// on lance l'envoi dans un `tokio::spawn` detache. Un echec d'envoi est trace
/// en `error!` sans interrompre la creation (graceful degradation, regle d'or
/// projet). Le corps est rendu via Askama (`email::templates::render_invitation_bodies`)
/// dans la locale de la campagne (T-02-16) ; les traductions EN existent mais le
/// rendu reste epingle FR a l'appel de production (decision d'alignement
/// 2026-05-31). Un echec de rendu retombe sur un corps minimal FR plutot que de
/// bloquer la creation de campagne.
pub async fn create_from_assessment(
    state: &AppState,
    assessment_id: &str,
    commissioner_email: &str,
    invites: &[(String, invitation::Role)],
    locale: Locale,
) -> AppResult<Campaign> {
    if invites.len() < MIN_INVITES || invites.len() > MAX_INVITES {
        return Err(AppError::InviteCountInvalid(invites.len()));
    }

    let now = Utc::now();

    // SIREN de l'audit solo, denormalise sur la campagne pour l'anti-abus.
    let siren: (String,) = sqlx::query_as("SELECT siren FROM assessment WHERE id = ?")
        .bind(assessment_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::BadRequest(format!("audit solo introuvable : {assessment_id}")))?;
    let siren = siren.0;

    antiabuse::check_quota(&state.db, &siren, now).await?;

    let campaign = insert(
        &state.db,
        assessment_id,
        &siren,
        commissioner_email,
        locale,
        now,
    )
    .await?;

    let deadline = now + Duration::days(CAMPAIGN_WINDOW_DAYS);

    for (email, role) in invites {
        let invite_token = token::generate();
        invitation::insert_with_token(&state.db, &campaign.id, &invite_token, *role, Some(email))
            .await?;

        let link = format!("{}/invite/{}", state.config.base_url, invite_token);
        let msg = compose_invitation(state, email, &link, deadline, locale);

        // Fire and forget : l'envoi ne bloque ni n'echoue la creation. Un echec
        // est trace en error! et reste rattrapable (l'invitation est persistee,
        // l'envoi peut etre rejoue par un tick ulterieur).
        let provider = state.email.clone();
        let invitee = email.clone();
        tokio::spawn(async move {
            if let Err(e) = provider.send(&msg).await {
                tracing::error!(
                    invitee = %invitee,
                    erreur = %e,
                    "echec d'envoi d'une invitation d'audit etendu, parcours non interrompu"
                );
            }
        });
    }

    Ok(campaign)
}

/// Compose l'email d'invitation a l'audit etendu dans la locale donnee.
///
/// Sujet depuis le catalogue (`extended.invitation_subject`), corps HTML et texte
/// rendus par Askama (`templates/email/{locale}/invitation`). La date limite est
/// formatee `JJ/MM/AAAA`. Aucun em dash ni emoji (regle d'entreprise). Le lien
/// est anonyme et non devinable. Si le rendu Askama echoue (cas anormal, gabarit
/// invalide), on retombe sur un corps minimal FR plutot que de bloquer l'envoi.
fn compose_invitation(
    state: &AppState,
    to: &str,
    link: &str,
    deadline: DateTime<Utc>,
    locale: Locale,
) -> OutgoingEmail {
    let echeance = deadline.format("%d/%m/%Y").to_string();
    let subject = templates::invitation_subject(locale);
    let ctx = templates::InvitationContext {
        link,
        deadline: &echeance,
    };
    let (html_body, text_body) = templates::render_invitation_bodies(locale, &ctx)
        .unwrap_or_else(|e| {
            tracing::error!(erreur = %e, "rendu de l'email d'invitation echoue, repli sur un corps minimal");
            (
                format!("<p>Repondre au questionnaire : <a href=\"{link}\">{link}</a></p>"),
                format!("Repondre au questionnaire : {link}"),
            )
        });

    OutgoingEmail {
        to: to.to_string(),
        from: state.config.email_from.clone(),
        reply_to: state.config.email_reply_to.clone(),
        subject,
        html_body,
        text_body,
    }
}

/// Parse une date RFC3339 stockee en TEXT, tolerant a l'absence.
fn parse_dt(s: Option<&str>) -> Option<DateTime<Utc>> {
    s.and_then(|v| DateTime::parse_from_rfc3339(v).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::email::StubProvider;
    use crate::extended::invitation::Role;
    use std::sync::Arc;

    /// Monte un `AppState` de test : SQLite en memoire (une seule connexion pour
    /// partager l'etat) avec migrations et un audit solo seed, et un
    /// `StubProvider` clone pour inspecter les messages captures.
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
            "INSERT INTO assessment (id, siren, company_name, answers, enrichment, created_at) \
             VALUES ('a1', '123456789', 'Acme', '{}', '{}', datetime('now'))",
        )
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

    /// Attend que le stub ait capture `expected` messages (les envois sont en
    /// fire and forget via `tokio::spawn`), avec une borne pour ne pas bloquer.
    async fn attendre_messages(stub: &StubProvider, expected: usize) -> Vec<OutgoingEmail> {
        for _ in 0..200 {
            let sent = stub.sent();
            if sent.len() >= expected {
                return sent;
            }
            tokio::task::yield_now().await;
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        stub.sent()
    }

    #[tokio::test]
    async fn create_from_assessment_cree_campagne_invitations_et_emails() {
        let (state, stub) = state_de_test().await;
        let invites = vec![
            ("a@example.test".to_string(), Role::Decideur),
            ("b@example.test".to_string(), Role::Manager),
            ("c@example.test".to_string(), Role::Technique),
        ];

        let campaign =
            create_from_assessment(&state, "a1", "boss@example.test", &invites, Locale::Fr)
                .await
                .expect("creation campagne");

        assert_eq!(campaign.state, CampaignState::Open);
        assert_eq!(campaign.siren, "123456789");

        // 3 invitations persistees avec tokens uniques et non sequentiels.
        let rows: Vec<(Option<String>,)> =
            sqlx::query_as("SELECT token FROM invitation WHERE campaign_id = ?")
                .bind(&campaign.id)
                .fetch_all(&state.db)
                .await
                .unwrap();
        assert_eq!(rows.len(), 3);
        let tokens: std::collections::HashSet<_> =
            rows.iter().filter_map(|(t,)| t.clone()).collect();
        assert_eq!(tokens.len(), 3, "tokens uniques attendus");

        // 3 emails captures, lien d'invitation /invite/{token} present.
        let sent = attendre_messages(&stub, 3).await;
        assert_eq!(sent.len(), 3);
        assert!(sent.iter().all(|m| m.html_body.contains("/invite/")));
    }

    #[tokio::test]
    async fn create_from_assessment_refuse_lot_trop_petit() {
        let (state, _stub) = state_de_test().await;
        let invites = vec![
            ("a@example.test".to_string(), Role::Decideur),
            ("b@example.test".to_string(), Role::Manager),
        ];
        let err = create_from_assessment(&state, "a1", "boss@example.test", &invites, Locale::Fr)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::InviteCountInvalid(2)));
    }

    #[tokio::test]
    async fn create_from_assessment_refuse_lot_trop_grand() {
        let (state, _stub) = state_de_test().await;
        let invites: Vec<_> = (0..9)
            .map(|i| (format!("u{i}@example.test"), Role::Operationnel))
            .collect();
        let err = create_from_assessment(&state, "a1", "boss@example.test", &invites, Locale::Fr)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::InviteCountInvalid(9)));
    }

    #[tokio::test]
    async fn create_from_assessment_respecte_le_quota() {
        let (state, _stub) = state_de_test().await;
        let invites = vec![
            ("a@example.test".to_string(), Role::Decideur),
            ("b@example.test".to_string(), Role::Manager),
            ("c@example.test".to_string(), Role::Technique),
        ];
        // Premiere campagne : OK.
        create_from_assessment(&state, "a1", "boss@example.test", &invites, Locale::Fr)
            .await
            .expect("premiere campagne");
        // Seconde dans la fenetre des 6 mois pour le meme SIREN : refusee.
        let err = create_from_assessment(&state, "a1", "boss@example.test", &invites, Locale::Fr)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::ExtendedAuditQuotaReached));
    }

    #[test]
    fn state_aller_retour_str() {
        for state in [
            CampaignState::Open,
            CampaignState::Closed,
            CampaignState::ReportSent,
            CampaignState::Purged,
        ] {
            assert_eq!(CampaignState::from_str(state.as_str()).unwrap(), state);
        }
    }

    #[test]
    fn state_serialise_en_snake_case() {
        let json = serde_json::to_string(&CampaignState::ReportSent).unwrap();
        assert_eq!(json, "\"report_sent\"");
    }
}
