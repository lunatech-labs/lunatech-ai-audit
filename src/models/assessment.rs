//! Modèle d'un audit AI-Readiness en cours ou complété.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assessment {
    pub id: String,
    pub siren: String,
    pub company_name: String,
    pub naf_code: Option<String>,
    pub size_bucket: Option<String>,
    pub answers: serde_json::Value,
    pub enrichment: serde_json::Value,
    pub email: Option<String>,
    pub consent_recontact: bool,
    /// Date de creation de l'audit (TEXT ISO 8601 UTC), nullable.
    pub created_at: Option<String>,
    /// Date de finalisation de l'audit (TEXT ISO 8601 UTC), nullable tant que
    /// le parcours n'est pas termine.
    pub completed_at: Option<String>,
    /// Token de partage public du rapport (base64url, 43 caracteres), nullable.
    pub report_token: Option<String>,
    /// Date d'expiration du token de partage (TEXT ISO 8601 UTC), nullable.
    pub report_token_expires_at: Option<String>,
    /// Locale figee a l'envoi de l'email de partage (`fr` ou `en`), nullable.
    pub report_token_locale: Option<String>,
}

impl Assessment {
    pub async fn load(db: &sqlx::SqlitePool, id: &str) -> AppResult<Self> {
        type Row = (
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<bool>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        );
        let row: Row = sqlx::query_as(
            "SELECT id, siren, company_name, naf_code, size_bucket, answers, enrichment, email, \
             consent_recontact, created_at, completed_at, report_token, report_token_expires_at, \
             report_token_locale \
             FROM assessment WHERE id = ?",
        )
        .bind(id)
        .fetch_one(db)
        .await?;

        Ok(Self {
            id: row.0,
            siren: row.1,
            company_name: row.2,
            naf_code: row.3,
            size_bucket: row.4,
            answers: row
                .5
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| serde_json::json!({})),
            enrichment: row
                .6
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| serde_json::json!({})),
            email: row.7,
            consent_recontact: row.8.unwrap_or(false),
            created_at: row.9,
            completed_at: row.10,
            report_token: row.11,
            report_token_expires_at: row.12,
            report_token_locale: row.13,
        })
    }
}
