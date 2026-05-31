//! Chargement de la config depuis l'environnement (.env).

use std::net::SocketAddr;

use anyhow::{Context, Result};

#[derive(Clone, Debug)]
pub struct AppConfig {
    /// Adresse d'ecoute du serveur (hote et port), ex 0.0.0.0:3000.
    pub binding_address: SocketAddr,
    pub database_url: String,

    // APIs publiques
    pub insee_api_base: String,
    pub insee_api_key: Option<String>,

    pub recherche_entreprises_base: String,
    pub annuaire_entreprises_base: String,

    pub france_travail_base: String,
    /// Host d'authentification OAuth de France Travail, distinct du host DATA
    /// `france_travail_base`. Defaut : `https://entreprise.francetravail.fr`.
    pub france_travail_auth_base: String,
    pub france_travail_client_id: Option<String>,
    pub france_travail_client_secret: Option<String>,

    pub bodacc_base: String,
    pub github_api_base: String,
    pub github_token: Option<String>,

    // Branding
    pub company_name: String,
    pub company_primary_color: String,
    pub company_secondary_color: String,
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            binding_address: env_or("APP_BINDING_ADDRESS", "0.0.0.0:3000")
                .parse()
                .context(
                "APP_BINDING_ADDRESS invalide, format attendu hote:port, par exemple 0.0.0.0:3000",
            )?,
            database_url: env_or("DATABASE_URL", "sqlite://data/local/audit.db"),

            insee_api_base: env_or("INSEE_API_BASE", "https://api.insee.fr/api-sirene/3.11"),
            insee_api_key: std::env::var("INSEE_API_KEY")
                .ok()
                .filter(|s| !s.is_empty()),

            recherche_entreprises_base: env_or(
                "RECHERCHE_ENTREPRISES_BASE",
                "https://recherche-entreprises.api.gouv.fr",
            ),
            annuaire_entreprises_base: env_or(
                "ANNUAIRE_ENTREPRISES_BASE",
                "https://annuaire-entreprises.data.gouv.fr/api",
            ),

            france_travail_base: env_or(
                "FRANCE_TRAVAIL_BASE",
                "https://api.francetravail.io/partenaire/offresdemploi/v2",
            ),
            france_travail_auth_base: env_or(
                "FRANCE_TRAVAIL_AUTH_BASE",
                "https://entreprise.francetravail.fr",
            ),
            france_travail_client_id: std::env::var("FRANCE_TRAVAIL_CLIENT_ID")
                .ok()
                .filter(|s| !s.is_empty()),
            france_travail_client_secret: std::env::var("FRANCE_TRAVAIL_CLIENT_SECRET")
                .ok()
                .filter(|s| !s.is_empty()),

            bodacc_base: env_or(
                "BODACC_BASE",
                "https://bodacc-datadila.opendatasoft.com/api/records/1.0",
            ),

            github_api_base: env_or("GITHUB_API_BASE", "https://api.github.com"),
            github_token: std::env::var("GITHUB_TOKEN").ok().filter(|s| !s.is_empty()),

            company_name: env_or("COMPANY_NAME", "Lunatech"),
            // Defauts alignes sur l'identite ivoire et bordeaux (design system) :
            // bordeaux comme couleur de marque principale, bordeaux clair en
            // secondaire. Restent pilotables par variables d'environnement.
            company_primary_color: env_or("COMPANY_PRIMARY_COLOR", "#7A2436"),
            company_secondary_color: env_or("COMPANY_SECONDARY_COLOR", "#D89AA6"),
        })
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}
