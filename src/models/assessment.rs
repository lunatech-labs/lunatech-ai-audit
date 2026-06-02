//! Modèle d'un audit AI-Readiness en cours ou complété.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;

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
    /// Date de creation de l'audit (colonne `timestamptz` UTC), nullable.
    pub created_at: Option<DateTime<Utc>>,
    /// Date de finalisation de l'audit (colonne `timestamptz` UTC), nullable tant
    /// que le parcours n'est pas termine.
    pub completed_at: Option<DateTime<Utc>>,
    /// Token de partage public du rapport (base64url, 43 caracteres), nullable.
    pub report_token: Option<String>,
    /// Date d'expiration du token de partage (colonne `timestamptz` UTC), nullable.
    pub report_token_expires_at: Option<DateTime<Utc>>,
    /// Locale figee a l'envoi de l'email de partage (`fr` ou `en`), nullable.
    pub report_token_locale: Option<String>,
}

/// Tuple des colonnes lues par les requetes de chargement d'un audit. Ordre
/// strictement aligne sur le `SELECT` de [`SELECT_COLUMNS`].
type AssessmentRow = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<bool>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<String>,
    Option<DateTime<Utc>>,
    Option<String>,
);

/// Liste des colonnes selectionnees, partagee par `load` et `load_by_token`
/// pour garantir un mapping identique.
const SELECT_COLUMNS: &str =
    "id, siren, company_name, naf_code, size_bucket, answers, enrichment, email, \
     consent_recontact, created_at, completed_at, report_token, report_token_expires_at, \
     report_token_locale";

impl Assessment {
    /// Reconstruit un `Assessment` a partir d'une ligne brute. Les colonnes
    /// `answers` et `enrichment` sont desserialisees en JSON, avec repli sur un
    /// objet vide si elles sont nulles ou illisibles (graceful degradation).
    fn from_row(row: AssessmentRow) -> Self {
        Self {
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
        }
    }

    /// Charge un audit par son identifiant. Renvoie une erreur si l'audit est
    /// absent (`fetch_one`).
    pub async fn load(db: &crate::Db, id: &str) -> AppResult<Self> {
        let sql = format!("SELECT {SELECT_COLUMNS} FROM assessment WHERE id = $1");
        let row: AssessmentRow = sqlx::query_as(&sql).bind(id).fetch_one(db).await?;
        Ok(Self::from_row(row))
    }

    /// Charge un audit par son token de partage public.
    ///
    /// Renvoie `Ok(None)` si aucun audit ne porte ce token (lien inconnu), sans
    /// distinguer ce cas d'un token expire : la route appelante (T-03-25)
    /// applique ensuite les controles d'expiration et de completude. Reutilise
    /// le meme mapping de colonnes que [`Assessment::load`].
    pub async fn load_by_token(db: &crate::Db, token: &str) -> AppResult<Option<Self>> {
        let sql = format!("SELECT {SELECT_COLUMNS} FROM assessment WHERE report_token = $1");
        let row: Option<AssessmentRow> =
            sqlx::query_as(&sql).bind(token).fetch_optional(db).await?;
        Ok(row.map(Self::from_row))
    }
}
