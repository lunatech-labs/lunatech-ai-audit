//! Preference de langue de l'utilisateur (spec 03, T-03-16).
//!
//! POST /preferences/locale : met a jour la locale courante en session puis
//! redirige (303 See Other) vers la page d'origine. La locale est persistee en
//! session signee cote serveur (voir `i18n::extractor`), pas en base : c'est un
//! attribut de la visite, pas de l'audit (decision du plan, section i18n).

use std::str::FromStr;

use axum::extract::Form;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use tower_sessions::Session;

use crate::i18n::Locale;

/// Cle de stockage de la locale en session (miroir de `i18n::extractor`).
const SESSION_KEY: &str = "locale";

/// Corps du formulaire de bascule de langue.
///
/// `locale` est obligatoire (`fr` ou `en`, ou un tag etendu accepte par
/// `Locale::from_str`). `redirect_to` est optionnel : a defaut, on redirige vers
/// la racine.
#[derive(Debug, Deserialize)]
pub struct LocaleForm {
    /// Locale demandee, parsee via [`Locale::from_str`].
    locale: String,
    /// Cible de redirection apres mise a jour. Repli sur `/` si absente.
    redirect_to: Option<String>,
}

/// Met a jour la locale en session et redirige vers `redirect_to` (303).
///
/// - `locale` invalide -> `400 Bad Request` avec un message clair (pas d'ecriture
///   en session) ;
/// - `locale` valide -> ecriture en session puis `303 See Other` vers
///   `redirect_to` (a defaut `/`).
///
/// Le 303 force le navigateur a recharger la page cible en GET, qui herite alors
/// de la nouvelle locale via l'extracteur `LocaleExt` (AC 29).
pub async fn set_locale(session: Session, Form(form): Form<LocaleForm>) -> Response {
    let locale = match Locale::from_str(&form.locale) {
        Ok(locale) => locale,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                format!("Locale invalide : {}", form.locale),
            )
                .into_response();
        }
    };

    if session.insert(SESSION_KEY, locale).await.is_err() {
        // Echec d'ecriture de session : on n'echoue pas la navigation, on trace et
        // on redirige quand meme (graceful degradation).
        tracing::error!(locale = %locale, "echec de l'ecriture de la locale en session");
    }

    // Securite : on ne redirige que vers un chemin local. `redirect_to` vient du
    // formulaire (donc de l'exterieur) : sans garde, un attaquant forgerait une
    // redirection vers un domaine tiers (open redirect, vecteur de phishing). On
    // exige un chemin absolu local commencant par un seul `/`, sans `//` ni `/\`
    // (qui seraient interpretes comme un host par les navigateurs) et sans `:`.
    let target = form
        .redirect_to
        .filter(|t| is_local_path(t))
        .unwrap_or_else(|| "/".to_string());
    Redirect::to(&target).into_response()
}

/// Vrai si `target` est un chemin de redirection local sur, donc non exploitable
/// en open redirect. On refuse les URLs absolues (`http://`, `//host`, `/\host`)
/// et tout ce qui porte un `:` (schemes, `javascript:`).
fn is_local_path(target: &str) -> bool {
    target.starts_with('/')
        && !target.starts_with("//")
        && !target.starts_with("/\\")
        && !target.contains(':')
}

// ----- T-03-16 : tests d'integration de POST /preferences/locale. -----
//
// On exerce le VRAI chemin : un Router de test porte le meme SessionManagerLayer
// que la production, la route POST /preferences/locale et une route GET /read qui
// renvoie la locale resolue par LocaleExt. On tape des requetes HTTP completes
// via tower::ServiceExt::oneshot et on rejoue le cookie de session pour verifier
// que la locale a bien ete persistee.
#[cfg(test)]
mod integration {
    use super::*;
    use crate::i18n::LocaleExt;
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use axum::routing::{get, post};
    use axum::Router;
    use tower::ServiceExt;
    use tower_sessions::{MemoryStore, SessionManagerLayer};

    // Renvoie la locale resolue par LocaleExt (chemin de production).
    async fn lire_locale(LocaleExt(locale): LocaleExt) -> String {
        locale.as_str().to_string()
    }

    fn app() -> Router {
        let session_layer = SessionManagerLayer::new(MemoryStore::default()).with_secure(false);
        Router::new()
            .route("/preferences/locale", post(set_locale))
            .route("/read", get(lire_locale))
            .layer(session_layer)
    }

    // Construit une requete POST form-urlencoded sur /preferences/locale.
    fn post_locale(body: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri("/preferences/locale")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body.to_string()))
            .expect("construction de la requete POST")
    }

    async fn corps_str(response: axum::response::Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("lecture du corps");
        String::from_utf8(bytes.to_vec()).expect("corps UTF-8 valide")
    }

    // locale=en + redirect_to -> 303 vers la cible ET session mise a jour.
    #[tokio::test]
    async fn locale_en_avec_redirect_pose_la_session_et_redirige() {
        let app = app();
        let response = app
            .clone()
            .oneshot(post_locale("locale=en&redirect_to=%2Faudit%2Fabc%2Fresult"))
            .await
            .expect("appel set_locale");

        assert_eq!(
            response.status(),
            StatusCode::SEE_OTHER,
            "une locale valide doit rediriger en 303 See Other"
        );
        assert_eq!(
            response
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok()),
            Some("/audit/abc/result"),
            "la redirection doit pointer vers redirect_to"
        );

        // Rejoue le cookie de session : la locale doit etre persistee a En.
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .expect("un cookie de session doit etre emis")
            .to_str()
            .expect("cookie ASCII")
            .split(';')
            .next()
            .expect("paire nom=valeur")
            .to_string();

        let read = app
            .oneshot(
                Request::builder()
                    .uri("/read")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .expect("requete de lecture"),
            )
            .await
            .expect("appel lecture");
        assert_eq!(read.status(), StatusCode::OK);
        assert_eq!(
            corps_str(read).await,
            "en",
            "la session doit refleter la locale posee (en)"
        );
    }

    // locale=de -> 400 (locale invalide), aucune redirection.
    #[tokio::test]
    async fn locale_invalide_renvoie_400() {
        let response = app()
            .oneshot(post_locale("locale=de&redirect_to=%2F"))
            .await
            .expect("appel set_locale");
        assert_eq!(
            response.status(),
            StatusCode::BAD_REQUEST,
            "une locale non supportee doit renvoyer 400"
        );
    }

    // Securite : un redirect_to externe est neutralise vers la racine (anti open
    // redirect). On couvre les vecteurs classiques : URL absolue, `//host`, `/\host`.
    #[tokio::test]
    async fn redirect_to_externe_est_neutralise_vers_racine() {
        for vecteur in [
            "locale=fr&redirect_to=https%3A%2F%2Fevil.example",
            "locale=fr&redirect_to=%2F%2Fevil.example",
            "locale=fr&redirect_to=%2F%5Cevil.example",
        ] {
            let response = app().oneshot(post_locale(vecteur)).await.expect("appel");
            assert_eq!(response.status(), StatusCode::SEE_OTHER);
            assert_eq!(
                response
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|v| v.to_str().ok()),
                Some("/"),
                "une cible externe doit etre neutralisee vers la racine, vecteur {vecteur}"
            );
        }
    }

    // Sans redirect_to -> 303 vers la racine.
    #[tokio::test]
    async fn sans_redirect_to_redirige_vers_racine() {
        let response = app()
            .oneshot(post_locale("locale=fr"))
            .await
            .expect("appel set_locale");
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok()),
            Some("/"),
            "sans redirect_to, on redirige vers la racine"
        );
    }
}
