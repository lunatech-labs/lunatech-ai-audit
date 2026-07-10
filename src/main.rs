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
// Helper de test partage (spec 13, T-13-04) : conteneur Postgres et pools isoles
// par test. Compile uniquement pour les tests, accessible via crate::test_support.
#[cfg(test)]
mod test_support;

use std::time::Duration;

use config::AppConfig;
use enrichment::france_travail::SharedTokenCache;

/// Alias du pool de base de donnees du projet. Le SGBD est PostgreSQL (spec 13) ;
/// passer par cet alias evite de propager `PgPool` dans toutes les signatures.
pub type Db = sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Db,
    pub http: reqwest::Client,
    /// Cache partage du jeton OAuth France Travail, mutualise entre requetes.
    pub token_cache: SharedTokenCache,
    /// Provider d'envoi email, selectionne selon `config.email_provider`.
    pub email: std::sync::Arc<dyn email::EmailProvider>,
}

#[tokio::main]
async fn main() -> Result<()> {
    // L'absence de .env est normale (prod : variables injectees par la
    // plateforme). En revanche une erreur de parse doit etre signalee : dotenvy
    // s'arrete a la premiere ligne invalide et les variables suivantes ne sont
    // JAMAIS chargees (valeurs avec espaces ou # a quoter, voir .env.example).
    let dotenv_result = dotenvy::dotenv();
    init_tracing();
    if let Err(err) = dotenv_result {
        if !err.not_found() {
            tracing::warn!(
                erreur = %err,
                "fichier .env invalide : le chargement s'est arrete a la premiere \
                 ligne fautive, les variables suivantes sont ignorees"
            );
        }
    }

    let config = AppConfig::from_env()?;
    let db = init_db(&config.database_url, config.database_max_connections).await?;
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

/// Ouvre le pool PostgreSQL puis applique les migrations.
///
/// La connexion est retentee (cold start d'un Postgres docker-compose ou d'un
/// addon qui n'est pas encore pret) : voir `connect_with_retries`. En cas d'echec
/// definitif on propage une erreur contextualisee, jamais de panic.
async fn init_db(url: &str, max_connections: u32) -> Result<Db> {
    let pool = connect_with_retries(url, max_connections).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// Nombre de tentatives de connexion avant abandon.
const DB_CONNECT_ATTEMPTS: u32 = 10;

/// Delai entre deux tentatives de connexion.
const DB_CONNECT_RETRY_DELAY: Duration = Duration::from_secs(1);

/// Etablit le pool PostgreSQL avec quelques tentatives espacees d'une seconde.
///
/// Au demarrage via docker-compose ou avec un addon managé, le serveur peut
/// n'etre pas encore pret a accepter des connexions. On retente donc plusieurs
/// fois en loggant chaque echec, puis on renvoie une erreur claire si toutes les
/// tentatives echouent.
async fn connect_with_retries(url: &str, max_connections: u32) -> Result<Db> {
    let options = sqlx::postgres::PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5));

    let mut derniere_erreur = None;
    for tentative in 1..=DB_CONNECT_ATTEMPTS {
        match options.clone().connect(url).await {
            Ok(pool) => return Ok(pool),
            Err(err) => {
                tracing::warn!(
                    "connexion a PostgreSQL impossible (tentative {tentative}/{DB_CONNECT_ATTEMPTS}) : {err}"
                );
                derniere_erreur = Some(err);
                if tentative < DB_CONNECT_ATTEMPTS {
                    tokio::time::sleep(DB_CONNECT_RETRY_DELAY).await;
                }
            }
        }
    }

    Err(anyhow::Error::from(derniere_erreur.expect("au moins une tentative a echoue")).context(
        format!(
            "connexion a PostgreSQL impossible apres {DB_CONNECT_ATTEMPTS} tentatives, verifier que la base est demarree et que DATABASE_URL est correcte"
        ),
    ))
}
