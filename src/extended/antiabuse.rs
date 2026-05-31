//! Anti-abus : 1 audit etendu gratuit par SIREN tous les 6 mois.
//!
//! Avant de creer une campagne pour un `assessment` (donc un SIREN), on refuse
//! si une campagne a deja ete ouverte pour ce SIREN dans les 6 derniers mois.
//! Le SIREN est denormalise sur `campaign` (migration 0005) afin que cette
//! verification survive a la purge RGPD des emails : le SIREN identifie
//! l'entreprise, ce n'est pas une donnee nominative de personne physique.
//!
//! Le `now` est injecte pour la testabilite. Voir
//! `specs/02-multi-respondent/plan.md`, section "Anti-abus".

use chrono::{DateTime, Duration, Utc};
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};

/// Fenetre d'anti-abus : 6 mois (approximes a 182 jours).
const QUOTA_WINDOW_DAYS: i64 = 182;

/// Vrai si une nouvelle campagne peut etre creee pour ce SIREN.
///
/// Renvoie `false` s'il existe deja une campagne dont `opened_at` est dans les
/// 6 derniers mois. La requete joint `campaign` a `assessment` sur le SIREN
/// pour ne compter que les campagnes effectivement rattachees a un audit
/// existant de cette entreprise.
pub async fn can_create_extended(
    db: &SqlitePool,
    siren: &str,
    now: DateTime<Utc>,
) -> AppResult<bool> {
    let cutoff = (now - Duration::days(QUOTA_WINDOW_DAYS)).to_rfc3339();

    let (count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM campaign c \
         JOIN assessment a ON a.id = c.assessment_id \
         WHERE c.siren = ? AND c.opened_at >= ?",
    )
    .bind(siren)
    .bind(&cutoff)
    .fetch_one(db)
    .await?;

    Ok(count == 0)
}

/// Verifie le quota et echoue en `ExtendedAuditQuotaReached` si depasse.
///
/// Helper d'orchestration : `create_from_assessment` (T-02-08) l'appelle avant
/// toute insertion.
pub async fn check_quota(db: &SqlitePool, siren: &str, now: DateTime<Utc>) -> AppResult<()> {
    if can_create_extended(db, siren, now).await? {
        Ok(())
    } else {
        Err(AppError::ExtendedAuditQuotaReached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extended::campaign;
    use crate::i18n::Locale;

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

    #[tokio::test]
    async fn premiere_campagne_autorisee() {
        let db = db_de_test().await;
        assert!(can_create_extended(&db, "123456789", Utc::now())
            .await
            .unwrap());
        check_quota(&db, "123456789", Utc::now()).await.unwrap();
    }

    #[tokio::test]
    async fn deuxieme_dans_les_six_mois_refusee() {
        let db = db_de_test().await;
        let now = Utc::now();
        // Campagne ouverte il y a 5 mois (dans la fenetre).
        campaign::insert(
            &db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            now - Duration::days(150),
        )
        .await
        .unwrap();

        assert!(!can_create_extended(&db, "123456789", now).await.unwrap());
        assert!(matches!(
            check_quota(&db, "123456789", now).await,
            Err(AppError::ExtendedAuditQuotaReached)
        ));
    }

    #[tokio::test]
    async fn deuxieme_apres_six_mois_autorisee() {
        let db = db_de_test().await;
        let now = Utc::now();
        // Campagne ouverte il y a 7 mois (hors fenetre).
        campaign::insert(
            &db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            now - Duration::days(210),
        )
        .await
        .unwrap();

        assert!(can_create_extended(&db, "123456789", now).await.unwrap());
        check_quota(&db, "123456789", now).await.unwrap();
    }

    #[tokio::test]
    async fn autre_siren_non_bloque() {
        let db = db_de_test().await;
        let now = Utc::now();
        campaign::insert(
            &db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            now - Duration::days(10),
        )
        .await
        .unwrap();

        // Un SIREN different n'est pas concerne par le quota.
        assert!(can_create_extended(&db, "987654321", now).await.unwrap());
    }
}
