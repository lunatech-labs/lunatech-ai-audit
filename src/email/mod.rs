//! Composition et envoi de l'email de fin d'audit (spec 03, T-03-21 a T-03-23).
//!
//! Le module expose le trait [`EmailProvider`], ses implementations Resend et Stub
//! ([`provider`]), le rendu des corps via Askama ([`templates`]) et l'orchestration
//! [`send_report_link`] qui assemble le tout : token, persistance, message, envoi.
//!
//! Voir `specs/03-rapport-pdf-client/plan.md`, section "Envoi email et lien tokenise".

pub mod provider;
pub mod templates;

// Re-exports de l'API publique email. ResendProvider et StubProvider sont
// consommes par d'autres taches de la spec 03 (handler de fin d'audit, tests).
#[allow(unused_imports)]
pub use provider::{from_config, EmailProvider, OutgoingEmail, ResendProvider, StubProvider};

use chrono::{DateTime, Datelike, Utc};

use crate::error::AppResult;
use crate::i18n::Locale;
use crate::models::assessment::Assessment;
use crate::report::reference::audit_reference;
use crate::report::token;
use crate::AppState;

/// Envoie le lien de rapport au client dans la langue passee en parametre.
///
/// Comportement (AC #18, #26, #33) :
/// - si l'audit n'a pas d'email, on trace un avertissement et on renvoie `Ok(())`
///   (rien a envoyer, ce n'est pas une erreur) ;
/// - idempotence du token : un token actif (non expire) est reutilise tel quel,
///   sans changer la locale d'origine figee a l'envoi initial ;
/// - sinon un nouveau token est genere, persiste avec son expiration et la locale
///   courante (`report_token_locale`) ;
/// - la reference LUNA est derivee de `completed_at` (a defaut `created_at`, sinon
///   l'instant courant) pour rester stable entre l'email et un telechargement
///   ulterieur ;
/// - le message (sujet + corps HTML + texte) est compose puis remis au provider.
pub async fn send_report_link(state: &AppState, audit_id: &str, locale: Locale) -> AppResult<()> {
    let assessment = Assessment::load(&state.db, audit_id).await?;

    let Some(email) = assessment.email.clone() else {
        tracing::warn!(
            audit_id,
            "aucune adresse email sur l'audit, envoi du lien de rapport ignore"
        );
        return Ok(());
    };

    let now = Utc::now();
    let ResolvedToken {
        token: token_value,
        locale: link_locale,
    } = resolve_token(state, &assessment, locale, now).await?;

    // Reference stable : date de finalisation si connue, sinon creation, sinon now.
    let reference_date = assessment
        .completed_at
        .as_deref()
        .or(assessment.created_at.as_deref())
        .and_then(parse_iso)
        .unwrap_or(now);
    let reference = audit_reference(&assessment.id, reference_date);

    let link = format!("{}/rapport/{}", state.config.base_url, token_value);

    let expires_on = format_expiry(token::report_link_expiry(now), link_locale);

    let subject = templates::subject(link_locale, reference.as_str());
    let ctx = templates::ReportLinkContext {
        company_name: &assessment.company_name,
        link: &link,
        reference: reference.as_str(),
        expires_on: &expires_on,
    };
    let (html_body, text_body) = templates::render_bodies(link_locale, &ctx)?;

    let msg = OutgoingEmail {
        to: email,
        from: state.config.email_from.clone(),
        reply_to: state.config.email_reply_to.clone(),
        subject,
        html_body,
        text_body,
    };

    state.email.send(&msg).await
}

/// Token effectif a utiliser pour le lien, avec sa locale figee.
struct ResolvedToken {
    token: String,
    locale: Locale,
}

/// Resout le token a utiliser et renvoie le couple token + locale du lien.
///
/// Reutilise un token actif (avec sa locale d'origine figee, AC #33). Sinon en
/// genere un nouveau, le persiste avec son expiration et la locale courante.
async fn resolve_token(
    state: &AppState,
    assessment: &Assessment,
    locale: Locale,
    now: DateTime<Utc>,
) -> AppResult<ResolvedToken> {
    if let (Some(token_value), Some(expires_raw)) = (
        assessment.report_token.as_deref(),
        assessment.report_token_expires_at.as_deref(),
    ) {
        if parse_iso(expires_raw).is_some_and(|exp| exp > now) {
            // Token actif : on conserve token et locale d'origine (AC #33).
            let original = assessment
                .report_token_locale
                .as_deref()
                .and_then(|s| s.parse::<Locale>().ok())
                .unwrap_or(locale);
            return Ok(ResolvedToken {
                token: token_value.to_string(),
                locale: original,
            });
        }
    }

    let new_token = token::generate();
    let expires_at = token::report_link_expiry(now);
    sqlx::query(
        "UPDATE assessment \
         SET report_token = ?, report_token_expires_at = ?, report_token_locale = ? \
         WHERE id = ?",
    )
    .bind(&new_token)
    .bind(expires_at.to_rfc3339())
    .bind(locale.as_str())
    .bind(&assessment.id)
    .execute(&state.db)
    .await?;

    Ok(ResolvedToken {
        token: new_token,
        locale,
    })
}

/// Parse une date ISO 8601 (RFC 3339) stockee en TEXT vers `DateTime<Utc>`.
fn parse_iso(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|d| d.with_timezone(&Utc))
        .ok()
}

/// Formate une date d'expiration en libelle lisible selon la locale.
///
/// FR : `30 juin 2026`. EN : `30 June 2026`.
fn format_expiry(date: DateTime<Utc>, locale: Locale) -> String {
    let month = match locale {
        Locale::Fr => match date.month() {
            1 => "janvier",
            2 => "février",
            3 => "mars",
            4 => "avril",
            5 => "mai",
            6 => "juin",
            7 => "juillet",
            8 => "août",
            9 => "septembre",
            10 => "octobre",
            11 => "novembre",
            _ => "décembre",
        },
        Locale::En => match date.month() {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            _ => "December",
        },
    };
    format!("{} {} {}", date.day(), month, date.year())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use chrono::TimeZone;
    use std::sync::Arc;

    /// Construit un `AppState` de test avec une SQLite en memoire (une seule
    /// connexion pour partager la base entre insert et lecture) et un StubProvider.
    async fn state_de_test(stub: StubProvider) -> AppState {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture SQLite memoire");

        sqlx::query(
            "CREATE TABLE assessment (\
                 id TEXT PRIMARY KEY, siren TEXT NOT NULL, company_name TEXT NOT NULL, \
                 naf_code TEXT, size_bucket TEXT, created_at TEXT, answers TEXT, \
                 enrichment TEXT, email TEXT, consent_recontact INTEGER, completed_at TEXT, \
                 report_token TEXT, report_token_expires_at TEXT, report_token_locale TEXT)",
        )
        .execute(&db)
        .await
        .expect("creation table assessment");

        sqlx::query(
            "INSERT INTO assessment \
                 (id, siren, company_name, answers, enrichment, email, consent_recontact, created_at) \
             VALUES (?, ?, ?, '{}', '{}', ?, 0, datetime('now'))",
        )
        .bind("audit-email-1")
        .bind("123456789")
        .bind("Acme")
        .bind("client@example.test")
        .execute(&db)
        .await
        .expect("insertion audit");

        AppState {
            config: AppConfig::for_tests(),
            db,
            http: reqwest::Client::new(),
            token_cache: Arc::new(tokio::sync::RwLock::new(None)),
            email: Arc::new(stub),
        }
    }

    #[tokio::test]
    async fn send_report_link_capture_message_et_persiste_locale() {
        let stub = StubProvider::new();
        let state = state_de_test(stub.clone()).await;

        send_report_link(&state, "audit-email-1", Locale::En)
            .await
            .expect("envoi reussi");

        let captures = stub.sent();
        assert_eq!(captures.len(), 1, "un seul message attendu");
        let msg = &captures[0];
        assert_eq!(msg.to, "client@example.test");
        assert!(msg.subject.starts_with("Your AI Readiness report"));
        assert!(msg.html_body.contains("/rapport/"));
        assert!(msg.text_body.contains("LUNA-"));

        let locale: (Option<String>,) =
            sqlx::query_as("SELECT report_token_locale FROM assessment WHERE id = ?")
                .bind("audit-email-1")
                .fetch_one(&state.db)
                .await
                .expect("lecture locale");
        assert_eq!(locale.0.as_deref(), Some("en"));
    }

    // T-03-23 : miroir FR de send_report_link_capture_message_et_persiste_locale.
    // Le chrome de l'email est entierement bilingue (pas de prose analytique),
    // donc le rendu FR est valide meme sous le ship FR. On verifie le sujet FR,
    // un marqueur de corps propre au FR (absent du jeu EN), et la locale 'fr'
    // persistee sur le token.
    #[tokio::test]
    async fn send_report_link_fr_sujet_corps_et_locale_persistee() {
        let stub = StubProvider::new();
        let state = state_de_test(stub.clone()).await;

        send_report_link(&state, "audit-email-1", Locale::Fr)
            .await
            .expect("envoi FR reussi");

        let captures = stub.sent();
        assert_eq!(captures.len(), 1, "un seul message attendu");
        let msg = &captures[0];
        assert_eq!(msg.to, "client@example.test");
        // Sujet FR (catalogue locales/fr.toml : "Votre rapport AI Readiness ...").
        assert!(
            msg.subject.starts_with("Votre rapport AI Readiness"),
            "sujet FR attendu, obtenu : {}",
            msg.subject
        );
        // Marqueur de corps distinctif FR, present dans le jeu fr et absent du
        // jeu en (la salutation "Bonjour" n'apparait pas cote EN).
        assert!(
            msg.html_body.contains("Bonjour") && msg.text_body.contains("Bonjour"),
            "le corps FR doit contenir la salutation 'Bonjour'"
        );
        assert!(
            !msg.html_body.contains("clicking the button below"),
            "le corps FR ne doit pas contenir de marqueur EN"
        );

        let locale: (Option<String>,) =
            sqlx::query_as("SELECT report_token_locale FROM assessment WHERE id = ?")
                .bind("audit-email-1")
                .fetch_one(&state.db)
                .await
                .expect("lecture locale");
        assert_eq!(locale.0.as_deref(), Some("fr"));
    }

    // T-03-23 : miroir EN explicite. Sujet EN, corps issu des templates
    // templates/email/en/ (marqueur EN distinctif present en EN mais pas FR), et
    // locale 'en' persistee. Complete le test FR ci-dessus pour prouver que le
    // basculement de locale change reellement sujet + corps + locale stockee.
    #[tokio::test]
    async fn send_report_link_en_sujet_corps_et_locale_persistee() {
        let stub = StubProvider::new();
        let state = state_de_test(stub.clone()).await;

        send_report_link(&state, "audit-email-1", Locale::En)
            .await
            .expect("envoi EN reussi");

        let captures = stub.sent();
        assert_eq!(captures.len(), 1, "un seul message attendu");
        let msg = &captures[0];
        assert!(
            msg.subject.starts_with("Your AI Readiness report"),
            "sujet EN attendu, obtenu : {}",
            msg.subject
        );
        // Marqueur de corps distinctif EN, present en EN et absent du jeu FR.
        assert!(
            msg.html_body.contains("clicking the button below"),
            "le corps HTML EN doit contenir le marqueur EN distinctif"
        );
        assert!(
            msg.text_body.contains("at the following address"),
            "le corps texte EN doit contenir le marqueur EN distinctif"
        );
        assert!(
            !msg.html_body.contains("Bonjour"),
            "le corps EN ne doit pas contenir la salutation FR 'Bonjour'"
        );

        let locale: (Option<String>,) =
            sqlx::query_as("SELECT report_token_locale FROM assessment WHERE id = ?")
                .bind("audit-email-1")
                .fetch_one(&state.db)
                .await
                .expect("lecture locale");
        assert_eq!(locale.0.as_deref(), Some("en"));
    }

    #[tokio::test]
    async fn send_report_link_sans_email_est_noop() {
        let stub = StubProvider::new();
        let state = state_de_test(stub.clone()).await;
        sqlx::query("UPDATE assessment SET email = NULL WHERE id = ?")
            .bind("audit-email-1")
            .execute(&state.db)
            .await
            .expect("retrait email");

        send_report_link(&state, "audit-email-1", Locale::Fr)
            .await
            .expect("noop reussi");
        assert!(stub.sent().is_empty(), "aucun message sans adresse");
    }

    #[test]
    fn format_expiry_fr_et_en() {
        let date = Utc
            .with_ymd_and_hms(2026, 6, 30, 10, 0, 0)
            .single()
            .unwrap();
        assert_eq!(format_expiry(date, Locale::Fr), "30 juin 2026");
        assert_eq!(format_expiry(date, Locale::En), "30 June 2026");
    }

    #[test]
    fn parse_iso_round_trip() {
        let now = Utc.with_ymd_and_hms(2026, 5, 31, 9, 0, 0).single().unwrap();
        let raw = now.to_rfc3339();
        assert_eq!(parse_iso(&raw), Some(now));
        assert_eq!(parse_iso("pas une date"), None);
    }
}
