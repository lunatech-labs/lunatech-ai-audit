//! Routes Axum.
//!
//! Voir docs/ARCHITECTURE.md pour la liste complète des endpoints.

use crate::AppState;
use axum::{
    routing::{get, post},
    Router,
};

mod enrich;
mod home;
mod questionnaire;
mod report;

pub fn router(state: AppState) -> Router {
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
        // API health
        .route("/health", get(|| async { "ok" }))
        .with_state(state)
}
