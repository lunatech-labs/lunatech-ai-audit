//! Resolution de la locale par requete et extracteur Axum associe.
//!
//! Ordre de resolution (voir plan, AC #30) :
//! session cote serveur (cle "locale") > entete HTTP Accept-Language > FR.

use std::str::FromStr;

use axum::async_trait;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use tower_sessions::Session;

use super::Locale;

/// Cle de stockage de la locale en session.
const SESSION_KEY: &str = "locale";

/// Resout la locale a partir de l'entete `Accept-Language`.
///
/// Les langues sont triees par qualite par la crate `accept-language`. On
/// retient la premiere dont le tag est supporte, sinon on retombe sur FR.
pub fn resolve_from_accept_language(header: Option<&str>) -> Locale {
    let Some(raw) = header else {
        return Locale::default();
    };
    accept_language::parse(raw)
        .iter()
        .find_map(|tag| Locale::from_str(tag).ok())
        .unwrap_or_else(Locale::default)
}

/// Extracteur de la locale resolue pour la requete courante.
///
/// Ne peut jamais echouer : si la session n'est pas disponible, on retombe sur
/// l'entete `Accept-Language`, puis sur `Locale::Fr`.
pub struct LocaleExt(pub Locale);

#[async_trait]
impl<S> FromRequestParts<S> for LocaleExt
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // 1. Session cote serveur si disponible.
        if let Ok(session) = Session::from_request_parts(parts, state).await {
            if let Ok(Some(locale)) = session.get::<Locale>(SESSION_KEY).await {
                return Ok(LocaleExt(locale));
            }
        }

        // 2. Entete Accept-Language, sinon 3. defaut FR.
        let header = parts
            .headers
            .get(axum::http::header::ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok());
        Ok(LocaleExt(resolve_from_accept_language(header)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_from_accept_language_table() {
        let cases: &[(Option<&str>, Locale)] = &[
            (Some("fr-FR,fr;q=0.9,en;q=0.8"), Locale::Fr),
            (Some("en-US,en;q=0.9,fr;q=0.5"), Locale::En),
            (Some("de,nl;q=0.8"), Locale::Fr),
            (Some(""), Locale::Fr),
            (None, Locale::Fr),
        ];
        for (header, expected) in cases {
            assert_eq!(
                resolve_from_accept_language(*header),
                *expected,
                "entete inattendu : {header:?}"
            );
        }
    }
}

// ----- T-03-06 : tests d'integration de l'extracteur LocaleExt (AC #30). -----
//
// On exerce le VRAI chemin de l'extracteur : un Router de test porte le meme
// SessionManagerLayer (tower-sessions 0.12, MemoryStore) que la production, deux
// handlers reels (un en ecriture pour poser la locale en session, un en lecture
// qui renvoie la locale resolue par LocaleExt), et on tape des requetes HTTP
// completes via tower::ServiceExt::oneshot. Aucun mock de l'extracteur.
//
// Ordre de resolution verifie (AC #30) :
//   session cote serveur > entete Accept-Language > Locale::Fr (defaut).
#[cfg(test)]
mod integration {
    use super::*;
    use axum::body::Body;
    use axum::extract::State;
    use axum::http::{header, Request, StatusCode};
    use axum::routing::get;
    use axum::Router;
    use tower::ServiceExt;
    use tower_sessions::{MemoryStore, Session, SessionManagerLayer};

    // Handler de lecture : renvoie en clair la locale resolue par l'extracteur
    // ("fr" ou "en"). C'est le chemin de production de LocaleExt.
    async fn lire_locale(LocaleExt(locale): LocaleExt) -> String {
        locale.as_str().to_string()
    }

    // Handler d'ecriture : pose la locale recue en parametre d'etat dans la
    // session, comme le ferait une route de bascule de langue. La reponse porte le
    // cookie de session (set-cookie) qu'on rejouera sur la requete suivante.
    async fn ecrire_locale(State(locale): State<Locale>, session: Session) -> StatusCode {
        session
            .insert(SESSION_KEY, locale)
            .await
            .expect("ecriture de la locale en session");
        StatusCode::NO_CONTENT
    }

    // Router de test : le layer de session est partage par les deux routes, comme
    // en production. L'etat (la locale a ecrire) est injecte par le test.
    fn router_de_test(locale_a_ecrire: Locale) -> Router {
        let session_layer = SessionManagerLayer::new(MemoryStore::default()).with_secure(false);
        Router::new()
            .route("/read", get(lire_locale))
            .route("/write", get(ecrire_locale))
            .layer(session_layer)
            .with_state(locale_a_ecrire)
    }

    // Lit le corps complet d'une reponse en String (axum 0.7 : to_bytes exige une
    // borne explicite).
    async fn corps_str(response: axum::response::Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("lecture du corps de la reponse");
        String::from_utf8(bytes.to_vec()).expect("le corps doit etre de l'UTF-8 valide")
    }

    // Pose `locale` en session via le handler d'ecriture et renvoie la valeur du
    // cookie de session (entete Cookie a rejouer), pour exercer ensuite le vrai
    // chemin session de l'extracteur.
    async fn ouvrir_session_avec_locale(app: &Router, locale: Locale) -> String {
        let req = Request::builder()
            .uri("/write")
            .body(Body::empty())
            .expect("construction de la requete d'ecriture");
        // On clone le router : oneshot consomme le service.
        let response = app
            .clone()
            .oneshot(req)
            .await
            .expect("appel du handler d'ecriture");
        assert_eq!(
            response.status(),
            StatusCode::NO_CONTENT,
            "le handler d'ecriture doit reussir (locale {locale})"
        );
        let set_cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .expect("le layer de session doit emettre un cookie set-cookie")
            .to_str()
            .expect("le cookie de session doit etre une chaine ASCII");
        // L'entete Cookie de la requete suivante ne reprend que la paire nom=valeur
        // (avant le premier point-virgule des attributs Path, HttpOnly, ...).
        set_cookie
            .split(';')
            .next()
            .expect("le set-cookie doit contenir une paire nom=valeur")
            .to_string()
    }

    // CAS 1 (AC #30) : session locale=en, sans entete Accept-Language -> En.
    #[tokio::test]
    async fn session_en_sans_header_donne_en() {
        let app = router_de_test(Locale::En);
        let cookie = ouvrir_session_avec_locale(&app, Locale::En).await;

        let req = Request::builder()
            .uri("/read")
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .expect("construction de la requete de lecture");
        let response = app.oneshot(req).await.expect("appel du handler de lecture");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            corps_str(response).await,
            "en",
            "une session locale=en sans header doit resoudre en En"
        );
    }

    // CAS 2 (AC #30) : pas de session, entete Accept-Language en-US -> En.
    #[tokio::test]
    async fn pas_de_session_header_en_donne_en() {
        let app = router_de_test(Locale::Fr);

        let req = Request::builder()
            .uri("/read")
            .header(header::ACCEPT_LANGUAGE, "en-US,en;q=0.9")
            .body(Body::empty())
            .expect("construction de la requete de lecture");
        let response = app.oneshot(req).await.expect("appel du handler de lecture");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            corps_str(response).await,
            "en",
            "sans session, l'entete Accept-Language en doit resoudre en En"
        );
    }

    // CAS 3 (AC #30) : pas de session, pas d'entete -> Fr (defaut).
    #[tokio::test]
    async fn pas_de_session_pas_de_header_donne_fr() {
        let app = router_de_test(Locale::Fr);

        let req = Request::builder()
            .uri("/read")
            .body(Body::empty())
            .expect("construction de la requete de lecture");
        let response = app.oneshot(req).await.expect("appel du handler de lecture");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            corps_str(response).await,
            "fr",
            "sans session ni header, on retombe sur Fr (defaut)"
        );
    }

    // CAS 4 (AC #30) : session locale=fr ET entete Accept-Language en -> Fr.
    // La session prime sur le header : c'est le coeur de l'ordre de resolution.
    #[tokio::test]
    async fn session_fr_prime_sur_header_en() {
        let app = router_de_test(Locale::Fr);
        let cookie = ouvrir_session_avec_locale(&app, Locale::Fr).await;

        let req = Request::builder()
            .uri("/read")
            .header(header::COOKIE, cookie)
            .header(header::ACCEPT_LANGUAGE, "en-US,en;q=0.9")
            .body(Body::empty())
            .expect("construction de la requete de lecture");
        let response = app.oneshot(req).await.expect("appel du handler de lecture");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            corps_str(response).await,
            "fr",
            "la session locale=fr doit primer sur l'entete Accept-Language en"
        );
    }
}
