//! Types d'erreur unifiés pour l'application.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("ressource introuvable")]
    NotFound,

    #[error("entrée invalide : {0}")]
    BadRequest(String),

    #[error("erreur base de données : {0}")]
    Database(#[from] sqlx::Error),

    #[error("erreur HTTP externe : {0}")]
    Http(#[from] reqwest::Error),

    #[error("erreur interne : {0}")]
    Internal(#[from] anyhow::Error),

    #[error("erreur de template : {0}")]
    Template(#[from] askama::Error),

    /// Échec de la génération du rapport PDF (diagnostics Typst formatés en
    /// chaîne lisible côté serveur, jamais exposés bruts au client).
    #[error("erreur de génération PDF : {0}")]
    Pdf(String),

    /// Échec de la génération d'un graphique (radar ou barres comparatives)
    /// via plotters, ou de l'écriture du SVG en mémoire.
    #[error("erreur de génération de graphique : {0}")]
    Chart(String),

    /// L'audit n'est pas terminé : le questionnaire doit être complété avant de
    /// pouvoir télécharger le rapport.
    #[error("audit non terminé, complétez le questionnaire avant de télécharger")]
    AuditIncomplete,

    /// Échec du rendu PDF (diagnostics Typst formatés en chaîne lisible côté
    /// serveur, jamais exposés bruts au client).
    #[error("erreur de rendu PDF : {0}")]
    PdfRender(String),

    /// Le rendu PDF a dépassé le délai imparti.
    #[error("délai de génération PDF dépassé")]
    PdfTimeout,

    /// Échec de l'envoi d'un message email. Cette variante n'est jamais
    /// convertie en réponse HTTP : l'envoi se fait depuis un `tokio::spawn` en
    /// fire and forget, et l'erreur est uniquement tracée côté serveur.
    #[error("erreur d'envoi du message email : {0}")]
    EmailSend(String),

    /// Le token de partage du rapport est inconnu.
    #[error("lien de rapport inconnu")]
    ReportTokenInvalid,

    /// Le token de partage du rapport a expiré.
    #[error("lien de rapport expiré")]
    ReportTokenExpired,

    /// La locale demandée n'est pas supportée.
    #[error("locale invalide : {0}")]
    LocaleInvalid(String),

    /// La campagne d'audit étendu demandée n'existe pas. Mappée en 404.
    #[error("campagne d'audit etendu introuvable")]
    CampaignNotFound,

    /// Le lien d'invitation (token) est inconnu. Mappée en 404, sans fuite
    /// d'information sur l'existence ou non de la campagne.
    #[error("lien d'invitation invalide")]
    InvitationInvalid,

    /// La campagne est close, les réponses ne sont plus acceptées. Mappée en 410.
    #[error("cette campagne est close, les reponses ne sont plus acceptees")]
    CampaignClosed,

    /// L'invité a déjà répondu à cette invitation (anti double soumission).
    /// Mappée en 409.
    #[error("vous avez deja repondu a cette invitation")]
    AlreadyResponded,

    /// Le nombre d'invités est hors bornes (attendu 3 à 8). Mappée en 400.
    #[error("nombre d'invites invalide : attendu 3 a 8, recu {0}")]
    InviteCountInvalid(usize),

    /// Un audit étendu a déjà été lancé pour ce SIREN dans les 6 derniers mois
    /// (anti abus, 1 audit gratuit par SIREN). Mappée en 409.
    #[error("un audit etendu a deja ete lance pour ce SIREN dans les 6 derniers mois")]
    ExtendedAuditQuotaReached,

    /// L'API d'identification d'entreprise (recherche-entreprises) est
    /// indisponible ou a dépassé le délai (spec 12). L'utilisateur est invité à
    /// réessayer, aucun audit n'est créé. Le détail reqwest est tracé côté
    /// serveur, jamais exposé au client. Mappée en 503.
    #[error("service d'identification indisponible, veuillez réessayer")]
    CompanyLookupUnavailable,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "Introuvable".to_string()),
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            AppError::AuditIncomplete => (
                StatusCode::CONFLICT,
                "Audit non terminé, complétez le questionnaire avant de télécharger".to_string(),
            ),
            // Le détail Typst est tracé côté serveur, le client reçoit un message générique.
            AppError::PdfRender(detail) => {
                tracing::error!("erreur de rendu PDF : {}", detail);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Erreur interne".to_string(),
                )
            }
            AppError::PdfTimeout => (
                StatusCode::GATEWAY_TIMEOUT,
                "Délai de génération PDF dépassé".to_string(),
            ),
            AppError::ReportTokenInvalid => {
                (StatusCode::NOT_FOUND, "Lien de rapport inconnu".to_string())
            }
            AppError::ReportTokenExpired => {
                (StatusCode::GONE, "Lien de rapport expiré".to_string())
            }
            AppError::LocaleInvalid(loc) => {
                (StatusCode::BAD_REQUEST, format!("Locale invalide : {loc}"))
            }
            // Audit etendu (spec 02). Messages sobres, sans fuite d'information.
            AppError::CampaignNotFound => (
                StatusCode::NOT_FOUND,
                "Campagne d'audit etendu introuvable".to_string(),
            ),
            AppError::InvitationInvalid => (
                StatusCode::NOT_FOUND,
                "Lien d'invitation invalide".to_string(),
            ),
            AppError::CampaignClosed => (
                StatusCode::GONE,
                "Cette campagne est close, les reponses ne sont plus acceptees".to_string(),
            ),
            AppError::AlreadyResponded => (
                StatusCode::CONFLICT,
                "Vous avez deja repondu a cette invitation".to_string(),
            ),
            AppError::InviteCountInvalid(n) => (
                StatusCode::BAD_REQUEST,
                format!("Nombre d'invites invalide : attendu 3 a 8, recu {n}"),
            ),
            AppError::ExtendedAuditQuotaReached => (
                StatusCode::CONFLICT,
                "Un audit etendu a deja ete lance pour ce SIREN dans les 6 derniers mois"
                    .to_string(),
            ),
            // Spec 12 : echec d'identification d'entreprise. Aucun audit n'est cree
            // avant resolution, donc pas d'audit partiel. Message sobre, 503.
            AppError::CompanyLookupUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Service d'identification indisponible, veuillez réessayer".to_string(),
            ),
            // EmailSend ne doit jamais atteindre la couche HTTP : l'envoi se fait en
            // fire and forget depuis un tokio::spawn et l'erreur y est tracée. On la
            // mappe en 500 par sécurité pour rester exhaustif, mais ce cas est anormal.
            AppError::EmailSend(detail) => {
                tracing::error!("EmailSend a atteint la couche HTTP (anormal) : {}", detail);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Erreur interne".to_string(),
                )
            }
            _ => {
                tracing::error!("erreur serveur : {:?}", self);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Erreur interne".to_string(),
                )
            }
        };
        (status, msg).into_response()
    }
}

pub type AppResult<T> = std::result::Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_error_message_fr_sans_em_dash() {
        let err = AppError::Pdf("compilation".to_string());
        let msg = err.to_string();
        assert!(msg.contains("erreur de génération PDF"));
        assert!(msg.contains("compilation"));
        // Règle Lunatech : pas d'em dash dans les sorties.
        assert!(!msg.contains('\u{2014}'));
    }

    #[test]
    fn chart_error_message_fr_sans_em_dash() {
        let err = AppError::Chart("svg".to_string());
        let msg = err.to_string();
        assert!(msg.contains("erreur de génération de graphique"));
        assert!(msg.contains("svg"));
        // Règle Lunatech : pas d'em dash dans les sorties.
        assert!(!msg.contains('\u{2014}'));
    }

    #[test]
    fn report_error_messages_fr_sans_em_dash() {
        let cases = [
            AppError::AuditIncomplete.to_string(),
            AppError::PdfRender("typst".to_string()).to_string(),
            AppError::PdfTimeout.to_string(),
            AppError::EmailSend("smtp".to_string()).to_string(),
            AppError::ReportTokenInvalid.to_string(),
            AppError::ReportTokenExpired.to_string(),
            AppError::LocaleInvalid("zz".to_string()).to_string(),
        ];
        for msg in cases {
            assert!(!msg.contains('\u{2014}'), "em dash interdit dans : {msg}");
        }
    }

    #[test]
    fn report_error_http_status_mapping() {
        use axum::http::StatusCode;

        let status = |err: AppError| err.into_response().status();
        assert_eq!(status(AppError::AuditIncomplete), StatusCode::CONFLICT);
        assert_eq!(
            status(AppError::PdfRender("x".to_string())),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(status(AppError::PdfTimeout), StatusCode::GATEWAY_TIMEOUT);
        assert_eq!(status(AppError::ReportTokenInvalid), StatusCode::NOT_FOUND);
        assert_eq!(status(AppError::ReportTokenExpired), StatusCode::GONE);
        assert_eq!(
            status(AppError::LocaleInvalid("zz".to_string())),
            StatusCode::BAD_REQUEST
        );
    }

    #[test]
    fn extended_error_messages_fr_sans_em_dash() {
        let cases = [
            AppError::CampaignNotFound.to_string(),
            AppError::InvitationInvalid.to_string(),
            AppError::CampaignClosed.to_string(),
            AppError::AlreadyResponded.to_string(),
            AppError::InviteCountInvalid(2).to_string(),
            AppError::ExtendedAuditQuotaReached.to_string(),
        ];
        for msg in cases {
            assert!(!msg.contains('\u{2014}'), "em dash interdit dans : {msg}");
            assert!(!msg.contains('\u{2013}'), "en dash interdit dans : {msg}");
        }
    }

    #[test]
    fn extended_error_http_status_mapping() {
        use axum::http::StatusCode;

        let status = |err: AppError| err.into_response().status();
        assert_eq!(status(AppError::CampaignNotFound), StatusCode::NOT_FOUND);
        assert_eq!(status(AppError::InvitationInvalid), StatusCode::NOT_FOUND);
        assert_eq!(status(AppError::CampaignClosed), StatusCode::GONE);
        assert_eq!(status(AppError::AlreadyResponded), StatusCode::CONFLICT);
        assert_eq!(
            status(AppError::InviteCountInvalid(2)),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            status(AppError::ExtendedAuditQuotaReached),
            StatusCode::CONFLICT
        );
    }

    #[test]
    fn company_lookup_unavailable_mappe_503_et_sans_em_dash() {
        use axum::http::StatusCode;

        // Message FR sans ponctuation typographique (em dash, en dash, ellipse),
        // accents tolérés conformement a la regle Lunatech.
        let msg = AppError::CompanyLookupUnavailable.to_string();
        assert!(msg.contains("indisponible"));
        assert!(!msg.contains('\u{2014}'), "em dash interdit dans : {msg}");
        assert!(!msg.contains('\u{2013}'), "en dash interdit dans : {msg}");
        assert!(!msg.contains('\u{2026}'), "ellipse interdite dans : {msg}");

        // Mappee en 503 Service Unavailable.
        assert_eq!(
            AppError::CompanyLookupUnavailable.into_response().status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
    }
}
