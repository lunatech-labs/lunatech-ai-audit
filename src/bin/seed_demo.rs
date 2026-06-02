//! Seed de demonstration, DEV-ONLY. A ne pas lancer en production.
//!
//! Ce binaire insere (ou met a jour) la ligne d'audit `demo` dans PostgreSQL.
//! Il remplace les anciens seeds SQLite (ex-migrations 0002 et 0004), retires au
//! profit d'un schema seul (spec 13, T-13-02), et reste volontairement hors du
//! chemin de demarrage du serveur : on le lance a la main avec
//! `cargo run --bin seed_demo` sur la base de developpement.
//!
//! Les valeurs ci-dessous sont la fusion des deux ex-seeds : la ligne de base
//! venait de l'ex-0002 (siren, raison sociale, enrichment) et les reponses du
//! questionnaire ainsi que `completed_at` de l'ex-0004.
//!
//! L'operation est idempotente : `INSERT ... ON CONFLICT (id) DO UPDATE`
//! rejoue les memes valeurs et rafraichit `answers`, `completed_at` et
//! `enrichment` si la ligne existe deja.

use anyhow::{Context, Result};
use sqlx::postgres::PgPoolOptions;

/// Identifiant de l'audit de demonstration, partage avec la route
/// `GET /audit/demo/result`.
const DEMO_ID: &str = "demo";

/// Reponses du questionnaire (JSON TEXT), version rafraichie de l'ex-migration
/// 0004.
const DEMO_ANSWERS: &str = r#"{"q3_stage":4,"q4_roadmap":4,"q5_data":2,"q5b_data_gov":2,"q6_stack":["python","cloud","api","data"],"q7_talents":3,"q7b_talent_training":3,"q8_governance":["charte","dpo","comite","registre"],"q9_culture":4,"q9b_culture_exec":4,"q10_budget":3,"q12_usecase":"Automatiser le traitement des demandes clients par un assistant IA interne.","q13_data":"a_nettoyer","q14_sponsor":"comex","q15_horizon":"3_6"}"#;

/// Signaux d'enrichissement (JSON TEXT), repris de l'ex-migration 0002.
const DEMO_ENRICHMENT: &str = r#"{"github":{"repos_count":12,"recent_commits":true,"ai_related_repos":2},"france_travail":{"ai_offers_count":3},"website":{"mentions_ai":true,"has_tech_blog":true},"inpi_ai_patents":1}"#;

#[tokio::main]
async fn main() -> Result<()> {
    // Pratique en local : charge .env si present, ignore son absence.
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL")
        .context("DATABASE_URL est requise pour seeder la demo, par exemple postgres://audit:audit@localhost:5432/audit")?;

    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .context("connexion a PostgreSQL impossible, verifier que la base est demarree et que DATABASE_URL est correcte")?;

    // Dates figees, identiques aux ex-seeds (created_at de 0002, completed_at de
    // 0004), pour que le score de reference de la demo reste stable.
    let created_at = "2026-05-30T10:00:00Z"
        .parse::<chrono::DateTime<chrono::Utc>>()
        .context("created_at de demo invalide")?;
    let completed_at = created_at;

    // ON CONFLICT : rejouer repose les memes valeurs ; si la ligne existe deja,
    // on rafraichit answers, completed_at et enrichment (la partie "refresh").
    sqlx::query(
        "INSERT INTO assessment \
         (id, siren, company_name, naf_code, size_bucket, created_at, answers, \
          enrichment, email, consent_recontact, completed_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) \
         ON CONFLICT (id) DO UPDATE SET \
            siren = EXCLUDED.siren, \
            company_name = EXCLUDED.company_name, \
            naf_code = EXCLUDED.naf_code, \
            size_bucket = EXCLUDED.size_bucket, \
            created_at = EXCLUDED.created_at, \
            answers = EXCLUDED.answers, \
            enrichment = EXCLUDED.enrichment, \
            email = EXCLUDED.email, \
            consent_recontact = EXCLUDED.consent_recontact, \
            completed_at = EXCLUDED.completed_at",
    )
    .bind(DEMO_ID)
    .bind("552081317")
    .bind("Demonstration SAS")
    .bind("62.01Z")
    .bind("ME")
    .bind(created_at)
    .bind(DEMO_ANSWERS)
    .bind(DEMO_ENRICHMENT)
    .bind(Option::<String>::None)
    .bind(false)
    .bind(completed_at)
    .execute(&pool)
    .await
    .context("echec de l'insertion ou de la mise a jour de la ligne de demo")?;

    println!("Ligne de demo '{DEMO_ID}' seedee ou mise a jour.");

    Ok(())
}
