//! Trait `EmailProvider` et ses implementations (spec 03, T-03-21).
//!
//! L'envoi se fait via une API HTTP simple (Resend) ou via un stub en memoire
//! pour le dev et les tests. Aucun SDK email lourd n'est ajoute : `reqwest` (deja
//! present) suffit, le payload Resend tient en six champs.
//!
//! Voir `specs/03-rapport-pdf-client/plan.md`, section "Envoi email et lien tokenise".

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::async_trait;
use lettre::message::{header::ContentType, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde::Serialize;

use crate::config::AppConfig;
use crate::error::{AppError, AppResult};

/// Timeout fixe sur l'appel HTTP au provider email (regle d'or projet : 3 s).
const SEND_TIMEOUT: Duration = Duration::from_secs(3);

/// Message a emettre vers le provider email.
///
/// Les corps HTML et texte sont rendus en amont (voir `email::templates`). Aucun
/// em dash ni emoji n'est introduit par cette couche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingEmail {
    pub to: String,
    pub from: String,
    pub reply_to: String,
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
}

/// Abstraction d'envoi email. Une seule methode, asynchrone, avec timeout interne
/// pour les implementations reseau. Permet d'injecter un stub en test et de
/// changer de fournisseur sans toucher au site d'appel.
#[async_trait]
pub trait EmailProvider: Send + Sync {
    /// Emet le message. Renvoie `AppError::EmailSend` en cas d'echec reseau ou de
    /// reponse non 2xx du fournisseur. Cette erreur est tracee cote serveur et
    /// n'interrompt jamais le parcours utilisateur (envoi fire and forget).
    async fn send(&self, msg: &OutgoingEmail) -> AppResult<()>;
}

/// Corps JSON attendu par l'API Resend (`POST /emails`).
#[derive(Serialize)]
struct ResendPayload<'a> {
    from: &'a str,
    to: [&'a str; 1],
    reply_to: &'a str,
    subject: &'a str,
    html: &'a str,
    text: &'a str,
}

/// Provider Resend : appelle `POST https://api.resend.com/emails` avec un bearer.
pub struct ResendProvider {
    api_key: String,
    http: reqwest::Client,
}

impl ResendProvider {
    /// Construit le provider a partir de la cle API. Le client HTTP porte le
    /// timeout 3 s pour borner toute requete sortante.
    pub fn new(api_key: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(SEND_TIMEOUT)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { api_key, http }
    }
}

#[async_trait]
impl EmailProvider for ResendProvider {
    async fn send(&self, msg: &OutgoingEmail) -> AppResult<()> {
        let payload = ResendPayload {
            from: &msg.from,
            to: [&msg.to],
            reply_to: &msg.reply_to,
            subject: &msg.subject,
            html: &msg.html_body,
            text: &msg.text_body,
        };

        let response = self
            .http
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::EmailSend(format!("appel Resend echoue : {e}")))?;

        let status = response.status();
        if !status.is_success() {
            // Le corps d'erreur Resend peut contenir l'adresse destinataire (PII)
            // ou des details d'API. Cette chaine finit en tracing::error! cote
            // serveur : on la borne a 200 octets pour ne pas deverser de PII ni
            // gonfler les logs. Le statut HTTP suffit au diagnostic.
            let body = response.text().await.unwrap_or_default();
            let apercu: String = body.chars().take(200).collect();
            return Err(AppError::EmailSend(format!(
                "Resend a repondu {status} (apercu : {apercu})"
            )));
        }

        Ok(())
    }
}

/// Provider de developpement et de test : enregistre les messages en memoire au
/// lieu de les emettre. Clonable (partage l'etat interne via `Arc`).
#[derive(Clone, Default)]
pub struct StubProvider {
    sent: Arc<Mutex<Vec<OutgoingEmail>>>,
}

impl StubProvider {
    /// Cree un stub vide.
    pub fn new() -> Self {
        Self::default()
    }

    /// Renvoie une copie des messages captures, dans l'ordre d'emission.
    pub fn sent(&self) -> Vec<OutgoingEmail> {
        match self.sent.lock() {
            Ok(guard) => guard.clone(),
            // Un mutex empoisonne ne doit pas faire paniquer le code appelant :
            // on recupere les donnees malgre l'empoisonnement.
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
}

#[async_trait]
impl EmailProvider for StubProvider {
    async fn send(&self, msg: &OutgoingEmail) -> AppResult<()> {
        // Le stub ne tourne qu'en dev et en test (jamais en prod : prod utilise
        // resend ou smtp). On logge donc le destinataire, l'objet et le corps
        // texte au niveau info pour recuperer les liens (invitation, rapport)
        // depuis la console sans serveur email reel. Aucune PII en prod ici.
        tracing::info!(
            to = %msg.to,
            subject = %msg.subject,
            "StubProvider : email capture (non envoye). Corps texte :\n{}",
            msg.text_body
        );

        let mut guard = self
            .sent
            .lock()
            .map_err(|_| AppError::EmailSend("mutex du StubProvider empoisonne".to_string()))?;
        guard.push(msg.clone());
        Ok(())
    }
}

/// Provider SMTP standard via `lettre`, provider-agnostic (spec 02, T-02-04).
///
/// Detient un `AsyncSmtpTransport<Tokio1Executor>` construit une fois et clone a
/// l'envoi : `lettre` concoit ce transport pour etre partage et pooler les
/// connexions. TLS toujours actif via `rustls` (jamais d'envoi en clair) :
/// STARTTLS sur le port 587 (defaut), TLS implicite sur le port 465.
pub struct SmtpProvider {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    reply_to: Mailbox,
}

impl SmtpProvider {
    /// Port standard du SMTP submissions en TLS implicite (TLS des la connexion).
    const IMPLICIT_TLS_PORT: u16 = 465;

    /// Construit le provider depuis la configuration SMTP de `AppConfig`.
    ///
    /// Le choix du mode TLS depend du port : 465 => TLS implicite (`relay`), tout
    /// autre port (587 par defaut) => STARTTLS (`starttls_relay`). Renvoie une
    /// `AppError::EmailSend` si une donnee de config est absente ou invalide
    /// (host manquant, expediteur non parsable, echec d'initialisation TLS).
    pub fn from_config(config: &AppConfig) -> AppResult<Self> {
        let host = config.smtp_host.as_deref().ok_or_else(|| {
            AppError::EmailSend("SMTP_HOST manquant pour le provider smtp".to_string())
        })?;

        let port = config.smtp_port;

        // 465 : TLS implicite des l'ouverture de connexion. Sinon (587 et autres) :
        // STARTTLS. Les deux builders activent rustls via la feature tokio1-rustls-tls.
        let builder = if port == Self::IMPLICIT_TLS_PORT {
            AsyncSmtpTransport::<Tokio1Executor>::relay(host)
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
        }
        .map_err(|e| {
            AppError::EmailSend(format!("initialisation du transport SMTP echouee : {e}"))
        })?;

        let login = config.smtp_login.clone().unwrap_or_default();
        let password = config.smtp_password.clone().unwrap_or_default();
        let credentials = Credentials::new(login, password);

        let transport = builder.port(port).credentials(credentials).build();

        let from = config.email_from.parse::<Mailbox>().map_err(|e| {
            AppError::EmailSend(format!("EMAIL_FROM invalide pour le provider smtp : {e}"))
        })?;

        // L'adresse de reponse retombe sur l'expediteur si elle n'est pas parsable,
        // pour ne pas bloquer l'envoi sur un detail d'en-tete.
        let reply_to = config
            .email_reply_to
            .parse::<Mailbox>()
            .unwrap_or_else(|_| from.clone());

        Ok(Self {
            transport,
            from,
            reply_to,
        })
    }

    /// Construit le `lettre::Message` multipart (texte + HTML) depuis le message
    /// sortant. Le corps alternatif laisse le client choisir le rendu disponible.
    fn build_message(&self, msg: &OutgoingEmail) -> AppResult<Message> {
        let to = msg.to.parse::<Mailbox>().map_err(|e| {
            // L'adresse destinataire est une PII : on ne la reinjecte pas dans
            // l'erreur, seul le motif de parsing est conserve.
            AppError::EmailSend(format!("adresse destinataire invalide : {e}"))
        })?;

        Message::builder()
            .from(self.from.clone())
            .reply_to(self.reply_to.clone())
            .to(to)
            .subject(&msg.subject)
            .multipart(
                MultiPart::alternative()
                    .singlepart(
                        SinglePart::builder()
                            .header(ContentType::TEXT_PLAIN)
                            .body(msg.text_body.clone()),
                    )
                    .singlepart(
                        SinglePart::builder()
                            .header(ContentType::TEXT_HTML)
                            .body(msg.html_body.clone()),
                    ),
            )
            .map_err(|e| AppError::EmailSend(format!("construction du message echouee : {e}")))
    }
}

#[async_trait]
impl EmailProvider for SmtpProvider {
    async fn send(&self, msg: &OutgoingEmail) -> AppResult<()> {
        let message = self.build_message(msg)?;

        // Timeout 3 s (regle d'or projet) sur l'aller-retour SMTP. Toute erreur,
        // y compris l'expiration du timeout, est tracee et mappee en EmailSend
        // sans fuite du mot de passe (lettre ne l'inclut pas dans ses erreurs).
        let result = tokio::time::timeout(SEND_TIMEOUT, self.transport.send(message)).await;

        match result {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) => {
                let detail: String = format!("envoi SMTP echoue : {e}")
                    .chars()
                    .take(200)
                    .collect();
                tracing::error!("{detail}");
                Err(AppError::EmailSend(detail))
            }
            Err(_) => {
                let detail = format!("envoi SMTP expire apres {} s", SEND_TIMEOUT.as_secs());
                tracing::error!("{detail}");
                Err(AppError::EmailSend(detail))
            }
        }
    }
}

/// Selectionne le provider email selon la configuration.
///
/// `"resend"` construit un [`ResendProvider`] et `"smtp"` un [`SmtpProvider`] (la
/// presence des secrets requis est garantie par la validation de
/// `AppConfig::from_env`). Toute autre valeur retombe sur le [`StubProvider`],
/// adapte au dev et aux tests sans cle ni serveur SMTP.
///
/// La construction du [`SmtpProvider`] peut echouer (config invalide) : on
/// panique alors au DEMARRAGE avec un message clair, comportement tolere pour
/// l'init et coherent avec la validation deja faite par `AppConfig`.
pub fn from_config(config: &AppConfig) -> Arc<dyn EmailProvider> {
    match config.email_provider.as_str() {
        "resend" => {
            let key = config.email_provider_api_key.clone().unwrap_or_default();
            Arc::new(ResendProvider::new(key))
        }
        "smtp" => match SmtpProvider::from_config(config) {
            Ok(provider) => Arc::new(provider),
            Err(e) => panic!("provider SMTP non initialisable au demarrage : {e}"),
        },
        _ => Arc::new(StubProvider::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message_de_test() -> OutgoingEmail {
        OutgoingEmail {
            to: "client@example.test".to_string(),
            from: "Lunatech AI Audit <audit@lunatech.com>".to_string(),
            reply_to: "contact@lunatech.com".to_string(),
            subject: "Votre rapport AI Readiness LUNA-20260530-7K2QF3".to_string(),
            html_body: "<p>Bonjour</p>".to_string(),
            text_body: "Bonjour".to_string(),
        }
    }

    #[tokio::test]
    async fn stub_enregistre_les_messages() {
        let stub = StubProvider::new();
        assert!(stub.sent().is_empty());

        stub.send(&message_de_test())
            .await
            .expect("le stub ne doit jamais echouer");

        let captures = stub.sent();
        assert_eq!(captures.len(), 1);
        assert_eq!(captures[0], message_de_test());
    }

    #[tokio::test]
    async fn from_config_retombe_sur_le_stub_par_defaut() {
        let config = AppConfig::for_tests();
        let provider = from_config(&config);
        // Le stub accepte tout message sans erreur.
        provider
            .send(&message_de_test())
            .await
            .expect("le provider par defaut doit etre le stub");
    }

    fn config_smtp(port: u16) -> AppConfig {
        AppConfig {
            email_provider: "smtp".into(),
            smtp_host: Some("smtp.lunatech.test".into()),
            smtp_port: port,
            smtp_login: Some("audit@lunatech.test".into()),
            smtp_password: Some("secret".into()),
            ..AppConfig::for_tests()
        }
    }

    #[test]
    fn smtp_provider_se_construit_en_starttls_sur_587() {
        // On verifie uniquement la construction du transport : aucun envoi reel,
        // aucune connexion socket n'est ouverte ici.
        let provider = SmtpProvider::from_config(&config_smtp(587))
            .expect("construction STARTTLS sur 587 doit reussir");
        // Le message multipart doit aussi se construire pour un destinataire valide.
        provider
            .build_message(&message_de_test())
            .expect("le message multipart doit se construire");
    }

    #[test]
    fn smtp_provider_se_construit_en_tls_implicite_sur_465() {
        let provider = SmtpProvider::from_config(&config_smtp(465))
            .expect("construction TLS implicite sur 465 doit reussir");
        provider
            .build_message(&message_de_test())
            .expect("le message multipart doit se construire");
    }

    #[test]
    fn smtp_provider_echoue_sans_host() {
        let config = AppConfig {
            email_provider: "smtp".into(),
            smtp_host: None,
            ..AppConfig::for_tests()
        };
        assert!(matches!(
            SmtpProvider::from_config(&config),
            Err(AppError::EmailSend(_))
        ));
    }

    #[test]
    fn smtp_provider_rejette_un_destinataire_invalide() {
        let provider =
            SmtpProvider::from_config(&config_smtp(587)).expect("construction doit reussir");
        let mut msg = message_de_test();
        msg.to = "pas une adresse".into();
        assert!(matches!(
            provider.build_message(&msg),
            Err(AppError::EmailSend(_))
        ));
    }
}
