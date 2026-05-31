//! Route publique d'acces au rapport par token (spec 03, T-03-25).
//!
//! Un client recoit par email un lien `GET /rapport/:token` ou `token` est un
//! token de partage opaque (base64url, 43 caracteres, voir [`crate::report::token`]).
//! La route valide le format du token AVANT toute requete DB (pas de fuite ni de
//! charge inutile sur un token malforme), puis charge l'audit, controle
//! l'expiration (AC 19) et la completude (un token n'est emis qu'a la
//! finalisation), et sert le PDF en `inline`.
//!
//! Internationalisation (AC 33) : la locale du lien est figee dans
//! `report_token_locale` au moment de l'envoi de l'email et lue ici (et non la
//! locale de session). Le rendu suit cette locale via
//! [`crate::routes::report::render_locale`] : un lien EN sert un PDF EN, un lien
//! FR un PDF FR (parite garantie par le canary `report::canary`).

use crate::error::{AppError, AppResult};
use crate::i18n::Locale;
use crate::models::Assessment;
use crate::report::token;
use crate::routes::report::{render_audit_pdf, render_locale};
use crate::scoring::{self, benchmark::median_scores_for};
use crate::AppState;
use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::Response;

/// Page sobre FR/EN servie quand un token est inconnu (HTTP 404).
#[derive(Template)]
#[template(path = "public_report/fr/not_found.html")]
struct NotFoundFrTemplate;

/// Page sobre EN servie quand un token est inconnu (charpente AC 33).
#[derive(Template)]
#[template(path = "public_report/en/not_found.html")]
struct NotFoundEnTemplate;

/// Page sobre FR servie quand un token a expire (HTTP 410, AC 19).
#[derive(Template)]
#[template(path = "public_report/fr/expired.html")]
struct ExpiredFrTemplate;

/// Page sobre EN servie quand un token a expire (charpente AC 33).
#[derive(Template)]
#[template(path = "public_report/en/expired.html")]
struct ExpiredEnTemplate;

/// Rend la page "lien introuvable" localisee avec le statut HTTP 404.
fn render_not_found(locale: Locale) -> Response {
    let body = match locale {
        Locale::Fr => NotFoundFrTemplate.render(),
        Locale::En => NotFoundEnTemplate.render(),
    };
    page_response(StatusCode::NOT_FOUND, body)
}

/// Rend la page "lien expire" localisee avec le statut HTTP 410 (AC 19).
fn render_expired(locale: Locale) -> Response {
    let body = match locale {
        Locale::Fr => ExpiredFrTemplate.render(),
        Locale::En => ExpiredEnTemplate.render(),
    };
    page_response(StatusCode::GONE, body)
}

/// Emballe un rendu Askama en reponse HTML avec le statut voulu. Un echec de
/// rendu (improbable pour ces gabarits statiques) retombe en 500 generique sans
/// fuite de detail.
fn page_response(status: StatusCode, body: Result<String, askama::Error>) -> Response {
    match body {
        Ok(html) => (
            status,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            html,
        )
            .into_response(),
        Err(e) => {
            tracing::error!("echec du rendu d'une page de rapport public : {e}");
            (StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne").into_response()
        }
    }
}

/// Resout la locale figee dans le token (`report_token_locale`) vers une
/// [`Locale`], avec repli FR si la colonne est nulle ou invalide. C'est cette
/// locale qui pilote le rendu (AC 33), propagee telle quelle par `render_locale`.
fn token_locale(assessment: &Assessment) -> Locale {
    assessment
        .report_token_locale
        .as_deref()
        .and_then(|s| s.parse().ok())
        .unwrap_or(Locale::Fr)
}

/// Indique si l'instant d'expiration ISO 8601 est deja passe. Tolerante : un
/// horodatage illisible est traite comme expire (fail safe : on refuse plutot
/// que de servir un lien dont la validite ne peut etre prouvee).
fn is_expired(expires_at: Option<&str>, now: chrono::DateTime<chrono::Utc>) -> bool {
    match expires_at.and_then(parse_iso) {
        Some(deadline) => deadline <= now,
        None => true,
    }
}

/// Parse une date ISO 8601 stockee en TEXT. Accepte le RFC 3339 (format
/// d'ecriture du token, `to_rfc3339`) et, par tolerance, le format naif SQLite
/// `YYYY-MM-DD HH:MM:SS` (suppose UTC). Renvoie `None` sans paniquer sinon.
fn parse_iso(raw: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&chrono::Utc));
    }
    chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S")
        .ok()
        .map(|naive| naive.and_utc())
}

/// Sert le PDF du rapport a partir d'un token de partage (`GET /rapport/:token`).
///
/// Sequence de controles :
/// 1. Format du token (`token::validate`) : 404 AVANT toute requete DB.
/// 2. Existence en base (`load_by_token`) : page 404 localisee si inconnu.
/// 3. Expiration (`report_token_expires_at`) : page 410 localisee si depassee (AC 19).
/// 4. Completude (`completed_at`) : 409 si l'audit n'est pas finalise.
///
/// La locale du token est lue puis propagee au rendu par `render_locale` (AC 33) :
/// le PDF est dans la langue du lien. La reponse 200 porte
/// `Content-Type: application/pdf`, un `Content-Disposition: inline` au nom de
/// fichier derive de la reference d'audit, et `Cache-Control: no-store`.
pub async fn serve_pdf_by_token(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> AppResult<Response> {
    // 1. Format : on rejette en 404 sans jamais toucher la DB (pas de fuite, pas
    // de charge sur un token manifestement faux).
    if !token::validate(&token) {
        return Err(AppError::ReportTokenInvalid);
    }

    // 2. Existence : un token inconnu donne une page 404 sobre localisee.
    let assessment = match Assessment::load_by_token(&state.db, &token).await? {
        Some(a) => a,
        None => return Ok(render_not_found(Locale::Fr)),
    };

    let token_locale = token_locale(&assessment);

    // 3. Expiration (AC 19) : page 410 invitant a relancer un audit.
    if is_expired(
        assessment.report_token_expires_at.as_deref(),
        chrono::Utc::now(),
    ) {
        return Ok(render_expired(token_locale));
    }

    // 4. Completude : un token n'est emis qu'a la finalisation, donc un audit
    // non termine derriere un token est anormal et refuse (409).
    if assessment.completed_at.is_none() {
        return Err(AppError::AuditIncomplete);
    }

    let score = scoring::compute(&assessment);
    let medians = median_scores_for(&assessment);

    // AC 33 : la locale du token est resolue puis propagee au rendu par
    // `render_locale`. Les recos suivent cette meme locale de rendu.
    let locale = render_locale(token_locale);
    let recs = scoring::recommendations(&assessment, &score, locale);
    let rendered = render_audit_pdf(
        state.config.clone(),
        assessment,
        score,
        recs,
        medians,
        locale,
    )
    .await?;

    let filename = crate::report::filename_from_reference_str(&rendered.reference, locale);

    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{filename}\""),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        rendered.bytes,
    )
        .into_response())
}

// ----- T-03-25 : tests d'integration de la route publique tokenisee. -----
//
// Comme pour `routes/report.rs`, le crate est un binaire : on appelle le handler
// DIRECTEMENT avec ses extracteurs (`State`, `Path`) sur une SQLite en memoire,
// dont la table `assessment` est creee a la main (memes colonnes que
// `Assessment::load`/`load_by_token`).
#[cfg(test)]
mod integration {
    use super::serve_pdf_by_token;
    use crate::config::AppConfig;
    use crate::AppState;
    use axum::extract::{Path, State};
    use axum::http::{header, StatusCode};
    use axum::response::Response;

    // Token base64url valide (43 caracteres) reutilise dans plusieurs cas.
    const TOKEN_VALIDE: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";
    const TOKEN_EXPIRE: &str = "expireXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX";
    const TOKEN_PARTIEL: &str = "partielXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX";

    fn config_test() -> AppConfig {
        AppConfig::for_tests()
    }

    fn app_state(db: sqlx::SqlitePool) -> AppState {
        AppState {
            config: config_test(),
            db,
            http: reqwest::Client::new(),
            token_cache: std::sync::Arc::new(tokio::sync::RwLock::new(None)),
            email: std::sync::Arc::new(crate::email::StubProvider::new()),
        }
    }

    // Ouvre une SQLite en memoire mono-connexion et cree la table assessment.
    async fn db_de_test() -> sqlx::SqlitePool {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture de la SQLite en memoire de test");

        sqlx::query(
            "CREATE TABLE assessment (\
                 id TEXT PRIMARY KEY, \
                 siren TEXT NOT NULL, \
                 company_name TEXT NOT NULL, \
                 naf_code TEXT, \
                 size_bucket TEXT, \
                 created_at TEXT, \
                 answers TEXT, \
                 enrichment TEXT, \
                 email TEXT, \
                 consent_recontact INTEGER, \
                 completed_at TEXT, \
                 report_token TEXT, \
                 report_token_expires_at TEXT, \
                 report_token_locale TEXT\
             )",
        )
        .execute(&db)
        .await
        .expect("creation de la table assessment");

        db
    }

    // Jeu de reponses complet (memes cles que les tests de report.rs).
    fn answers_complet() -> String {
        serde_json::json!({
            "q3_stage": "pilote",
            "q4_roadmap": "oui",
            "q5_data": "partielles",
            "q6_stack": "cloud",
            "q7_talents": "interne",
            "q8_governance": "charte",
            "q9_culture": "ouverte",
            "q10_budget": "alloue",
            "q12_usecase": "Automatiser le support client.",
            "q13_data": "a_nettoyer",
            "q14_sponsor": "comex",
            "q15_horizon": "3_6"
        })
        .to_string()
    }

    // Insere un audit tokenise. `completed_at` et `expires_at` (ISO RFC 3339) sont
    // optionnels pour fabriquer les cas expire / non complete.
    async fn inserer_audit(
        db: &sqlx::SqlitePool,
        id: &str,
        token: &str,
        completed_at: Option<&str>,
        expires_at: &str,
        locale: &str,
    ) {
        sqlx::query(
            "INSERT INTO assessment \
                 (id, siren, company_name, naf_code, size_bucket, created_at, answers, enrichment, \
                  email, consent_recontact, completed_at, report_token, report_token_expires_at, \
                  report_token_locale) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULL, 0, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind("123456789")
        .bind("Acme")
        .bind("62.01Z")
        .bind("PE")
        .bind("2026-05-01T10:00:00+00:00")
        .bind(answers_complet())
        .bind("{}")
        .bind(completed_at)
        .bind(token)
        .bind(expires_at)
        .bind(locale)
        .execute(db)
        .await
        .expect("insertion de l'audit tokenise");
    }

    fn header_str<'a>(response: &'a Response, name: header::HeaderName) -> &'a str {
        response
            .headers()
            .get(&name)
            .unwrap_or_else(|| panic!("l'en-tete {name} doit etre present"))
            .to_str()
            .unwrap_or_else(|_| panic!("l'en-tete {name} doit etre une chaine ASCII valide"))
    }

    async fn corps_octets(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("lecture du corps de la reponse")
            .to_vec()
    }

    // TOKEN MALFORME : un token hors charset/longueur doit renvoyer 404 sans
    // jamais toucher la DB. On le prouve indirectement : la base est VIDE (pas
    // meme de table assessment), donc toute requete DB paniquerait ; le 404
    // obtenu prouve que la validation precede l'acces base.
    #[tokio::test]
    async fn token_malforme_renvoie_404_sans_requete_db() {
        // DB sans table assessment : toute requete leverait une erreur SQL.
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture SQLite en memoire");
        let state = app_state(db);

        let res = serve_pdf_by_token(State(state), Path("trop-court".to_string())).await;
        let err = res
            .err()
            .expect("un token malforme doit produire une erreur");
        assert_eq!(
            axum::response::IntoResponse::into_response(err).status(),
            StatusCode::NOT_FOUND,
            "un token malforme doit retomber en 404 sans fuite"
        );
    }

    // TOKEN INCONNU : format valide mais absent en base -> page 404 sobre.
    #[tokio::test]
    async fn token_inconnu_renvoie_404() {
        let db = db_de_test().await;
        let state = app_state(db);

        let response = serve_pdf_by_token(State(state), Path(TOKEN_VALIDE.to_string()))
            .await
            .expect("un token inconnu doit rendre une page 404, pas une erreur");
        assert_eq!(
            response.status(),
            StatusCode::NOT_FOUND,
            "un token inconnu doit renvoyer 404"
        );
        let body = corps_octets(response).await;
        assert!(
            !body.starts_with(b"%PDF-"),
            "un token inconnu ne doit jamais servir de PDF"
        );
    }

    // TOKEN VALIDE + AUDIT COMPLETE : 200 PDF inline, no-store.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn token_valide_audit_complet_renvoie_200_pdf() {
        let db = db_de_test().await;
        inserer_audit(
            &db,
            "11111111-1111-1111-1111-111111111111",
            TOKEN_VALIDE,
            Some("2026-05-15T10:00:00+00:00"),
            "2099-01-01T00:00:00+00:00",
            "fr",
        )
        .await;
        let state = app_state(db);

        let response = serve_pdf_by_token(State(state), Path(TOKEN_VALIDE.to_string()))
            .await
            .expect("un token valide sur un audit complete doit reussir");

        assert_eq!(response.status(), StatusCode::OK, "doit renvoyer 200");
        assert_eq!(
            header_str(&response, header::CONTENT_TYPE),
            "application/pdf",
            "le Content-Type doit etre application/pdf"
        );
        let disposition = header_str(&response, header::CONTENT_DISPOSITION).to_string();
        assert!(
            disposition.starts_with("inline; filename=\"rapport-LUNA-"),
            "le PDF doit etre servi inline avec un nom de fichier FR, obtenu {disposition:?}"
        );
        assert_eq!(
            header_str(&response, header::CACHE_CONTROL),
            "no-store",
            "le Cache-Control doit etre no-store"
        );

        let pdf = corps_octets(response).await;
        assert!(
            pdf.starts_with(b"%PDF-"),
            "le corps doit etre un PDF valide (%PDF-)"
        );
    }

    // TOKEN EN : report_token_locale='en'. EN desactive pour l'affichage (decision
    // PO 2026-05-31) : render_locale est re-epingle FR, donc meme un token EN rend
    // un PDF FR. On asserte donc un nom de fichier prefixe rapport- (et non report-),
    // preuve de l'epinglage. Reactivation EN = render_locale renvoie `requested`.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn token_locale_en_rend_tout_de_meme_fr() {
        let db = db_de_test().await;
        inserer_audit(
            &db,
            "33333333-3333-3333-3333-333333333333",
            TOKEN_VALIDE,
            Some("2026-05-15T10:00:00+00:00"),
            "2099-01-01T00:00:00+00:00",
            "en",
        )
        .await;
        let state = app_state(db);

        let response = serve_pdf_by_token(State(state), Path(TOKEN_VALIDE.to_string()))
            .await
            .expect("un token EN doit reussir");
        assert_eq!(response.status(), StatusCode::OK);
        let disposition = header_str(&response, header::CONTENT_DISPOSITION).to_string();
        assert!(
            disposition.contains("rapport-LUNA-"),
            "EN desactive : un token EN rend tout de meme un PDF FR (nom rapport-), obtenu {disposition:?}"
        );
        assert!(
            !disposition.contains("report-LUNA-"),
            "aucun nom de fichier EN ne doit apparaitre (rendu epingle FR)"
        );
    }

    // TOKEN EXPIRE : 410 + page localisee invitant a relancer un audit (AC 19).
    #[tokio::test]
    async fn token_expire_renvoie_410() {
        let db = db_de_test().await;
        inserer_audit(
            &db,
            "22222222-2222-2222-2222-222222222222",
            TOKEN_EXPIRE,
            Some("2026-05-15T10:00:00+00:00"),
            "2000-01-01T00:00:00+00:00",
            "fr",
        )
        .await;
        let state = app_state(db);

        let response = serve_pdf_by_token(State(state), Path(TOKEN_EXPIRE.to_string()))
            .await
            .expect("un token expire doit rendre une page 410, pas une erreur");
        assert_eq!(
            response.status(),
            StatusCode::GONE,
            "un token expire doit renvoyer 410 (AC 19)"
        );
        let body = corps_octets(response).await;
        assert!(
            !body.starts_with(b"%PDF-"),
            "un token expire ne doit pas servir de PDF"
        );
        let html = String::from_utf8_lossy(&body);
        assert!(
            html.contains("expiré"),
            "la page 410 doit mentionner l'expiration"
        );
    }

    // TOKEN D'UN AUDIT NON COMPLETE : 409 (un token ne devrait exister que pour
    // un audit finalise ; ce cas est anormal et refuse).
    #[tokio::test]
    async fn token_audit_non_complete_renvoie_409() {
        let db = db_de_test().await;
        inserer_audit(
            &db,
            "44444444-4444-4444-4444-444444444444",
            TOKEN_PARTIEL,
            None,
            "2099-01-01T00:00:00+00:00",
            "fr",
        )
        .await;
        let state = app_state(db);

        let res = serve_pdf_by_token(State(state), Path(TOKEN_PARTIEL.to_string())).await;
        let err = res
            .err()
            .expect("un audit non complete derriere un token doit produire une erreur");
        assert_eq!(
            axum::response::IntoResponse::into_response(err).status(),
            StatusCode::CONFLICT,
            "un audit non complete doit retomber en 409"
        );
    }

    #[test]
    fn is_expired_traite_les_bornes_et_les_dates_illisibles() {
        use super::is_expired;
        let now = chrono::Utc::now();
        let passe = (now - chrono::Duration::hours(1)).to_rfc3339();
        let futur = (now + chrono::Duration::hours(1)).to_rfc3339();
        assert!(is_expired(Some(&passe), now), "date passee = expire");
        assert!(!is_expired(Some(&futur), now), "date future = valide");
        assert!(
            is_expired(None, now),
            "absence de date = expire (fail safe)"
        );
        assert!(
            is_expired(Some("pas-une-date"), now),
            "date illisible = expire"
        );
    }
}
