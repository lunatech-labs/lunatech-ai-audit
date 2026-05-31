//! Reponse d'un invite, anonyme par construction.
//!
//! `extended_response` ne reference NI invitation NI token : une reponse n'est
//! liee qu'a `campaign_id` et `role` (dissociation RGPD, voir la migration
//! 0005). Le token de l'invitation sert seulement a empecher la double
//! soumission via `invitation.responded_at`, pas a tracer la personne.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::extended::invitation::Role;

/// Reponse d'un invite, rattachee au role uniquement.
#[derive(Debug, Clone)]
pub struct ExtendedResponse {
    pub id: String,
    pub campaign_id: String,
    pub role: Role,
    /// JSON des 6 reponses du questionnaire invite raccourci.
    pub answers: serde_json::Value,
    /// Champ libre court, source des verbatims. Peut etre absent.
    pub free_text: Option<String>,
    pub submitted_at: DateTime<Utc>,
}

/// Insere une reponse d'invite et renvoie l'objet cree.
///
/// L'identifiant est un UUID v4. `submitted_at` est injecte pour rester
/// testable. Les `answers` sont serialisees en TEXT JSON.
pub async fn insert(
    db: &SqlitePool,
    campaign_id: &str,
    role: Role,
    answers: &serde_json::Value,
    free_text: Option<&str>,
    submitted_at: DateTime<Utc>,
) -> AppResult<ExtendedResponse> {
    let id = Uuid::new_v4().to_string();
    let answers_json = serde_json::to_string(answers)
        .map_err(|e| AppError::BadRequest(format!("reponses non serialisables : {e}")))?;

    sqlx::query(
        "INSERT INTO extended_response \
             (id, campaign_id, role, answers, free_text, submitted_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(role.as_str())
    .bind(&answers_json)
    .bind(free_text)
    .bind(submitted_at.to_rfc3339())
    .execute(db)
    .await?;

    Ok(ExtendedResponse {
        id,
        campaign_id: campaign_id.to_string(),
        role,
        answers: answers.clone(),
        free_text: free_text.map(str::to_string),
        submitted_at,
    })
}

/// Lit toutes les reponses d'une campagne.
pub async fn list_by_campaign(
    db: &SqlitePool,
    campaign_id: &str,
) -> AppResult<Vec<ExtendedResponse>> {
    let rows: Vec<(String, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, campaign_id, role, answers, free_text, submitted_at \
         FROM extended_response WHERE campaign_id = ? ORDER BY submitted_at",
    )
    .bind(campaign_id)
    .fetch_all(db)
    .await?;

    rows.into_iter()
        .map(
            |(id, campaign_id, role, answers, free_text, submitted_at)| {
                Ok(ExtendedResponse {
                    id,
                    campaign_id,
                    role: Role::from_str(&role)?,
                    answers: serde_json::from_str(&answers).unwrap_or(serde_json::Value::Null),
                    free_text,
                    submitted_at: DateTime::parse_from_rfc3339(&submitted_at)
                        .map(|dt| dt.with_timezone(&Utc))
                        .map_err(|_| AppError::BadRequest("submitted_at illisible".to_string()))?,
                })
            },
        )
        .collect()
}

/// Compte les reponses d'une campagne par role.
///
/// Renvoie une entree par role present (un role sans reponse est absent de la
/// map). Sert au compteur de suivi et au critere de cloture.
pub async fn count_by_role(db: &SqlitePool, campaign_id: &str) -> AppResult<HashMap<Role, u32>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT role, COUNT(*) FROM extended_response \
         WHERE campaign_id = ? GROUP BY role",
    )
    .bind(campaign_id)
    .fetch_all(db)
    .await?;

    let mut counts = HashMap::new();
    for (role, n) in rows {
        counts.insert(Role::from_str(&role)?, n.max(0) as u32);
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Monte une SQLite en memoire avec les migrations appliquees et un audit
    /// solo de reference (FK de la campagne). Une seule connexion pour partager
    /// l'etat entre insert et lecture (meme pattern que `email::mod::tests`).
    async fn db_de_test() -> SqlitePool {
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
            "INSERT INTO assessment (id, siren, company_name, answers, enrichment, created_at) \
             VALUES ('a1', '123456789', 'Acme', '{}', '{}', datetime('now'))",
        )
        .execute(&db)
        .await
        .expect("seed assessment");
        db
    }

    async fn campagne_de_test(db: &SqlitePool) -> String {
        let c = crate::extended::campaign::insert(
            db,
            "a1",
            "123456789",
            "boss@example.test",
            crate::i18n::Locale::Fr,
            Utc::now(),
        )
        .await
        .expect("insert campagne");
        c.id
    }

    #[tokio::test]
    async fn insert_relit_et_compte_par_role() {
        let db = db_de_test().await;
        let cid = campagne_de_test(&db).await;
        let now = Utc::now();

        insert(
            &db,
            &cid,
            Role::Decideur,
            &json!({"q3_stage": 4}),
            Some("trop lent"),
            now,
        )
        .await
        .unwrap();
        insert(&db, &cid, Role::Manager, &json!({"q3_stage": 2}), None, now)
            .await
            .unwrap();
        insert(&db, &cid, Role::Manager, &json!({"q3_stage": 3}), None, now)
            .await
            .unwrap();

        let all = list_by_campaign(&db, &cid).await.unwrap();
        assert_eq!(all.len(), 3);
        assert!(all
            .iter()
            .any(|r| r.free_text.as_deref() == Some("trop lent")));

        let counts = count_by_role(&db, &cid).await.unwrap();
        assert_eq!(counts.get(&Role::Decideur), Some(&1));
        assert_eq!(counts.get(&Role::Manager), Some(&2));
        assert_eq!(counts.get(&Role::Technique), None);
    }

    #[tokio::test]
    async fn relecture_preserve_les_answers_json() {
        let db = db_de_test().await;
        let cid = campagne_de_test(&db).await;
        insert(
            &db,
            &cid,
            Role::Technique,
            &json!({"q7_talents": 5, "q11_obstacle": "budget"}),
            None,
            Utc::now(),
        )
        .await
        .unwrap();

        let all = list_by_campaign(&db, &cid).await.unwrap();
        assert_eq!(all[0].answers["q7_talents"], json!(5));
        assert_eq!(all[0].answers["q11_obstacle"], json!("budget"));
    }
}
