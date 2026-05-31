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

    // Rapport et email
    /// URL publique de base, sert a construire BASE_URL/rapport/<token>.
    pub base_url: String,
    /// Provider d'envoi email, "stub" par defaut (aucun envoi reel).
    pub email_provider: String,
    /// Cle API du provider email, requise uniquement si email_provider == "resend".
    pub email_provider_api_key: Option<String>,
    /// Adresse expediteur des emails, ex "Lunatech AI Audit <audit@lunatech.com>".
    pub email_from: String,
    /// Adresse de reponse, fallback sur email_from si absente.
    pub email_reply_to: String,
    /// Email de contact Lunatech imprime dans le rapport et les emails.
    pub lunatech_contact_email: String,
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        let config = Self {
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

            // BASE_URL et EMAIL_FROM sont conceptuellement requis en production. Pour ne
            // pas casser le dev/test/CI (qui ne garantissent pas ces variables, le
            // .env.example n'etant qu'un modele), on retient des defauts de dev explicites
            // documentes dans .env.example. En production, surcharger via l'environnement.
            base_url: env_or("BASE_URL", "http://localhost:3000"),
            email_provider: env_or("EMAIL_PROVIDER", "stub"),
            email_provider_api_key: std::env::var("EMAIL_PROVIDER_API_KEY")
                .ok()
                .filter(|s| !s.is_empty()),
            email_from: env_or("EMAIL_FROM", "Lunatech AI Audit <audit@lunatech.com>"),
            email_reply_to: std::env::var("EMAIL_REPLY_TO")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| env_or("EMAIL_FROM", "Lunatech AI Audit <audit@lunatech.com>")),
            lunatech_contact_email: resolve_contact_email(),
        };

        // EMAIL_PROVIDER_API_KEY devient requis des que le provider Resend est selectionne.
        if config.email_provider == "resend" && config.email_provider_api_key.is_none() {
            anyhow::bail!("EMAIL_PROVIDER_API_KEY est requis lorsque EMAIL_PROVIDER vaut resend");
        }

        Ok(config)
    }
}

#[cfg(test)]
impl AppConfig {
    /// Construit une configuration valide pour les tests, avec des valeurs de
    /// developpement. Les tests qui ont besoin de personnaliser un champ
    /// utilisent la syntaxe de mise a jour de struct :
    /// `AppConfig { company_primary_color: "...".into(), ..AppConfig::for_tests() }`.
    pub fn for_tests() -> AppConfig {
        AppConfig {
            binding_address: "0.0.0.0:3000".parse().expect("adresse de test valide"),
            database_url: "sqlite::memory:".into(),
            insee_api_base: String::new(),
            insee_api_key: None,
            recherche_entreprises_base: String::new(),
            annuaire_entreprises_base: String::new(),
            france_travail_base: String::new(),
            france_travail_auth_base: String::new(),
            france_travail_client_id: None,
            france_travail_client_secret: None,
            bodacc_base: String::new(),
            github_api_base: String::new(),
            github_token: None,
            company_name: "Lunatech".into(),
            company_primary_color: "#0B5FFF".into(),
            company_secondary_color: "#FFD43B".into(),
            base_url: "http://localhost:3000".into(),
            email_provider: "stub".into(),
            email_provider_api_key: None,
            email_from: "Lunatech AI Audit <audit@lunatech.com>".into(),
            email_reply_to: "Lunatech AI Audit <audit@lunatech.com>".into(),
            lunatech_contact_email: "ai-audit@lunatech.com".into(),
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

/// Email de contact Lunatech par defaut, utilise si la variable est absente ou invalide.
const DEFAULT_CONTACT_EMAIL: &str = "ai-audit@lunatech.com";

/// Lit LUNATECH_CONTACT_EMAIL, valide son format et retombe sur le defaut si invalide.
/// La validation est volontairement simple (pas de crate regex) : un seul `@`, un `.`
/// apres le `@`, pas d'espace, parties locales et domaine non vides.
fn resolve_contact_email() -> String {
    match std::env::var("LUNATECH_CONTACT_EMAIL")
        .ok()
        .filter(|s| !s.is_empty())
    {
        Some(value) if is_plausible_email(&value) => value,
        Some(value) => {
            tracing::warn!(
                "LUNATECH_CONTACT_EMAIL invalide ({value}), repli sur {DEFAULT_CONTACT_EMAIL}"
            );
            DEFAULT_CONTACT_EMAIL.to_string()
        }
        None => DEFAULT_CONTACT_EMAIL.to_string(),
    }
}

/// Validation minimale d'une adresse email, equivalente a `^[^@\s]+@[^@\s]+\.[^@\s]+$`
/// mais realisee par parsing manuel pour eviter d'ajouter la crate regex.
fn is_plausible_email(value: &str) -> bool {
    if value.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        // Zero ou plus d'un `@`.
        return false;
    };
    if local.is_empty() || domain.is_empty() {
        return false;
    }
    // Le domaine doit contenir un `.` avec du texte de part et d'autre.
    match domain.rsplit_once('.') {
        Some((host, tld)) => !host.is_empty() && !tld.is_empty(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_valide() {
        assert!(is_plausible_email("ai-audit@lunatech.com"));
        assert!(is_plausible_email("a@b.co"));
        assert!(is_plausible_email("first.last@sub.example.org"));
    }

    #[test]
    fn email_invalide() {
        assert!(!is_plausible_email(""));
        assert!(!is_plausible_email("sans-arobase.com"));
        assert!(!is_plausible_email("deux@@arobases.com"));
        assert!(!is_plausible_email("a@b@c.com"));
        assert!(!is_plausible_email("pas de@domaine.com"));
        assert!(!is_plausible_email("sans@point"));
        assert!(!is_plausible_email("@domaine.com"));
        assert!(!is_plausible_email("local@.com"));
        assert!(!is_plausible_email("local@domaine."));
    }
}
