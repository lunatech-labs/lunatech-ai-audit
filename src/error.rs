//! Types d'erreur unifiés pour l'application.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("ressource introuvable")]
    NotFound,

    #[error("entrée invalide : {0}")]
    BadRequest(String),

    #[error("erreur base de données : {0}")]
    Database(#[from] sqlx::Error),

    #[error("erreur HTTP externe : {0}")]
    Http(#[from] reqwest::Error),

    #[error("erreur interne : {0}")]
    Internal(#[from] anyhow::Error),

    #[error("erreur de template : {0}")]
    Template(#[from] askama::Error),

    /// Échec de la génération du rapport PDF (diagnostics Typst formatés en
    /// chaîne lisible côté serveur, jamais exposés bruts au client).
    #[error("erreur de génération PDF : {0}")]
    Pdf(String),

    /// Échec de la génération d'un graphique (radar ou barres comparatives)
    /// via plotters, ou de l'écriture du SVG en mémoire.
    #[error("erreur de génération de graphique : {0}")]
    Chart(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "Introuvable".to_string()),
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            _ => {
                tracing::error!("erreur serveur : {:?}", self);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Erreur interne".to_string(),
                )
            }
        };
        (status, msg).into_response()
    }
}

pub type AppResult<T> = std::result::Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_error_message_fr_sans_em_dash() {
        let err = AppError::Pdf("compilation".to_string());
        let msg = err.to_string();
        assert!(msg.contains("erreur de génération PDF"));
        assert!(msg.contains("compilation"));
        // Règle Lunatech : pas d'em dash dans les sorties.
        assert!(!msg.contains('\u{2014}'));
    }

    #[test]
    fn chart_error_message_fr_sans_em_dash() {
        let err = AppError::Chart("svg".to_string());
        let msg = err.to_string();
        assert!(msg.contains("erreur de génération de graphique"));
        assert!(msg.contains("svg"));
        // Règle Lunatech : pas d'em dash dans les sorties.
        assert!(!msg.contains('\u{2014}'));
    }
}
