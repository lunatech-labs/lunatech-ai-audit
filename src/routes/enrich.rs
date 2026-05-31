//! Création d'un audit + lancement de l'enrichissement parallèle.
//!
//! POST /audit  body: { siren_or_name: "..." }
//! - Identifie l'entreprise via API Recherche d'Entreprises ou Sirene.
//! - Lance en parallèle (tokio::join!) les appels INSEE, France Travail, GitHub, BODACC, scraping.
//! - Persiste l'audit en SQLite et redirige vers /audit/:id/step/1.

use crate::enrichment;
use crate::models::Company;
use crate::{
    error::{AppError, AppResult},
    AppState,
};
use axum::extract::State;
use axum::response::Redirect;
use axum::Form;
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct StartForm {
    pub siren_or_name: String,
}

pub async fn start_audit(
    State(state): State<AppState>,
    Form(form): Form<StartForm>,
) -> AppResult<Redirect> {
    let query = form.siren_or_name.trim();
    if query.is_empty() {
        return Err(AppError::BadRequest(
            "Indiquez un SIREN ou un nom d'entreprise".into(),
        ));
    }

    // 1. Identifier l'entreprise.
    let company =
        enrichment::recherche_entreprises::find(&state.http, &state.config, query).await?;

    // 2. Enrichir et persister, puis rediriger vers le questionnaire.
    let id = create_audit(&state, company).await?;
    Ok(Redirect::to(&format!("/audit/{}/step/1", id)))
}

/// Enrichit une entreprise déjà identifiée et persiste l'audit, renvoyant son id.
///
/// Lance en parallèle les appels d'enrichissement (INSEE, France Travail, GitHub,
/// BODACC, scraping) en dégradation gracieuse (on continue si une source échoue,
/// `null` dans le blob), puis insère la ligne `assessment`. Extraite de
/// `start_audit` pour être réutilisée par tous les chemins d'identification
/// (SIREN/SIRET direct, entité choisie, établissement choisi) sans dupliquer la
/// logique et sans changer le comportement du chemin existant.
async fn create_audit(state: &AppState, company: Company) -> AppResult<Uuid> {
    // Enrichissements en parallèle (graceful degradation : on continue si une source échoue).
    let (sirene, france_travail, github, bodacc, website) = tokio::join!(
        enrichment::insee_sirene::lookup(&state.http, &state.config, &company.siren),
        enrichment::france_travail::offers_for(
            &state.http,
            &state.config,
            &state.token_cache,
            &company.name,
            &company.siren
        ),
        enrichment::github::lookup_org(&state.http, &state.config, &company.name),
        enrichment::bodacc::recent_for(&state.http, &state.config, &company.siren),
        enrichment::website_scraper::scrape(&state.http, company.website.as_deref()),
    );

    let id = Uuid::new_v4();
    let enrichment_blob = serde_json::json!({
        "company": company,
        "sirene": sirene.ok(),
        "france_travail": france_travail.ok(),
        "github": github.ok(),
        "bodacc": bodacc.ok(),
        "website": website.ok(),
    });

    sqlx::query(
        "INSERT INTO assessment (id, siren, company_name, naf_code, size_bucket, created_at, enrichment) \
         VALUES (?, ?, ?, ?, ?, datetime('now'), ?)"
    )
    .bind(id.to_string())
    .bind(&company.siren)
    .bind(&company.name)
    .bind(&company.naf_code)
    .bind(&company.size_bucket)
    .bind(enrichment_blob.to_string())
    .execute(&state.db)
    .await?;

    Ok(id)
}
