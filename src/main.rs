//! Lunatech AI Audit - entrypoint.
//!
//! Web app Axum qui évalue la maturité AI d'une entreprise via :
//! 1. Enrichissement automatique depuis APIs publiques (INSEE, France Travail, GitHub, BODACC)
//! 2. Questionnaire court de 10 à 12 questions
//! 3. Évaluation de la faisabilité du cas d'usage prioritaire
//! 4. Génération d'un PDF avec plan d'action 30-60-90 jours
//!
//! Méthodologie : Cisco AI Readiness Index + NIST AI RMF + AI-CAM (Bruton 2023).
//! Voir docs/SCORING.md pour le détail.

use anyhow::Result;
use axum::Router;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod config;
mod email;
mod enrichment;
mod error;
// Audit etendu multi-repondants (spec 02). Le domaine et les acces base sont
// poses par le Lot C ; les consommateurs (scheduler, routes) viennent ensuite,
// d'ou des avertissements de code mort temporaires.
#[allow(dead_code)]
mod extended;
// API i18n introduite par la spec 03, consommee par les taches suivantes
// (rendu Typst, charts, emails, routes). Les avertissements de code mort
// disparaitront a mesure que ces consommateurs sont branches.
#[allow(dead_code)]
mod i18n;
mod models;
mod report;
mod routes;
// Tache periodique de l'audit etendu (spec 02). Cablee dans main, sa logique de
// tick est extraite dans `scheduler::run_tick` pour rester testable sans boucle.
mod scheduler;
mod scoring;

use config::AppConfig;
use enrichment::france_travail::SharedTokenCache;

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: sqlx::SqlitePool,
    pub http: reqwest::Client,
    /// Cache partage du jeton OAuth France Travail, mutualise entre requetes.
    pub token_cache: SharedTokenCache,
    /// Provider d'envoi email, selectionne selon `config.email_provider`.
    pub email: std::sync::Arc<dyn email::EmailProvider>,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    init_tracing();

    let config = AppConfig::from_env()?;
    let db = init_db(&config.database_url).await?;
    let http = reqwest::Client::builder()
        .user_agent("lunatech-ai-audit/0.1")
        .timeout(std::time::Duration::from_secs(5))
        .build()?;

    let email = email::from_config(&config);

    let state = AppState {
        config: config.clone(),
        db,
        http,
        token_cache: std::sync::Arc::new(tokio::sync::RwLock::new(None)),
        email,
    };

    // Tache de fond de l'audit etendu : cloture, rapports, purge RGPD. Detachee,
    // elle ne bloque pas l'amorcage du serveur (spec 02, T-02-13).
    scheduler::spawn_scheduler(state.clone());

    let app = Router::new()
        .merge(routes::router(state.clone()))
        .nest_service("/static", ServeDir::new("static"))
        .layer(TraceLayer::new_for_http());

    let addr = config.binding_address;
    tracing::info!("Lunatech AI Audit en écoute sur http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

fn init_tracing() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "lunatech_ai_audit=debug,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
}

async fn init_db(url: &str) -> Result<sqlx::SqlitePool> {
    // Crée le fichier s'il n'existe pas (mode SQLite local).
    if let Some(path) = url.strip_prefix("sqlite://") {
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent).ok();
        }
        // Touch.
        std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .open(path)
            .ok();
    }

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(5)
        .connect(url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}
