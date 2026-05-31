//! Invitation nominative et profil de repondant.
//!
//! L'invitation porte le token non devinable et l'email de l'invite, donnees
//! nominatives effacees a J+30 par la purge RGPD. Le `Role` est la seule
//! donnee de profil conservee apres agregation.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

/// Profil d'un repondant. Seule donnee conservee apres agregation.
///
/// Les variantes serialisent en minuscules pour coller aux valeurs CHECK de
/// la migration 0005 (`decideur`, `manager`, `technique`, `operationnel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// COMEX, dirigeant.
    Decideur,
    /// Management intermediaire.
    Manager,
    /// DSI, data, ingenierie.
    Technique,
    /// Metier terrain.
    Operationnel,
}

impl Role {
    /// Libelle SQL du role, tel que stocke en base (contrainte CHECK).
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Decideur => "decideur",
            Role::Manager => "manager",
            Role::Technique => "technique",
            Role::Operationnel => "operationnel",
        }
    }

    /// Parse un libelle SQL en `Role`. Toute autre valeur est rejetee en
    /// `AppError::BadRequest` (le CHECK base garantit normalement la coherence,
    /// ceci est un filet defensif a la relecture).
    pub fn from_str(s: &str) -> AppResult<Self> {
        match s {
            "decideur" => Ok(Role::Decideur),
            "manager" => Ok(Role::Manager),
            "technique" => Ok(Role::Technique),
            "operationnel" => Ok(Role::Operationnel),
            other => Err(AppError::BadRequest(format!("role inconnu : {other}"))),
        }
    }
}

/// Invitation nominative. Donnees effacees a J+30.
#[derive(Debug, Clone)]
pub struct Invitation {
    pub id: String,
    pub campaign_id: String,
    /// UUID v4 non devinable. `None` apres purge RGPD.
    pub token: Option<String>,
    pub expected_role: Role,
    /// `None` apres purge RGPD.
    pub invitee_email: Option<String>,
    /// Pose lors de la soumission, anti double-soumission.
    pub responded_at: Option<DateTime<Utc>>,
}

/// Insere une invitation pour une campagne et renvoie l'objet cree.
///
/// Le token est un UUID v4, non devinable (conforme AC #3). L'identifiant de
/// l'invitation est lui aussi un UUID v4 distinct.
pub async fn insert(
    db: &SqlitePool,
    campaign_id: &str,
    expected_role: Role,
    invitee_email: Option<&str>,
) -> AppResult<Invitation> {
    let token = Uuid::new_v4().to_string();
    insert_with_token(db, campaign_id, &token, expected_role, invitee_email).await
}

/// Insere une invitation en imposant le token a stocker.
///
/// Variante utilisee par la creation orchestree (`campaign::create_from_assessment`,
/// T-02-08) qui prefere un token issu du CSPRNG de `report::token::generate`
/// (43 caracteres base64url, plus fort que l'UUID v4 minimal du plan) afin de
/// composer le lien d'invitation avant insertion. L'identifiant de l'invitation
/// reste un UUID v4 distinct.
pub async fn insert_with_token(
    db: &SqlitePool,
    campaign_id: &str,
    token: &str,
    expected_role: Role,
    invitee_email: Option<&str>,
) -> AppResult<Invitation> {
    let id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO invitation (id, campaign_id, token, expected_role, invitee_email) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(token)
    .bind(expected_role.as_str())
    .bind(invitee_email)
    .execute(db)
    .await?;

    Ok(Invitation {
        id,
        campaign_id: campaign_id.to_string(),
        token: Some(token.to_string()),
        expected_role,
        invitee_email: invitee_email.map(str::to_string),
        responded_at: None,
    })
}

/// Lit une invitation par son token. `Ok(None)` si le token est inconnu.
pub async fn find_by_token(db: &SqlitePool, token: &str) -> AppResult<Option<Invitation>> {
    let row: Option<(
        String,
        String,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT id, campaign_id, token, expected_role, invitee_email, responded_at \
             FROM invitation WHERE token = ?",
    )
    .bind(token)
    .fetch_optional(db)
    .await?;

    match row {
        Some((id, campaign_id, token, role, email, responded_at)) => Ok(Some(Invitation {
            id,
            campaign_id,
            token,
            expected_role: Role::from_str(&role)?,
            invitee_email: email,
            responded_at: parse_dt(responded_at.as_deref()),
        })),
        None => Ok(None),
    }
}

/// Liste les invitations d'une campagne, dans l'ordre d'insertion (rowid).
///
/// Sert a reafficher au commanditaire les liens d'invitation a partager (page de
/// suivi). Les invitations purgees (token a `None` apres J+30) sont incluses
/// telles quelles : c'est a l'appelant de filtrer celles qui n'ont plus de lien
/// vivant.
pub async fn list_by_campaign(db: &SqlitePool, campaign_id: &str) -> AppResult<Vec<Invitation>> {
    let rows: Vec<(
        String,
        String,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT id, campaign_id, token, expected_role, invitee_email, responded_at \
             FROM invitation WHERE campaign_id = ? ORDER BY rowid",
    )
    .bind(campaign_id)
    .fetch_all(db)
    .await?;

    rows.into_iter()
        .map(|(id, campaign_id, token, role, email, responded_at)| {
            Ok(Invitation {
                id,
                campaign_id,
                token,
                expected_role: Role::from_str(&role)?,
                invitee_email: email,
                responded_at: parse_dt(responded_at.as_deref()),
            })
        })
        .collect()
}

/// Marque une invitation comme ayant repondu (anti double-soumission).
///
/// Idempotent au sens ou un second appel reecrit simplement `responded_at`.
/// La verification du flag (deja repondu) reste a l'appelant.
pub async fn mark_responded(db: &SqlitePool, id: &str, now: DateTime<Utc>) -> AppResult<()> {
    sqlx::query("UPDATE invitation SET responded_at = ? WHERE id = ?")
        .bind(now.to_rfc3339())
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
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
    fn role_aller_retour_str() {
        for role in [
            Role::Decideur,
            Role::Manager,
            Role::Technique,
            Role::Operationnel,
        ] {
            assert_eq!(Role::from_str(role.as_str()).unwrap(), role);
        }
    }

    #[test]
    fn role_inconnu_rejete() {
        assert!(Role::from_str("inconnu").is_err());
    }

    #[test]
    fn role_serialise_en_minuscules() {
        let json = serde_json::to_string(&Role::Decideur).unwrap();
        assert_eq!(json, "\"decideur\"");
    }
}
