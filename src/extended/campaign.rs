//! Campagne d'invitation rattachee a un audit solo.
//!
//! Ce fichier porte les structs de domaine et les acces base purs (insert,
//! lecture par id). La creation orchestree (`create_from_assessment`, anti-abus
//! et lot d'invitations) est ajoutee par la tache T-02-08.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::i18n::Locale;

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
            other => Err(AppError::BadRequest(format!("etat de campagne inconnu : {other}"))),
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

    match row {
        Some((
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
        )) => Ok(Some(Campaign {
            id,
            assessment_id,
            siren,
            commissioner_email,
            locale: locale.parse().unwrap_or_else(|_| Locale::default()),
            state: CampaignState::from_str(&state)?,
            opened_at: parse_dt(Some(&opened_at)).ok_or_else(|| {
                AppError::BadRequest("opened_at illisible en base".to_string())
            })?,
            closed_at: parse_dt(closed_at.as_deref()),
            report_sent_at: parse_dt(report_sent_at.as_deref()),
            purged_at: parse_dt(purged_at.as_deref()),
        })),
        None => Ok(None),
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
