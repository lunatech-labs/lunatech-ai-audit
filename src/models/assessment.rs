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
}

impl Assessment {
    pub async fn load(db: &sqlx::SqlitePool, id: &str) -> AppResult<Self> {
        let row: (String, String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<bool>) =
            sqlx::query_as(
                "SELECT id, siren, company_name, naf_code, size_bucket, answers, enrichment, email, consent_recontact \
                 FROM assessment WHERE id = ?"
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
        })
    }
}
