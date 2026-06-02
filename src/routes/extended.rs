//! Routes et handlers de l'audit etendu (spec 02, T-02-17).
//!
//! Surface (paths du plan, section "API surface") :
//!
//! - `GET  /audit/:id/extend`          page de proposition post-solo (AC #1) ;
//! - `GET  /audit/:id/extend/compose`  formulaire email + 3 a 8 invites (AC #2) ;
//! - `POST /audit/:id/extend`          cree la campagne + envoie les invitations ;
//! - `GET  /invite/:token`             questionnaire invite une page (AC #3, #4) ;
//! - `POST /invite/:token`             soumission (anti double reponse, AC #4) ;
//! - `GET  /invite/:token/thanks`      remerciement invite ;
//! - `GET  /campaign/:id/tracking`     suivi par role, sans reponse individuelle (AC #6) ;
//! - `GET  /rapport-etendu/:token`     rapport etendu servi par token (pose par le scheduler).
//!
//! Rendu epingle FR (decision d'alignement 2026-05-31) : les gabarits EN existent
//! pour reactivation mais le rendu choisit toujours le gabarit FR. Pas d'unwrap,
//! `AppError` + `?`, graceful degradation sur l'envoi email.

use std::collections::HashMap;

use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::Form;
use chrono::Utc;

use crate::error::{AppError, AppResult};
use crate::extended::campaign::{self, CampaignState};
use crate::extended::invitation::{self, Role};
use crate::extended::questionnaire::FREE_TEXT_MAX_LEN;
use crate::extended::{create_from_assessment, response};
use crate::i18n::Locale;
use crate::models::Assessment;
use crate::AppState;

/// Borne haute du nombre de lignes d'invitation affichees sur le formulaire.
const MAX_INVITE_ROWS: usize = 8;

// ----- Templates -----

#[derive(Template)]
#[template(path = "extended/fr/propose.html")]
struct ProposeTemplate {
    audit_id: String,
    company_name: String,
    primary_color: String,
}

#[derive(Template)]
#[template(path = "extended/fr/compose.html")]
struct ComposeTemplate {
    audit_id: String,
    company_name: String,
    primary_color: String,
    rows: Vec<InviteRow>,
    error: Option<String>,
}

/// Une ligne du formulaire de composition. Les 3 premieres lignes sont marquees
/// `required` (minimum de 3 invites, AC #2).
struct InviteRow {
    index: usize,
    required: bool,
}

/// Construit les `MAX_INVITE_ROWS` lignes du formulaire, les 3 premieres requises.
fn invite_rows() -> Vec<InviteRow> {
    (0..MAX_INVITE_ROWS)
        .map(|index| InviteRow {
            index,
            required: index < 3,
        })
        .collect()
}

#[derive(Template)]
#[template(path = "extended/fr/invitee.html")]
struct InviteeTemplate {
    token: String,
    company_name: String,
    primary_color: String,
}

#[derive(Template)]
#[template(path = "extended/fr/thanks.html")]
struct ThanksTemplate {
    company_name: String,
    primary_color: String,
}

#[derive(Template)]
#[template(path = "extended/fr/tracking.html")]
struct TrackingTemplate {
    company_name: String,
    primary_color: String,
    state_label: String,
    count_decideur: u32,
    count_manager: u32,
    count_technique: u32,
    count_operationnel: u32,
    total: u32,
    /// Liens d'invitation a partager (un par invite encore actif). Vide une fois
    /// la campagne purgee (tokens effaces a J+30).
    invite_links: Vec<InviteLink>,
}

/// Un lien d'invitation a partager, presente au commanditaire sur le suivi.
///
/// Ne porte pas l'etat "a repondu" : la page de suivi reste agregee et anonyme,
/// on n'associe jamais un repondant identifie a sa reponse.
struct InviteLink {
    role_label: String,
    url: String,
}

/// Emballe un rendu Askama en reponse HTML avec le statut voulu. Un echec de
/// rendu (improbable pour ces gabarits) retombe en 500 generique sans fuite.
fn html(status: StatusCode, body: Result<String, askama::Error>) -> Response {
    match body {
        Ok(s) => (
            status,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            s,
        )
            .into_response(),
        Err(e) => {
            tracing::error!(erreur = %e, "echec du rendu d'une page d'audit etendu");
            (StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne").into_response()
        }
    }
}

// ----- Proposition et composition -----

/// `GET /audit/:id/extend` : page de proposition post-solo (AC #1).
pub async fn show_propose(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    let assessment = Assessment::load(&state.db, &id).await?;
    Ok(html(
        StatusCode::OK,
        ProposeTemplate {
            audit_id: id,
            company_name: assessment.company_name,
            primary_color: state.config.company_primary_color.clone(),
        }
        .render(),
    ))
}

/// `GET /audit/:id/extend/compose` : formulaire de saisie des invitations (AC #2).
pub async fn show_compose(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    let assessment = Assessment::load(&state.db, &id).await?;
    Ok(html(
        StatusCode::OK,
        ComposeTemplate {
            audit_id: id,
            company_name: assessment.company_name,
            primary_color: state.config.company_primary_color.clone(),
            rows: invite_rows(),
            error: None,
        }
        .render(),
    ))
}

/// `POST /audit/:id/extend` : cree la campagne et envoie les invitations.
///
/// Parse le formulaire (email commanditaire + lignes `email_i` / `role_i`),
/// delegue a `create_from_assessment` (anti-abus, bornage 3 a 8, insertion,
/// envoi fire and forget). Succes : redirection 303 vers le suivi de campagne.
/// `InviteCountInvalid` => 400 avec le formulaire re-affiche ;
/// `ExtendedAuditQuotaReached` => 409 avec un message d'orientation.
pub async fn create_campaign(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    let commissioner_email = form
        .get("commissioner_email")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("adresse du commanditaire manquante".to_string()))?;

    let invites = collect_invites(&form);

    match create_from_assessment(&state, &id, &commissioner_email, &invites, Locale::Fr).await {
        Ok(campaign) => Ok((
            StatusCode::SEE_OTHER,
            [(
                header::LOCATION,
                format!("/campaign/{}/tracking", campaign.id),
            )],
        )
            .into_response()),
        Err(AppError::InviteCountInvalid(n)) => {
            let assessment = Assessment::load(&state.db, &id).await?;
            Ok(html(
                StatusCode::BAD_REQUEST,
                ComposeTemplate {
                    audit_id: id,
                    company_name: assessment.company_name,
                    primary_color: state.config.company_primary_color.clone(),
                    rows: invite_rows(),
                    error: Some(format!(
                        "Nombre d'invités invalide : attendu 3 à 8, reçu {n}."
                    )),
                }
                .render(),
            ))
        }
        Err(AppError::ExtendedAuditQuotaReached) => Ok((
            StatusCode::CONFLICT,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            "<p>Un audit etendu a deja ete lance pour cette entreprise dans les 6 \
             derniers mois. Contactez Lunatech pour une offre adaptee.</p>"
                .to_string(),
        )
            .into_response()),
        Err(e) => Err(e),
    }
}

/// Extrait les couples (email, role) du formulaire de composition.
///
/// Les lignes sont indexees (`email_0`, `role_0`, ...). Une ligne sans email
/// (champ laisse vide) est ignoree. Un role inconnu ou absent retombe sur
/// `Operationnel` (defaut neutre). On ne borne PAS ici (3 a 8) : le bornage est
/// la regle metier de `create_from_assessment`, source de verite unique.
fn collect_invites(form: &HashMap<String, String>) -> Vec<(String, Role)> {
    let mut invites = Vec::new();
    for i in 0..MAX_INVITE_ROWS {
        let Some(email) = form
            .get(&format!("email_{i}"))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let role = form
            .get(&format!("role_{i}"))
            .and_then(|r| Role::from_str(r).ok())
            .unwrap_or(Role::Operationnel);
        invites.push((email.to_string(), role));
    }
    invites
}

// ----- Questionnaire invite -----

/// `GET /invite/:token` : affiche le questionnaire invite (une page).
///
/// 404 si le token est inconnu, 410 si la campagne est close (ou plus avancee).
pub async fn show_invitee(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> AppResult<Response> {
    let invitation = invitation::find_by_token(&state.db, &token)
        .await?
        .ok_or(AppError::InvitationInvalid)?;
    let campaign = campaign::find_by_id(&state.db, &invitation.campaign_id)
        .await?
        .ok_or(AppError::CampaignNotFound)?;

    if campaign.state != CampaignState::Open {
        return Err(AppError::CampaignClosed);
    }

    let assessment = Assessment::load(&state.db, &campaign.assessment_id).await?;
    Ok(html(
        StatusCode::OK,
        InviteeTemplate {
            token,
            company_name: assessment.company_name,
            primary_color: state.config.company_primary_color.clone(),
        }
        .render(),
    ))
}

/// `POST /invite/:token` : enregistre la reponse de l'invite.
///
/// Sequence : token valide (404 sinon), campagne ouverte (410 sinon), anti double
/// reponse (`AlreadyResponded` 409 si `responded_at` deja pose), insertion de la
/// reponse rattachee au seul role, marquage `responded_at`. Cloture opportuniste :
/// si le seuil de 3 reponses est atteint, on transitionne immediatement `closed`
/// (le scheduler genere alors le rapport au prochain tick). Succes : 303 vers la
/// page de remerciement.
pub async fn submit_invitee(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    let invitation = invitation::find_by_token(&state.db, &token)
        .await?
        .ok_or(AppError::InvitationInvalid)?;
    let campaign = campaign::find_by_id(&state.db, &invitation.campaign_id)
        .await?
        .ok_or(AppError::CampaignNotFound)?;

    if campaign.state != CampaignState::Open {
        return Err(AppError::CampaignClosed);
    }
    if invitation.responded_at.is_some() {
        return Err(AppError::AlreadyResponded);
    }

    let now = Utc::now();
    let answers = parse_invitee_answers(&form);
    let free_text = form
        .get("free_text")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(FREE_TEXT_MAX_LEN).collect::<String>());

    response::insert(
        &state.db,
        &campaign.id,
        invitation.expected_role,
        &answers,
        free_text.as_deref(),
        now,
    )
    .await?;
    invitation::mark_responded(&state.db, &invitation.id, now).await?;

    // Cloture opportuniste : transition immediate si le seuil est atteint. Le
    // scheduler reste le filet pour le cas des 7 jours.
    let counts = response::count_by_role(&state.db, &campaign.id).await?;
    let total: usize = counts.values().map(|n| *n as usize).sum();
    if let Err(e) = crate::extended::trigger::close_and_mark(&state.db, &campaign, total, now).await
    {
        // Une cloture opportuniste ratee n'echoue pas la reponse de l'invite : le
        // scheduler rattrapera. On trace seulement.
        tracing::error!(campaign_id = %campaign.id, erreur = %e, "cloture opportuniste en echec, rattrapage scheduler");
    }

    Ok((
        StatusCode::SEE_OTHER,
        [(header::LOCATION, format!("/invite/{token}/thanks"))],
    )
        .into_response())
}

/// Convertit les champs du formulaire invite en JSON de reponses scorable.
///
/// Les sliders (`q4_roadmap`, `q7_talents`, `q9_culture`) et le stade
/// (`q3_stage`) sont normalises en entiers 1 a 5, echelle attendue par
/// `scoring::dimensions::from_answers` (alignement solo). `q11_obstacle` reste un
/// libelle (non note, conserve pour analyse). Le champ libre n'est pas inclus
/// dans `answers` (il vit dans `free_text`).
fn parse_invitee_answers(form: &HashMap<String, String>) -> serde_json::Value {
    let mut map = serde_json::Map::new();

    if let Some(stage) = form.get("q3_stage") {
        map.insert("q3_stage".to_string(), stage_to_score(stage).into());
    }
    for key in ["q4_roadmap", "q7_talents", "q9_culture"] {
        if let Some(v) = form.get(key).and_then(|s| s.trim().parse::<i64>().ok()) {
            map.insert(key.to_string(), v.clamp(1, 5).into());
        }
    }
    if let Some(obstacle) = form.get("q11_obstacle").map(|s| s.trim()) {
        if !obstacle.is_empty() {
            map.insert(
                "q11_obstacle".to_string(),
                serde_json::Value::String(obstacle.to_string()),
            );
        }
    }

    serde_json::Value::Object(map)
}

/// Mappe le stade d'adoption (libelle du select) sur l'echelle 1 a 5 du solo.
fn stage_to_score(stage: &str) -> i64 {
    match stage {
        "aucun" => 1,
        "exploration" => 2,
        "pilote" => 3,
        "production" => 4,
        "echelle" => 5,
        // Tolerance : un entier brut passe tel quel (borne), sinon valeur mediane.
        other => other
            .trim()
            .parse::<i64>()
            .map(|v| v.clamp(1, 5))
            .unwrap_or(3),
    }
}

/// `GET /invite/:token/thanks` : page de remerciement invite.
pub async fn show_thanks(State(state): State<AppState>) -> AppResult<Response> {
    Ok(html(
        StatusCode::OK,
        ThanksTemplate {
            company_name: state.config.company_name.clone(),
            primary_color: state.config.company_primary_color.clone(),
        }
        .render(),
    ))
}

// ----- Suivi -----

/// `GET /campaign/:id/tracking` : page de suivi statique (AC #6).
///
/// Montre le nombre de reponses par role et le total, JAMAIS de reponse
/// individuelle (invariant RGPD : le corps ne contient aucune valeur de reponse).
pub async fn show_tracking(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    let campaign = campaign::find_by_id(&state.db, &id)
        .await?
        .ok_or(AppError::CampaignNotFound)?;
    let counts = response::count_by_role(&state.db, &id).await?;

    let get = |role: Role| counts.get(&role).copied().unwrap_or(0);
    let count_decideur = get(Role::Decideur);
    let count_manager = get(Role::Manager);
    let count_technique = get(Role::Technique);
    let count_operationnel = get(Role::Operationnel);
    let total = count_decideur + count_manager + count_technique + count_operationnel;

    // Liens a partager : un par invitation dont le token est encore vivant (les
    // tokens sont effaces a la purge J+30). Aucune association repondant/reponse
    // n'est exposee, l'etat "a repondu" n'est volontairement pas affiche.
    let invite_links = invitation::list_by_campaign(&state.db, &id)
        .await?
        .into_iter()
        .filter_map(|inv| {
            inv.token.map(|token| InviteLink {
                role_label: role_label(inv.expected_role),
                url: format!("{}/invite/{}", state.config.base_url, token),
            })
        })
        .collect();

    Ok(html(
        StatusCode::OK,
        TrackingTemplate {
            company_name: Assessment::load(&state.db, &campaign.assessment_id)
                .await?
                .company_name,
            primary_color: state.config.company_primary_color.clone(),
            state_label: state_label(campaign.state),
            count_decideur,
            count_manager,
            count_technique,
            count_operationnel,
            total,
            invite_links,
        }
        .render(),
    ))
}

/// Libelle FR sobre d'un role, pour l'affichage des liens d'invitation.
fn role_label(role: Role) -> String {
    match role {
        Role::Decideur => "Décideur",
        Role::Manager => "Manager",
        Role::Technique => "Technique",
        Role::Operationnel => "Opérationnel",
    }
    .to_string()
}

/// Libelle FR sobre de l'etat d'une campagne pour la page de suivi.
fn state_label(state: CampaignState) -> String {
    match state {
        CampaignState::Open => "ouverte (en attente de réponses)",
        CampaignState::Closed => "close (rapport en cours de génération)",
        CampaignState::ReportSent => "rapport envoyé",
        CampaignState::Purged => "données purgées",
    }
    .to_string()
}

// ----- Rapport etendu servi par token -----

/// `GET /rapport-etendu/:token` : sert le PDF du rapport etendu.
///
/// Le token est pose par le scheduler (`campaign.report_token`, migration 0006).
/// Controles : format du token (404 avant DB), existence (404), expiration (410).
/// Le rapport est regenere a la demande a partir des memes ingredients que le
/// scheduler (le PDF n'est pas stocke). Rendu epingle FR.
pub async fn serve_extended_report(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> AppResult<Response> {
    if !crate::report::token::validate(&token) {
        return Err(AppError::ReportTokenInvalid);
    }

    let campaign = campaign::find_by_report_token(&state.db, &token)
        .await?
        .ok_or(AppError::ReportTokenInvalid)?;

    let (_tok, expires_raw) = campaign::report_token_of(&state.db, &campaign.id).await?;
    let expired = match expires_raw.as_deref().and_then(parse_iso) {
        Some(deadline) => deadline <= Utc::now(),
        None => true,
    };
    if expired {
        return Err(AppError::ReportTokenExpired);
    }

    let data = build_report_data(&state, &campaign).await?;
    let pdf =
        crate::report::pdf::render_extended_pdf(data, state.config.pdf_render_timeout()).await?;

    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                "inline; filename=\"rapport-audit-etendu.pdf\"".to_string(),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        pdf,
    )
        .into_response())
}

/// Assemble l'`ExtendedReportData` d'une campagne pour le rendu a la demande.
///
/// Memes ingredients que le scheduler (consensus + verbatims + heatmap greffes
/// sur le rapport solo). Rendu epingle FR.
async fn build_report_data(
    state: &AppState,
    campaign: &campaign::Campaign,
) -> AppResult<crate::report::ExtendedReportData> {
    use crate::extended::consensus::compute_consensus;
    use crate::extended::verbatim::extract_verbatims;
    use crate::report::charts::{ChartTheme, DimensionLabels};
    use crate::report::extended_charts::heatmap_svg;
    use crate::report::{ExtendedReportData, ReportData};
    use crate::scoring;
    use crate::scoring::benchmark::median_scores_for;

    let locale = Locale::Fr;
    let responses = response::list_by_campaign(&state.db, &campaign.id).await?;
    let consensus = compute_consensus(&responses);
    let verbatims = extract_verbatims(&responses);
    let labels = DimensionLabels::from_catalog(
        &crate::i18n::Catalog::global().get(locale).report.dimensions,
    );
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
    .map_err(|e| AppError::Internal(anyhow::anyhow!("join spawn_blocking : {e}")))??;

    Ok(ExtendedReportData::assemble(
        base, &consensus, &verbatims, svg, locale,
    ))
}

/// Parse une date ISO 8601 (RFC 3339) stockee en TEXT.
fn parse_iso(raw: &str) -> Option<chrono::DateTime<Utc>> {
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|d| d.with_timezone(&Utc))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::email::StubProvider;
    use crate::i18n::Locale;
    use std::sync::Arc;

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
                 (id, siren, company_name, answers, enrichment, created_at) \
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

    fn form(pairs: &[(&str, &str)]) -> Form<HashMap<String, String>> {
        Form(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        )
    }

    async fn attendre_messages(stub: &StubProvider, expected: usize) -> usize {
        for _ in 0..200 {
            if stub.sent().len() >= expected {
                break;
            }
            tokio::task::yield_now().await;
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        stub.sent().len()
    }

    #[tokio::test]
    async fn show_propose_renvoie_200() {
        let (state, _) = state_de_test().await;
        let res = show_propose(State(state), Path("a1".to_string()))
            .await
            .expect("propose");
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn create_campaign_avec_3_invites_redirige_et_envoie() {
        let (state, stub) = state_de_test().await;
        let res = create_campaign(
            State(state.clone()),
            Path("a1".to_string()),
            form(&[
                ("commissioner_email", "boss@example.test"),
                ("email_0", "a@example.test"),
                ("role_0", "decideur"),
                ("email_1", "b@example.test"),
                ("role_1", "manager"),
                ("email_2", "c@example.test"),
                ("role_2", "technique"),
            ]),
        )
        .await
        .expect("creation");

        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        assert!(loc.starts_with("/campaign/"), "redirige vers le suivi");

        // Une campagne creee, 3 invitations, 3 emails captures.
        let n: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM campaign")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(n.0, 1);
        assert_eq!(attendre_messages(&stub, 3).await, 3);
    }

    #[tokio::test]
    async fn create_campaign_avec_2_invites_renvoie_400() {
        let (state, _) = state_de_test().await;
        let res = create_campaign(
            State(state),
            Path("a1".to_string()),
            form(&[
                ("commissioner_email", "boss@example.test"),
                ("email_0", "a@example.test"),
                ("role_0", "decideur"),
                ("email_1", "b@example.test"),
                ("role_1", "manager"),
            ]),
        )
        .await
        .expect("400 rendu, pas une erreur brute");
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    /// Cree une campagne ouverte et renvoie (campaign_id, token de la 1re invitation).
    async fn campagne_avec_invite(state: &AppState) -> (String, String) {
        let invites = vec![
            ("a@example.test".to_string(), Role::Decideur),
            ("b@example.test".to_string(), Role::Manager),
            ("c@example.test".to_string(), Role::Technique),
        ];
        let c = create_from_assessment(state, "a1", "boss@example.test", &invites, Locale::Fr)
            .await
            .expect("campagne");
        let token: (Option<String>,) =
            sqlx::query_as("SELECT token FROM invitation WHERE campaign_id = ? LIMIT 1")
                .bind(&c.id)
                .fetch_one(&state.db)
                .await
                .unwrap();
        (c.id, token.0.expect("token present"))
    }

    #[tokio::test]
    async fn show_invitee_token_valide_renvoie_200() {
        let (state, _) = state_de_test().await;
        let (_cid, token) = campagne_avec_invite(&state).await;
        let res = show_invitee(State(state), Path(token))
            .await
            .expect("invitee");
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn show_invitee_token_inconnu_renvoie_404() {
        let (state, _) = state_de_test().await;
        let err = show_invitee(State(state), Path("inconnu".to_string()))
            .await
            .unwrap_err();
        assert_eq!(err.into_response().status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn submit_invitee_puis_double_soumission_renvoie_409() {
        let (state, _) = state_de_test().await;
        let (_cid, token) = campagne_avec_invite(&state).await;

        let res = submit_invitee(
            State(state.clone()),
            Path(token.clone()),
            form(&[
                ("q3_stage", "pilote"),
                ("q4_roadmap", "3"),
                ("q7_talents", "4"),
                ("q9_culture", "2"),
                ("q11_obstacle", "budget"),
                ("free_text", "trop lent a decider"),
            ]),
        )
        .await
        .expect("premiere soumission");
        assert_eq!(res.status(), StatusCode::SEE_OTHER);

        // Une reponse persistee.
        let n: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM extended_response")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(n.0, 1);

        // Seconde soumission avec le meme token : 409 AlreadyResponded.
        let err = submit_invitee(
            State(state),
            Path(token),
            form(&[("q3_stage", "pilote"), ("q4_roadmap", "3")]),
        )
        .await
        .unwrap_err();
        assert_eq!(err.into_response().status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn show_tracking_montre_les_compteurs_sans_reponse_individuelle() {
        let (state, _) = state_de_test().await;
        let (cid, token) = campagne_avec_invite(&state).await;

        submit_invitee(
            State(state.clone()),
            Path(token),
            form(&[
                ("q3_stage", "pilote"),
                ("q4_roadmap", "3"),
                ("free_text", "verbatim secret du terrain"),
            ]),
        )
        .await
        .expect("soumission");

        let res = show_tracking(State(state), Path(cid))
            .await
            .expect("tracking");
        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8_lossy(&body);
        // Le compteur du role Decideur (1) est present, mais aucune valeur de
        // reponse individuelle ne fuite.
        assert!(html.contains("Décideur"));
        assert!(
            !html.contains("verbatim secret du terrain"),
            "aucune reponse individuelle ne doit apparaitre sur la page de suivi"
        );
    }

    #[tokio::test]
    async fn show_tracking_affiche_les_liens_d_invitation_a_partager() {
        let (state, _) = state_de_test().await;
        let (cid, token) = campagne_avec_invite(&state).await;

        let res = show_tracking(State(state.clone()), Path(cid))
            .await
            .expect("tracking");
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8_lossy(&body);

        // La section de partage et le lien complet (base_url + token) sont presents.
        assert!(html.contains("Liens à partager"));
        let lien_attendu = format!("{}/invite/{}", state.config.base_url, token);
        assert!(
            html.contains(&lien_attendu),
            "le lien d'invitation complet doit apparaitre sur le suivi"
        );
    }

    #[test]
    fn stage_to_score_mappe_les_libelles() {
        assert_eq!(stage_to_score("aucun"), 1);
        assert_eq!(stage_to_score("pilote"), 3);
        assert_eq!(stage_to_score("echelle"), 5);
        assert_eq!(stage_to_score("9"), 5, "borne haute");
        assert_eq!(stage_to_score("inconnu"), 3, "valeur mediane par defaut");
    }
}

// =============================================================================
// T-02-18 : parcours end to end et graceful degradation
//
// Ces tests exercent la feature de bout en bout AU TRAVERS DU ROUTER REEL
// (`crate::routes::router`) via `tower::ServiceExt::oneshot` (aucun bind de
// socket, contrainte d'environnement) et de `crate::scheduler::run_tick` (tick
// de scheduler sans boucle). Ils couvrent les acceptance criteria #1 a #10 de
// `specs/02-multi-respondent/spec.md`, complementent les tests unitaires deja en
// place (qui appellent les handlers directement) et ne dupliquent pas leurs
// fixtures : un helper local seede un audit solo COMPLET (necessaire au rendu
// PDF) et monte l'`AppState` + le `Router`.
//
// Provider : `StubProvider` (capture les emails, aucun envoi reel) ; pour la
// graceful degradation, un `FailingProvider` local qui echoue toujours.
// Les tests qui compilent un PDF Typst sont `#[serial_test::serial(typst)]`.
#[cfg(test)]
mod e2e {
    use super::*;
    use crate::config::AppConfig;
    use crate::email::{EmailProvider, OutgoingEmail, StubProvider};
    use crate::extended::campaign::{self, CampaignState};
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use axum::Router;
    use chrono::{Duration as ChronoDuration, Utc};
    use std::sync::Arc;
    use tower::ServiceExt;

    /// Monte un `AppState` de test (SQLite memoire mono-connexion + migrations),
    /// seede un audit solo COMPLET (answers et `completed_at` requis pour que
    /// `ReportData::build` rende un PDF non degrade), et renvoie l'etat, le
    /// `StubProvider` clone (inspection des envois) et le `Router` de production.
    async fn monter(
        email: Arc<dyn EmailProvider>,
        stub: Option<StubProvider>,
    ) -> (AppState, Option<StubProvider>, Router) {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture SQLite memoire");
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .expect("migrations");
        // Audit solo complet : memes cles que les fixtures de report.rs / scheduler.
        let answers = serde_json::json!({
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
        .to_string();
        sqlx::query(
            "INSERT INTO assessment \
                 (id, siren, company_name, naf_code, size_bucket, answers, enrichment, \
                  completed_at, created_at) \
             VALUES ('a1', '123456789', 'Acme', '62.01Z', 'PE', ?, '{}', \
                  '2026-05-01T10:00:00+00:00', datetime('now'))",
        )
        .bind(answers)
        .execute(&db)
        .await
        .expect("seed assessment complet");

        let state = AppState {
            config: AppConfig::for_tests(),
            db,
            http: reqwest::Client::new(),
            token_cache: Arc::new(tokio::sync::RwLock::new(None)),
            email,
        };
        let router = crate::routes::router(state.clone());
        (state, stub, router)
    }

    /// Variante avec `StubProvider` (le cas nominal).
    async fn monter_stub() -> (AppState, StubProvider, Router) {
        let stub = StubProvider::new();
        let (state, stub, router) = monter(Arc::new(stub.clone()), Some(stub)).await;
        (state, stub.expect("stub fourni"), router)
    }

    /// Joue une requete au travers du router reel et renvoie la reponse complete.
    /// Le router est clone car `oneshot` consomme le service.
    async fn appel(router: &Router, req: Request<Body>) -> axum::response::Response {
        router
            .clone()
            .oneshot(req)
            .await
            .expect("appel du router de test")
    }

    /// GET au travers du router.
    async fn get(router: &Router, uri: &str) -> axum::response::Response {
        appel(
            router,
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("requete GET"),
        )
        .await
    }

    /// POST form-urlencoded au travers du router (sans suivre la redirection).
    async fn post_form(
        router: &Router,
        uri: &str,
        pairs: &[(&str, &str)],
    ) -> axum::response::Response {
        let body = pairs
            .iter()
            .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        appel(
            router,
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .expect("requete POST"),
        )
        .await
    }

    /// Encodage URL minimal suffisant pour les valeurs de test (espaces, @, accents
    /// absents). On encode espace, & et = pour rester correct.
    fn url_encode(s: &str) -> String {
        let mut out = String::new();
        for b in s.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(b as char)
                }
                b' ' => out.push_str("+"),
                other => out.push_str(&format!("%{other:02X}")),
            }
        }
        out
    }

    /// Corps complet d'une reponse en bytes.
    async fn corps(response: axum::response::Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("lecture du corps")
            .to_vec()
    }

    /// Corps complet en String (UTF-8).
    async fn corps_str(response: axum::response::Response) -> String {
        String::from_utf8(corps(response).await).expect("corps UTF-8")
    }

    /// Attend que le stub ait capture `expected` messages (envois fire and forget
    /// via `tokio::spawn`), avec une borne pour ne jamais bloquer le test.
    async fn attendre_messages(stub: &StubProvider, expected: usize) -> Vec<OutgoingEmail> {
        for _ in 0..400 {
            let sent = stub.sent();
            if sent.len() >= expected {
                return sent;
            }
            tokio::task::yield_now().await;
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        stub.sent()
    }

    /// Extrait les tokens d'invitation `/invite/<token>` depuis les corps HTML des
    /// emails d'invitation captures (le parcours invite passe par ces liens).
    fn tokens_depuis_emails(emails: &[OutgoingEmail]) -> Vec<String> {
        emails
            .iter()
            .filter_map(|m| {
                let idx = m.html_body.find("/invite/")? + "/invite/".len();
                let reste = &m.html_body[idx..];
                // Le token s'arrete au premier caractere non base64url (ici `"`).
                let token: String = reste
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                    .collect();
                if token.is_empty() {
                    None
                } else {
                    Some(token)
                }
            })
            .collect()
    }

    /// Provider qui echoue toujours, pour la graceful degradation (T-02-18).
    #[derive(Debug)]
    struct FailingProvider;

    #[axum::async_trait]
    impl EmailProvider for FailingProvider {
        async fn send(&self, _msg: &OutgoingEmail) -> AppResult<()> {
            Err(AppError::EmailSend("relais SMTP en echec (test)".into()))
        }
    }

    // -------------------------------------------------------------------------
    // SCENARIO 1 : parcours nominal complet de bout en bout.
    // Couvre AC #1 (proposition), #2 (3 invites + roles), #3 (liens uniques),
    // #6 (suivi par role sans reponse individuelle), #7 (cloture + envoi rapport),
    // #8 (sections etendues + divergence dans le PDF).
    // -------------------------------------------------------------------------
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn parcours_nominal_complet() {
        let (state, stub, router) = monter_stub().await;

        // AC #1 : la page de proposition est servable apres l'audit solo.
        let res = get(&router, "/audit/a1/extend").await;
        assert_eq!(res.status(), StatusCode::OK, "page de proposition (AC #1)");

        // AC #2 + #3 : POST de creation avec 3 invites de roles varies.
        let res = post_form(
            &router,
            "/audit/a1/extend",
            &[
                ("commissioner_email", "boss@example.test"),
                ("email_0", "ceo@example.test"),
                ("role_0", "decideur"),
                ("email_1", "ops@example.test"),
                ("role_1", "operationnel"),
                ("email_2", "cto@example.test"),
                ("role_2", "technique"),
            ],
        )
        .await;
        assert_eq!(
            res.status(),
            StatusCode::SEE_OTHER,
            "creation valide redirige vers le suivi"
        );
        let tracking_loc = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("redirection vers le suivi")
            .to_string();
        assert!(tracking_loc.starts_with("/campaign/"));

        // 3 emails d'invitation captures, liens /invite/<token> distincts (AC #3).
        let emails = attendre_messages(&stub, 3).await;
        assert_eq!(emails.len(), 3, "3 invitations envoyees");
        let tokens = tokens_depuis_emails(&emails);
        assert_eq!(tokens.len(), 3, "3 liens d'invitation extraits");
        let distincts: std::collections::HashSet<_> = tokens.iter().collect();
        assert_eq!(distincts.len(), 3, "liens d'invitation distincts (AC #3)");

        // Chaque token mene a un questionnaire (200), puis on soumet une reponse.
        // Decideur optimiste, terrain (operationnel) pessimiste, technique median.
        // Le role retenu pour la reponse est l'expected_role de l'invitation (pas
        // la valeur du form), on retrouve donc la divergence par profil.
        let reponses: [(&str, &[(&str, &str)]); 3] = [
            (
                &tokens[0],
                &[
                    ("q3_stage", "echelle"),
                    ("q4_roadmap", "5"),
                    ("q7_talents", "5"),
                    ("q9_culture", "5"),
                    ("q11_obstacle", "budget"),
                    (
                        "free_text",
                        "La direction avance vite et croit au potentiel.",
                    ),
                ],
            ),
            (
                &tokens[1],
                &[
                    ("q3_stage", "aucun"),
                    ("q4_roadmap", "1"),
                    ("q7_talents", "1"),
                    ("q9_culture", "1"),
                    ("q11_obstacle", "competences"),
                    (
                        "free_text",
                        "Sur le terrain on ne voit aucun changement concret.",
                    ),
                ],
            ),
            (
                &tokens[2],
                &[
                    ("q3_stage", "pilote"),
                    ("q4_roadmap", "3"),
                    ("q7_talents", "3"),
                    ("q9_culture", "3"),
                    ("q11_obstacle", "donnees"),
                    (
                        "free_text",
                        "Les donnees ne sont pas pretes pour passer a l'echelle.",
                    ),
                ],
            ),
        ];
        for (token, form) in reponses {
            let res_get = get(&router, &format!("/invite/{token}")).await;
            assert_eq!(
                res_get.status(),
                StatusCode::OK,
                "questionnaire invite servable"
            );
            let res_post = post_form(&router, &format!("/invite/{token}"), form).await;
            assert_eq!(
                res_post.status(),
                StatusCode::SEE_OTHER,
                "soumission acceptee (redirige vers thanks)"
            );
        }

        // 3 reponses persistees.
        let n: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM extended_response")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(n.0, 3, "3 reponses enregistrees");

        // AC #6 : la page de suivi montre les compteurs par role et n'expose AUCUN
        // verbatim ni valeur de reponse individuelle.
        let res = get(&router, &tracking_loc).await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        assert!(html.contains("Décideur"));
        for fuite in [
            "La direction avance vite",
            "on ne voit aucun changement",
            "ne sont pas pretes",
        ] {
            assert!(
                !html.contains(fuite),
                "le suivi ne doit exposer aucune reponse individuelle : {fuite:?}"
            );
        }

        // AC #7 : la cloture opportuniste a ferme la campagne des la 3e reponse.
        // Le tick du scheduler genere et envoie le rapport etendu.
        let cid = tracking_loc
            .trim_start_matches("/campaign/")
            .trim_end_matches("/tracking")
            .to_string();
        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            c.state,
            CampaignState::Closed,
            "cloture opportuniste a 3 reponses (AC #7)"
        );

        let bilan = crate::scheduler::run_tick(&state, Utc::now())
            .await
            .expect("tick");
        assert_eq!(bilan.reports_sent, 1, "1 rapport etendu envoye (AC #7)");

        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::ReportSent);

        // 1 email de rapport capture (en plus des 3 invitations), lien tokenise.
        let tous = attendre_messages(&stub, 4).await;
        assert_eq!(tous.len(), 4, "3 invitations + 1 rapport");
        let rapport = tous
            .iter()
            .find(|m| m.html_body.contains("/rapport-etendu/"))
            .expect("email de rapport etendu");
        assert_eq!(rapport.to, "boss@example.test");
        let idx = rapport.html_body.find("/rapport-etendu/").unwrap() + "/rapport-etendu/".len();
        let report_token: String = rapport.html_body[idx..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        assert!(!report_token.is_empty(), "token de rapport present");

        // AC #8 : GET /rapport-etendu/<token> sert un PDF qui contient les sections
        // etendues et reflete la divergence decideur / terrain.
        let res = get(&router, &format!("/rapport-etendu/{report_token}")).await;
        assert_eq!(res.status(), StatusCode::OK, "rapport etendu servi");
        assert_eq!(
            res.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("application/pdf")
        );
        let pdf = corps(res).await;
        assert!(pdf.starts_with(b"%PDF-"), "en-tete PDF");

        let texte = crate::report::pdf::pdf_text::texte_pdf(&pdf);
        let ext = &crate::i18n::Catalog::global().get(Locale::Fr).extended;
        for titre in [
            ext.consensus_title.as_str(),
            ext.frictions_title.as_str(),
            ext.verbatims_title.as_str(),
        ] {
            assert!(
                texte.contains(titre),
                "section etendue absente du PDF : {titre:?}"
            );
        }
        // La divergence est materialisee : au moins un verbatim du terrain et le
        // tableau de consensus (ecart-type ou moyenne) figurent dans le rapport.
        let texte_min = texte.to_lowercase();
        assert!(
            texte_min.contains(&ext.consensus_stddev_label.to_lowercase())
                || texte_min.contains(&ext.consensus_mean_label.to_lowercase()),
            "le rapport doit porter la mesure de consensus (divergence)"
        );
        assert!(
            texte.contains("terrain") || texte.contains("donnees") || texte.contains("direction"),
            "au moins un verbatim reflete la divergence decideur / terrain"
        );

        // Anonymat : aucune adresse email d'invite ne fuit dans le PDF (AC #5/#9).
        for email_invite in ["ceo@example.test", "ops@example.test", "cto@example.test"] {
            assert!(
                !texte.contains(email_invite),
                "aucune donnee nominative invite ne doit apparaitre dans le rapport : {email_invite}"
            );
        }
    }

    // -------------------------------------------------------------------------
    // SCENARIO 2 : cloture par delai (AC #7). Moins de 3 reponses mais deadline
    // depassee (opened_at recule a J-8) : le tick clot ET envoie le rapport.
    // -------------------------------------------------------------------------
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn cloture_par_delai_envoie_le_rapport() {
        let (state, stub, _router) = monter_stub().await;
        let now = Utc::now();
        // Campagne ouverte il y a 8 jours, 1 seule reponse (< 3).
        let c = campaign::insert(
            &state.db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            now - ChronoDuration::days(8),
        )
        .await
        .unwrap();
        crate::extended::response::insert(
            &state.db,
            &c.id,
            Role::Decideur,
            &serde_json::json!({"q3_stage": 4, "q7_talents": 4, "q9_culture": 4}),
            Some("un seul avis pour le moment"),
            now,
        )
        .await
        .unwrap();

        let bilan = crate::scheduler::run_tick(&state, now).await.expect("tick");
        assert_eq!(bilan.closed, 1, "close par delai malgre < 3 reponses");
        assert_eq!(bilan.reports_sent, 1, "rapport envoye");

        let c = campaign::find_by_id(&state.db, &c.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::ReportSent);
        let sent = attendre_messages(&stub, 1).await;
        assert!(sent
            .iter()
            .any(|m| m.html_body.contains("/rapport-etendu/")));
    }

    // -------------------------------------------------------------------------
    // SCENARIO 3 : anti double reponse. Un 2e POST avec le meme token => 409.
    // -------------------------------------------------------------------------
    #[tokio::test]
    async fn double_reponse_meme_token_renvoie_409() {
        let (_state, stub, router) = monter_stub().await;
        post_form(
            &router,
            "/audit/a1/extend",
            &[
                ("commissioner_email", "boss@example.test"),
                ("email_0", "a@example.test"),
                ("role_0", "decideur"),
                ("email_1", "b@example.test"),
                ("role_1", "manager"),
                ("email_2", "c@example.test"),
                ("role_2", "technique"),
            ],
        )
        .await;
        let emails = attendre_messages(&stub, 3).await;
        let token = tokens_depuis_emails(&emails)
            .into_iter()
            .next()
            .expect("au moins un token");

        let form = &[("q3_stage", "pilote"), ("q4_roadmap", "3")];
        let res1 = post_form(&router, &format!("/invite/{token}"), form).await;
        assert_eq!(res1.status(), StatusCode::SEE_OTHER, "1re reponse acceptee");
        let res2 = post_form(&router, &format!("/invite/{token}"), form).await;
        assert_eq!(
            res2.status(),
            StatusCode::CONFLICT,
            "2e reponse avec le meme token refusee (409)"
        );
    }

    // -------------------------------------------------------------------------
    // SCENARIO 4 : anti-abus (AC #10 borne). Une 2e campagne pour le meme SIREN
    // dans les 6 mois => 409. Un nombre d'invites hors 3-8 => 400.
    // -------------------------------------------------------------------------
    #[tokio::test]
    async fn anti_abus_seconde_campagne_meme_siren_409() {
        let (_state, _stub, router) = monter_stub().await;
        let invites = &[
            ("commissioner_email", "boss@example.test"),
            ("email_0", "a@example.test"),
            ("role_0", "decideur"),
            ("email_1", "b@example.test"),
            ("role_1", "manager"),
            ("email_2", "c@example.test"),
            ("role_2", "technique"),
        ];
        let res1 = post_form(&router, "/audit/a1/extend", invites).await;
        assert_eq!(res1.status(), StatusCode::SEE_OTHER, "1re campagne ok");
        let res2 = post_form(&router, "/audit/a1/extend", invites).await;
        assert_eq!(
            res2.status(),
            StatusCode::CONFLICT,
            "2e campagne meme SIREN dans 6 mois => 409 (AC #10)"
        );
    }

    #[tokio::test]
    async fn nombre_d_invites_hors_bornes_renvoie_400() {
        let (_state, _stub, router) = monter_stub().await;
        // 2 invites (< 3).
        let res = post_form(
            &router,
            "/audit/a1/extend",
            &[
                ("commissioner_email", "boss@example.test"),
                ("email_0", "a@example.test"),
                ("role_0", "decideur"),
                ("email_1", "b@example.test"),
                ("role_1", "manager"),
            ],
        )
        .await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "2 invites => 400");
    }

    // -------------------------------------------------------------------------
    // SCENARIO 5 : graceful degradation email. Avec un provider en echec, la
    // creation de campagne reussit (invitations persistees) et le tick ne pose
    // pas report_sent_at (campagne rejouable). Aucune panique.
    // -------------------------------------------------------------------------
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn graceful_degradation_provider_en_echec() {
        let (state, _none, router) = monter(Arc::new(FailingProvider), None).await;

        // La creation reussit malgre l'echec d'envoi (fire and forget, error! avale).
        let res = post_form(
            &router,
            "/audit/a1/extend",
            &[
                ("commissioner_email", "boss@example.test"),
                ("email_0", "a@example.test"),
                ("role_0", "decideur"),
                ("email_1", "b@example.test"),
                ("role_1", "manager"),
                ("email_2", "c@example.test"),
                ("role_2", "technique"),
            ],
        )
        .await;
        assert_eq!(
            res.status(),
            StatusCode::SEE_OTHER,
            "creation reussit malgre l'echec d'envoi (graceful degradation)"
        );

        // 3 invitations bien persistees (le parcours n'est pas interrompu).
        let n: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM invitation")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(n.0, 3, "invitations persistees malgre l'echec email");

        // On force la cloture par delai puis on tick : l'envoi du rapport echoue,
        // report_sent_at reste NULL, la campagne reste close (rejouable).
        let cid: (String,) = sqlx::query_as("SELECT id FROM campaign LIMIT 1")
            .fetch_one(&state.db)
            .await
            .unwrap();
        sqlx::query("UPDATE campaign SET opened_at = ? WHERE id = ?")
            .bind((Utc::now() - ChronoDuration::days(8)).to_rfc3339())
            .bind(&cid.0)
            .execute(&state.db)
            .await
            .unwrap();

        let bilan = crate::scheduler::run_tick(&state, Utc::now())
            .await
            .expect("tick reste Ok malgre l'echec d'envoi");
        assert_eq!(bilan.closed, 1, "campagne close par delai");
        assert_eq!(bilan.reports_sent, 0, "aucun rapport marque envoye");

        let c = campaign::find_by_id(&state.db, &cid.0)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::Closed, "campagne rejouable");
        assert!(c.report_sent_at.is_none(), "report_sent_at non pose");
    }

    // -------------------------------------------------------------------------
    // SCENARIO 6 : purge RGPD (AC #9). Une campagne report_sent il y a 31 jours
    // est purgee : emails et tokens effaces, reponses agregees conservees.
    // -------------------------------------------------------------------------
    #[tokio::test]
    async fn purge_rgpd_efface_le_nominatif_et_conserve_les_reponses() {
        let (state, _stub, _router) = monter_stub().await;
        let now = Utc::now();
        let c = campaign::insert(
            &state.db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            now - ChronoDuration::days(40),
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
        crate::extended::response::insert(
            &state.db,
            &c.id,
            Role::Decideur,
            &serde_json::json!({"q3_stage": 3}),
            Some("verbatim agrege a conserver"),
            now,
        )
        .await
        .unwrap();
        // Pose un token de partage et marque report_sent il y a 31 jours.
        campaign::set_report_token(&state.db, &c.id, &crate::report::token::generate(), now)
            .await
            .unwrap();
        sqlx::query("UPDATE campaign SET state = 'report_sent', report_sent_at = ? WHERE id = ?")
            .bind((now - ChronoDuration::days(31)).to_rfc3339())
            .bind(&c.id)
            .execute(&state.db)
            .await
            .unwrap();

        let bilan = crate::scheduler::run_tick(&state, now).await.expect("tick");
        assert_eq!(bilan.purged, 1, "1 campagne purgee a J+31 (AC #9)");

        // Nominatif efface : commissioner_email, invitee_email, token, report_token.
        let purged = campaign::find_by_id(&state.db, &c.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(purged.state, CampaignState::Purged);
        assert!(
            purged.commissioner_email.is_none(),
            "email commanditaire efface"
        );

        let inv: (Option<String>, Option<String>) =
            sqlx::query_as("SELECT token, invitee_email FROM invitation WHERE campaign_id = ?")
                .bind(&c.id)
                .fetch_one(&state.db)
                .await
                .unwrap();
        assert!(inv.0.is_none(), "token d'invitation efface");
        assert!(inv.1.is_none(), "email invite efface");

        // Note : la purge (plan T-02-12) efface le NOMINATIF (emails + token
        // d'invitation). Le `report_token` de partage, lui, n'est pas une donnee
        // nominative (il ne lie aucune personne ni aucune reponse, juste la
        // campagne agregee) et son expiration naturelle est calee sur la fenetre de
        // purge. On ne l'exige donc PAS NULL ici, conforme au contrat documente.

        // Reponse agregee conservee (donnee anonyme, rattachee au seul role).
        let resp: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM extended_response WHERE campaign_id = ?")
                .bind(&c.id)
                .fetch_one(&state.db)
                .await
                .unwrap();
        assert_eq!(resp.0, 1, "reponse agregee conservee apres purge");
    }

    // -------------------------------------------------------------------------
    // SCENARIO 7 : anonymat structurel (AC #5, #9). Une extended_response ne porte
    // jamais ni token ni email : la table ne contient meme pas ces colonnes, et le
    // schema ne lie une reponse qu'a campaign_id + role. C'est l'anonymisation par
    // construction du plan (dissociation RGPD), independante de la purge.
    // -------------------------------------------------------------------------
    #[tokio::test]
    async fn extended_response_ne_porte_aucune_donnee_nominative() {
        let (state, _stub, _router) = monter_stub().await;
        let cols: Vec<(i64, String, String, i64, Option<String>, i64)> =
            sqlx::query_as("PRAGMA table_info(extended_response)")
                .fetch_all(&state.db)
                .await
                .unwrap();
        let noms: std::collections::HashSet<String> =
            cols.into_iter().map(|c| c.1.to_lowercase()).collect();
        for interdit in ["token", "invitation_id", "invitee_email", "email"] {
            assert!(
                !noms.contains(interdit),
                "extended_response ne doit PAS porter la colonne {interdit:?} (dissociation RGPD)"
            );
        }
        // Et porte bien campaign_id + role (rattachement minimal).
        assert!(noms.contains("campaign_id"));
        assert!(noms.contains("role"));
    }
}
