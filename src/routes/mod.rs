//! Routes Axum.
//!
//! Voir docs/ARCHITECTURE.md pour la liste complète des endpoints.

use crate::AppState;
use axum::{
    routing::{get, post},
    Router,
};
use tower_sessions::{MemoryStore, SessionManagerLayer};

mod enrich;
mod home;
mod preferences;
mod public_report;
mod questionnaire;
mod report;

pub fn router(state: AppState) -> Router {
    // Session signee cote serveur pour persister la locale courante (spec 03).
    // Store memoire pour la V1, cookie non-secure en dev (HTTP local).
    let session_layer = SessionManagerLayer::new(MemoryStore::default()).with_secure(false);

    Router::new()
        // Accueil + démarrage
        .route("/", get(home::index))
        .route("/audit", post(enrich::start_audit))
        // Questionnaire (HTMX)
        .route(
            "/audit/:id/step/:n",
            get(questionnaire::show_step).post(questionnaire::submit_step),
        )
        // Résultats
        .route("/audit/:id/result", get(report::show_result))
        .route("/audit/:id/report.pdf", get(report::download_pdf))
        // Acces public au rapport par token de partage (spec 03, T-03-25)
        .route("/rapport/:token", get(public_report::serve_pdf_by_token))
        // Preference de langue (spec 03)
        .route("/preferences/locale", post(preferences::set_locale))
        // API health
        .route("/health", get(|| async { "ok" }))
        .layer(session_layer)
        .with_state(state)
}
