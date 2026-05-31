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
                        "Nombre d'invites invalide : attendu 3 a 8, recu {n}."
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
        }
        .render(),
    ))
}

/// Libelle FR sobre de l'etat d'une campagne pour la page de suivi.
fn state_label(state: CampaignState) -> String {
    match state {
        CampaignState::Open => "ouverte (en attente de reponses)",
        CampaignState::Closed => "close (rapport en cours de generation)",
        CampaignState::ReportSent => "rapport envoye",
        CampaignState::Purged => "donnees purgees",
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
    let pdf = crate::report::pdf::render_extended_pdf(data).await?;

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
        assert!(html.contains("Decideur"));
        assert!(
            !html.contains("verbatim secret du terrain"),
            "aucune reponse individuelle ne doit apparaitre sur la page de suivi"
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
