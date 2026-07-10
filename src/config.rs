//! Chargement de la config depuis l'environnement (.env).

use std::fmt;
use std::net::SocketAddr;
use std::time::Duration;

use anyhow::{Context, Result};

#[derive(Clone)]
pub struct AppConfig {
    /// Adresse d'ecoute du serveur (hote et port), ex 0.0.0.0:3000.
    pub binding_address: SocketAddr,
    pub database_url: String,
    /// Taille maximale du pool de connexions PostgreSQL (env
    /// `DATABASE_MAX_CONNECTIONS`, defaut 5).
    pub database_max_connections: u32,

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
    /// Provider d'envoi email : "stub" (defaut, aucun envoi reel), "resend" ou
    /// "smtp" (relais SMTP standard via lettre, provider-agnostic).
    pub email_provider: String,
    /// Cle API du provider email, requise uniquement si email_provider == "resend".
    pub email_provider_api_key: Option<String>,
    /// Adresse expediteur des emails, ex "Lunatech AI Audit <audit@lunatech.com>".
    pub email_from: String,
    /// Adresse de reponse, fallback sur email_from si absente.
    pub email_reply_to: String,
    /// Email de contact Lunatech imprime dans le rapport et les emails.
    pub lunatech_contact_email: String,

    // SMTP (audit etendu, spec 02). Requis uniquement si email_provider == "smtp".
    /// Hote du relais SMTP, ex "smtp.lunatech.com". Requis si provider smtp.
    pub smtp_host: Option<String>,
    /// Port SMTP. 587 (STARTTLS, defaut) ou 465 (TLS implicite).
    pub smtp_port: u16,
    /// Identifiant SMTP. Requis si provider smtp.
    pub smtp_login: Option<String>,
    /// Mot de passe SMTP. Requis si provider smtp. Exclu du `Debug`, jamais loggue.
    pub smtp_password: Option<String>,

    /// Intervalle de scan du scheduler en secondes (defaut 900 soit 15 min).
    pub scheduler_interval_secs: u64,

    /// Delai max de rendu d'un PDF Typst, en secondes (defaut 5 en prod, garde-fou
    /// au-dela duquel `render_pdf` renvoie `PdfTimeout`). Configurable surtout pour
    /// les tests : la suite complete compile plusieurs PDF en concurrence avec des
    /// centaines d'autres tests, et un compile peut depasser 5 s sous contention
    /// CPU sans que ce soit un probleme de prod. `AppConfig::for_tests` le releve.
    pub pdf_render_timeout_secs: u64,
}

/// `Debug` ecrit a la main pour MASQUER `smtp_password` (et exclure
/// `email_provider_api_key`, secret lui aussi). Un secret ne doit jamais
/// apparaitre dans un log, fut-il un dump de config au demarrage.
impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("binding_address", &self.binding_address)
            .field("database_url", &self.database_url)
            .field("database_max_connections", &self.database_max_connections)
            .field("insee_api_base", &self.insee_api_base)
            .field("insee_api_key", &mask(&self.insee_api_key))
            .field(
                "recherche_entreprises_base",
                &self.recherche_entreprises_base,
            )
            .field("annuaire_entreprises_base", &self.annuaire_entreprises_base)
            .field("france_travail_base", &self.france_travail_base)
            .field("france_travail_auth_base", &self.france_travail_auth_base)
            .field("france_travail_client_id", &self.france_travail_client_id)
            .field(
                "france_travail_client_secret",
                &mask(&self.france_travail_client_secret),
            )
            .field("bodacc_base", &self.bodacc_base)
            .field("github_api_base", &self.github_api_base)
            .field("github_token", &mask(&self.github_token))
            .field("company_name", &self.company_name)
            .field("company_primary_color", &self.company_primary_color)
            .field("company_secondary_color", &self.company_secondary_color)
            .field("base_url", &self.base_url)
            .field("email_provider", &self.email_provider)
            .field(
                "email_provider_api_key",
                &mask(&self.email_provider_api_key),
            )
            .field("email_from", &self.email_from)
            .field("email_reply_to", &self.email_reply_to)
            .field("lunatech_contact_email", &self.lunatech_contact_email)
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("smtp_login", &self.smtp_login)
            .field("smtp_password", &mask(&self.smtp_password))
            .field("scheduler_interval_secs", &self.scheduler_interval_secs)
            .field("pdf_render_timeout_secs", &self.pdf_render_timeout_secs)
            .finish()
    }
}

/// Rend un secret optionnel non imprimable : "***" s'il est present, "None"
/// sinon. Ne revele jamais la valeur, mais distingue present/absent pour le
/// diagnostic.
fn mask(secret: &Option<String>) -> &'static str {
    match secret {
        Some(_) => "***",
        None => "None",
    }
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        let config = Self {
            binding_address: resolve_binding_address()?,
            database_url: env_or("DATABASE_URL", "postgres://audit:audit@localhost:5432/audit"),
            database_max_connections: env_or("DATABASE_MAX_CONNECTIONS", "5").parse().context(
                "DATABASE_MAX_CONNECTIONS invalide, un entier positif est attendu, par exemple 5",
            )?,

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

            smtp_host: std::env::var("SMTP_HOST").ok().filter(|s| !s.is_empty()),
            smtp_port: env_or("SMTP_PORT", "587").parse().context(
                "SMTP_PORT invalide, un entier de port est attendu, par exemple 587 ou 465",
            )?,
            smtp_login: std::env::var("SMTP_LOGIN").ok().filter(|s| !s.is_empty()),
            smtp_password: std::env::var("SMTP_PASSWORD")
                .ok()
                .filter(|s| !s.is_empty()),
            scheduler_interval_secs: env_or("SCHEDULER_INTERVAL_SECS", "900").parse().context(
                "SCHEDULER_INTERVAL_SECS invalide, un nombre de secondes est attendu, par exemple 900",
            )?,
            pdf_render_timeout_secs: env_or("PDF_RENDER_TIMEOUT_SECS", "5").parse().context(
                "PDF_RENDER_TIMEOUT_SECS invalide, un nombre de secondes est attendu, par exemple 5",
            )?,
        };

        config.validate_email_provider()?;
        config.validate_branding_colors()?;

        Ok(config)
    }

    /// Valide le format des couleurs de marque (`COMPANY_PRIMARY_COLOR` et
    /// `COMPANY_SECONDARY_COLOR`) : 6 chiffres hexadecimaux, `#` optionnel,
    /// meme regle que `parse_hex_color` cote charts.
    ///
    /// Echec rapide au demarrage plutot qu'une erreur 500 a la generation du
    /// rapport : le template Typst fait `rgb(branding.primary_color)` et rejette
    /// toute chaine mal formee. Le cas typique est la valeur vide, produite par
    /// un `.env` ou la couleur n'est pas quotee (dotenvy traite alors le `#`
    /// comme un debut de commentaire).
    fn validate_branding_colors(&self) -> Result<()> {
        for (name, value) in [
            ("COMPANY_PRIMARY_COLOR", &self.company_primary_color),
            ("COMPANY_SECONDARY_COLOR", &self.company_secondary_color),
        ] {
            let cleaned = value.strip_prefix('#').unwrap_or(value);
            if cleaned.len() != 6 || !cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
                anyhow::bail!(
                    "{name} invalide ({value}), format attendu #RRGGBB, par exemple \"#7A2436\" \
                     (dans .env, quoter la valeur : sans guillemets le # demarre un commentaire \
                     et la variable devient vide)"
                );
            }
        }
        Ok(())
    }

    /// Valide la coherence du provider email choisi avec les cles fournies.
    ///
    /// - `resend` exige `EMAIL_PROVIDER_API_KEY`.
    /// - `smtp` exige `SMTP_HOST`, `SMTP_LOGIN`, `SMTP_PASSWORD` et `EMAIL_FROM`.
    /// - `stub` n'exige rien (defaut dev et CI).
    ///
    /// Echec rapide avec un message clair en francais : on prefere planter au
    /// demarrage plutot que de laisser un envoi echouer silencieusement plus tard.
    fn validate_email_provider(&self) -> Result<()> {
        match self.email_provider.as_str() {
            "resend" => {
                if self.email_provider_api_key.is_none() {
                    anyhow::bail!(
                        "EMAIL_PROVIDER_API_KEY est requis lorsque EMAIL_PROVIDER vaut resend"
                    );
                }
            }
            "smtp" => {
                let mut manquants = Vec::new();
                if self.smtp_host.is_none() {
                    manquants.push("SMTP_HOST");
                }
                if self.smtp_login.is_none() {
                    manquants.push("SMTP_LOGIN");
                }
                if self.smtp_password.is_none() {
                    manquants.push("SMTP_PASSWORD");
                }
                if self.email_from.trim().is_empty() {
                    manquants.push("EMAIL_FROM");
                }
                if !manquants.is_empty() {
                    anyhow::bail!(
                        "EMAIL_PROVIDER vaut smtp mais ces variables sont manquantes : {}",
                        manquants.join(", ")
                    );
                }
            }
            "stub" => {}
            autre => {
                anyhow::bail!(
                    "EMAIL_PROVIDER invalide ({autre}), valeurs acceptees : resend, smtp, stub"
                );
            }
        }
        Ok(())
    }

    /// Delai max de rendu d'un PDF, derive de `pdf_render_timeout_secs`.
    pub fn pdf_render_timeout(&self) -> Duration {
        Duration::from_secs(self.pdf_render_timeout_secs)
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
            database_url: "postgres://audit:audit@localhost:5432/audit".into(),
            database_max_connections: 5,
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
            smtp_host: None,
            smtp_port: 587,
            smtp_login: None,
            smtp_password: None,
            scheduler_interval_secs: 900,
            // Genereux en test : la suite compile plusieurs PDF Typst en
            // concurrence avec des centaines d'autres tests ; 5 s (defaut prod)
            // peut etre depasse sous contention CPU sans bug reel.
            pdf_render_timeout_secs: 30,
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

/// Resout l'adresse d'ecoute du serveur.
///
/// Les PaaS (Clever Cloud, Heroku, etc.) injectent la variable `PORT` et exigent
/// que l'application ecoute dessus sur toutes les interfaces. `PORT` prime donc :
/// s'il est present, on ecoute sur `0.0.0.0:$PORT`. Sinon on retombe sur
/// `APP_BINDING_ADDRESS` (defaut `0.0.0.0:3000`), pratique en local pour fixer
/// hote et port d'un coup.
fn resolve_binding_address() -> Result<SocketAddr> {
    let port = std::env::var("PORT").ok().filter(|s| !s.is_empty());
    let app_binding = env_or("APP_BINDING_ADDRESS", "0.0.0.0:3000");
    binding_address_from(port.as_deref(), &app_binding)
}

/// Coeur pur de `resolve_binding_address`, sans lecture d'environnement (donc
/// testable sans muter de variable globale). `port`, s'il est `Some`, prime et
/// force l'ecoute sur `0.0.0.0:<port>` ; sinon on parse `app_binding`.
fn binding_address_from(port: Option<&str>, app_binding: &str) -> Result<SocketAddr> {
    let raw = match port {
        Some(port) => format!("0.0.0.0:{port}"),
        None => app_binding.to_string(),
    };
    raw.parse().with_context(|| {
        format!(
            "adresse d'ecoute invalide ({raw}), format attendu hote:port, par exemple 0.0.0.0:3000"
        )
    })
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
    fn binding_port_prime_sur_app_binding() {
        // PORT (PaaS) prime et force l'ecoute sur toutes les interfaces.
        let addr = binding_address_from(Some("8080"), "127.0.0.1:3000").unwrap();
        assert_eq!(addr.to_string(), "0.0.0.0:8080");
    }

    #[test]
    fn binding_sans_port_utilise_app_binding() {
        // Absence de PORT : comportement historique, on parse APP_BINDING_ADDRESS.
        let addr = binding_address_from(None, "0.0.0.0:3000").unwrap();
        assert_eq!(addr.to_string(), "0.0.0.0:3000");
        let addr = binding_address_from(None, "127.0.0.1:9000").unwrap();
        assert_eq!(addr.to_string(), "127.0.0.1:9000");
    }

    #[test]
    fn binding_port_non_numerique_echoue() {
        let err = binding_address_from(Some("abc"), "0.0.0.0:3000")
            .expect_err("un port non numerique doit echouer");
        let msg = err.to_string();
        assert!(
            msg.contains("adresse d'ecoute invalide"),
            "message clair : {msg}"
        );
        assert!(!msg.contains('\u{2014}'), "pas d'em dash");
    }

    #[test]
    fn binding_app_binding_invalide_echoue() {
        assert!(binding_address_from(None, "pas une adresse").is_err());
    }

    #[test]
    fn email_valide() {
        assert!(is_plausible_email("ai-audit@lunatech.com"));
        assert!(is_plausible_email("a@b.co"));
        assert!(is_plausible_email("first.last@sub.example.org"));
    }

    #[test]
    fn smtp_sans_host_echoue_a_la_validation() {
        // EMAIL_PROVIDER=smtp sans SMTP_HOST : echec de demarrage avec message clair.
        let config = AppConfig {
            email_provider: "smtp".into(),
            smtp_host: None,
            smtp_login: Some("audit@lunatech.com".into()),
            smtp_password: Some("secret".into()),
            ..AppConfig::for_tests()
        };
        let err = config
            .validate_email_provider()
            .expect_err("smtp sans host doit echouer");
        let msg = err.to_string();
        assert!(
            msg.contains("SMTP_HOST"),
            "message doit citer SMTP_HOST : {msg}"
        );
        assert!(!msg.contains('\u{2014}'), "pas d'em dash");
    }

    #[test]
    fn smtp_complet_passe_la_validation() {
        let config = AppConfig {
            email_provider: "smtp".into(),
            smtp_host: Some("smtp.lunatech.com".into()),
            smtp_login: Some("audit@lunatech.com".into()),
            smtp_password: Some("secret".into()),
            ..AppConfig::for_tests()
        };
        assert!(config.validate_email_provider().is_ok());
    }

    #[test]
    fn stub_passe_sans_cle_smtp() {
        // Le defaut stub ne requiert aucune cle SMTP ni Resend.
        assert!(AppConfig::for_tests().validate_email_provider().is_ok());
    }

    #[test]
    fn resend_sans_cle_api_echoue() {
        let config = AppConfig {
            email_provider: "resend".into(),
            email_provider_api_key: None,
            ..AppConfig::for_tests()
        };
        assert!(config.validate_email_provider().is_err());
    }

    #[test]
    fn provider_inconnu_echoue() {
        let config = AppConfig {
            email_provider: "sendgrid".into(),
            ..AppConfig::for_tests()
        };
        assert!(config.validate_email_provider().is_err());
    }

    #[test]
    fn debug_masque_le_mot_de_passe_smtp() {
        let config = AppConfig {
            smtp_password: Some("super-secret-smtp".into()),
            email_provider_api_key: Some("super-secret-resend".into()),
            ..AppConfig::for_tests()
        };
        let dump = format!("{config:?}");
        assert!(
            !dump.contains("super-secret-smtp"),
            "le mot de passe SMTP ne doit jamais apparaitre dans le Debug"
        );
        assert!(
            !dump.contains("super-secret-resend"),
            "la cle API ne doit jamais apparaitre dans le Debug"
        );
        // Le champ reste present (distinction present/absent) mais masque.
        assert!(dump.contains("smtp_password"));
        assert!(dump.contains("***"));
    }

    #[test]
    fn valid_colors_with_or_without_hash() {
        let config = AppConfig {
            company_primary_color: "#7A2436".into(),
            company_secondary_color: "D89AA6".into(),
            ..AppConfig::for_tests()
        };
        assert!(config.validate_branding_colors().is_ok());
    }

    #[test]
    fn empty_color_fails_with_quoting_hint() {
        // Cas reel : COMPANY_PRIMARY_COLOR=#... non quote dans .env, dotenvy
        // traite le # comme commentaire et la valeur chargee est vide.
        let config = AppConfig {
            company_primary_color: String::new(),
            ..AppConfig::for_tests()
        };
        let err = config
            .validate_branding_colors()
            .expect_err("une couleur vide doit echouer");
        let msg = err.to_string();
        assert!(
            msg.contains("COMPANY_PRIMARY_COLOR"),
            "message doit citer la variable : {msg}"
        );
        assert!(
            msg.contains("guillemets"),
            "message doit orienter vers le quoting du .env : {msg}"
        );
        assert!(!msg.contains('\u{2014}'), "pas d'em dash");
    }

    #[test]
    fn malformed_color_fails() {
        for invalid in ["#FFF", "#0B5FF", "#0B5FFF0", "0B5FGZ", "bordeaux"] {
            let config = AppConfig {
                company_secondary_color: invalid.into(),
                ..AppConfig::for_tests()
            };
            assert!(
                config.validate_branding_colors().is_err(),
                "{invalid} devrait etre rejete"
            );
        }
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
