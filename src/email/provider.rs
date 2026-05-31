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
        let mut guard = self
            .sent
            .lock()
            .map_err(|_| AppError::EmailSend("mutex du StubProvider empoisonne".to_string()))?;
        guard.push(msg.clone());
        Ok(())
    }
}

/// Selectionne le provider email selon la configuration.
///
/// `"resend"` construit un [`ResendProvider`] (la presence de la cle est garantie
/// par la validation de `AppConfig::from_env`). Toute autre valeur retombe sur le
/// [`StubProvider`], adapte au dev et aux tests sans cle API.
pub fn from_config(config: &AppConfig) -> Arc<dyn EmailProvider> {
    match config.email_provider.as_str() {
        "resend" => {
            let key = config.email_provider_api_key.clone().unwrap_or_default();
            Arc::new(ResendProvider::new(key))
        }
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
}
