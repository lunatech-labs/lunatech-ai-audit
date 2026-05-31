//! Création d'un audit + lancement de l'enrichissement parallèle.
//!
//! POST /audit  body: { siren_or_name: "..." }
//! - Identifie l'entreprise via API Recherche d'Entreprises ou Sirene.
//! - Lance en parallèle (tokio::join!) les appels INSEE, France Travail, GitHub, BODACC, scraping.
//! - Persiste l'audit en SQLite et redirige vers /audit/:id/step/1.

use crate::enrichment;
use crate::enrichment::input::QueryKind;
use crate::enrichment::recherche_entreprises::{self, EntityChoice};
use crate::i18n::{Catalog, DisambiguationStrings, Locale};
use crate::models::Company;
use crate::{
    error::{AppError, AppResult},
    AppState,
};
use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Redirect, Response};
use axum::Form;
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct StartForm {
    pub siren_or_name: String,
}

/// Page de selection d'entite (rendu epingle FR).
///
/// Porte le terme recherche, les entites candidates, les indicateurs de
/// troncature/total, la marque (`company_name`, `primary_color`) et une
/// reference statique vers les libelles i18n FR (`labels`). Le rendu reste FR
/// (coherent avec specs 02 et 03).
#[derive(Template)]
#[template(path = "select_entity.html")]
struct SelectEntityTemplate {
    company_name: String,
    primary_color: String,
    q: String,
    entities: Vec<EntityChoice>,
    truncated: bool,
    labels: &'static DisambiguationStrings,
}

/// Parametres de la page de selection d'entite : le terme recherche par nom.
#[derive(Deserialize)]
pub struct SelectEntityQuery {
    pub q: String,
}

/// Formulaire de selection d'une entite : le SIREN choisi et le nombre
/// d'etablissements ouverts de cette entite (champs caches de chaque carte).
#[derive(Deserialize)]
pub struct SelectEntityForm {
    pub siren: String,
    pub open_establishments: Option<u32>,
}

pub async fn start_audit(
    State(state): State<AppState>,
    Form(form): Form<StartForm>,
) -> AppResult<Redirect> {
    let query = form.siren_or_name.trim();
    if query.is_empty() {
        return Err(AppError::BadRequest(
            "Indiquez un SIREN ou un nom d'entreprise".into(),
        ));
    }

    // 1. Identifier l'entreprise.
    let company =
        enrichment::recherche_entreprises::find(&state.http, &state.config, query).await?;

    // 2. Enrichir et persister, puis rediriger vers le questionnaire.
    let id = create_audit(&state, company).await?;
    Ok(Redirect::to(&format!("/audit/{}/step/1", id)))
}

/// `GET /audit/select-entity?q=<terme>` : page de selection d'entite (AC 4, 5, 6).
///
/// Recherche les entites candidates par nom via l'API Recherche d'Entreprises et
/// rend la page de selection (rendu epingle FR). Une liste vide n'est PAS une
/// erreur : on rend la page (200) avec le message d'absence de resultat (defensif,
/// le dispatch amont evite normalement ce cas). Une indisponibilite de la source
/// se propage en 503 standard via `?`.
pub async fn show_select_entity(
    State(state): State<AppState>,
    Query(params): Query<SelectEntityQuery>,
) -> AppResult<Response> {
    let search =
        recherche_entreprises::search_entities(&state.http, &state.config, &params.q).await?;

    let labels = &Catalog::global().get(Locale::Fr).disambiguation;
    Ok(SelectEntityTemplate {
        company_name: state.config.company_name.clone(),
        primary_color: state.config.company_primary_color.clone(),
        q: params.q,
        entities: search.entities,
        truncated: search.truncated,
        labels,
    }
    .into_response())
}

/// `POST /audit/select-entity` : traite l'entite choisie (AC 7, 8, 11).
///
/// Si l'entite a plus d'un etablissement ouvert, on redirige (303) vers la page
/// de selection d'etablissement sans rien resoudre ni creer (le SIREN est
/// purement numerique, donc URL-safe). Sinon (0 ou 1 etablissement), on resout
/// l'entite par son SIREN, on cree l'audit et on redirige (303) vers le
/// questionnaire. Pour un mono-etablissement, le siege reste l'adresse de
/// contexte par defaut deja portee par `company.address`.
pub async fn submit_select_entity(
    State(state): State<AppState>,
    Form(form): Form<SelectEntityForm>,
) -> AppResult<Response> {
    if form.open_establishments.is_some_and(|n| n > 1) {
        return Ok((
            StatusCode::SEE_OTHER,
            [(
                header::LOCATION,
                format!("/audit/select-establishment?siren={}", form.siren),
            )],
        )
            .into_response());
    }

    let company = recherche_entreprises::resolve_one(
        &state.http,
        &state.config,
        &QueryKind::Siren(form.siren),
    )
    .await?;
    let id = create_audit(&state, company).await?;
    Ok(Redirect::to(&format!("/audit/{}/step/1", id)).into_response())
}

/// Enrichit une entreprise déjà identifiée et persiste l'audit, renvoyant son id.
///
/// Lance en parallèle les appels d'enrichissement (INSEE, France Travail, GitHub,
/// BODACC, scraping) en dégradation gracieuse (on continue si une source échoue,
/// `null` dans le blob), puis insère la ligne `assessment`. Extraite de
/// `start_audit` pour être réutilisée par tous les chemins d'identification
/// (SIREN/SIRET direct, entité choisie, établissement choisi) sans dupliquer la
/// logique et sans changer le comportement du chemin existant.
async fn create_audit(state: &AppState, company: Company) -> AppResult<Uuid> {
    // Enrichissements en parallèle (graceful degradation : on continue si une source échoue).
    let (sirene, france_travail, github, bodacc, website) = tokio::join!(
        enrichment::insee_sirene::lookup(&state.http, &state.config, &company.siren),
        enrichment::france_travail::offers_for(
            &state.http,
            &state.config,
            &state.token_cache,
            &company.name,
            &company.siren
        ),
        enrichment::github::lookup_org(&state.http, &state.config, &company.name),
        enrichment::bodacc::recent_for(&state.http, &state.config, &company.siren),
        enrichment::website_scraper::scrape(&state.http, company.website.as_deref()),
    );

    let id = Uuid::new_v4();
    let enrichment_blob = serde_json::json!({
        "company": company,
        "sirene": sirene.ok(),
        "france_travail": france_travail.ok(),
        "github": github.ok(),
        "bodacc": bodacc.ok(),
        "website": website.ok(),
    });

    sqlx::query(
        "INSERT INTO assessment (id, siren, company_name, naf_code, size_bucket, created_at, enrichment) \
         VALUES (?, ?, ?, ?, ?, datetime('now'), ?)"
    )
    .bind(id.to_string())
    .bind(&company.siren)
    .bind(&company.name)
    .bind(&company.naf_code)
    .bind(&company.size_bucket)
    .bind(enrichment_blob.to_string())
    .execute(&state.db)
    .await?;

    Ok(id)
}

// Tests d'integration de la page de selection d'entite via le router reel
// (`crate::routes::router`, `tower::ServiceExt::oneshot`, aucun bind de socket).
// Le serveur wiremock sert `/search` ; les autres sources d'enrichissement ont
// une base vide (echec immediat, degradation gracieuse) pour la branche POST.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use axum::body::Body;
    use axum::http::{header, Request};
    use axum::Router;
    use std::sync::Arc;
    use tower::ServiceExt;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Monte un `AppState` de test (SQLite memoire migree, provider email stub)
    /// pointant la base Recherche d'Entreprises sur le MockServer, et renvoie
    /// l'etat et le `Router` de production.
    async fn monter(server: &MockServer) -> (AppState, Router) {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture SQLite memoire");
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .expect("migrations");

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();

        let state = AppState {
            config,
            db,
            http: reqwest::Client::new(),
            token_cache: Arc::new(tokio::sync::RwLock::new(None)),
            email: Arc::new(crate::email::StubProvider::new()),
        };
        let router = crate::routes::router(state.clone());
        (state, router)
    }

    /// Sert une reponse 200 portant le corps JSON fourni sur `/search`.
    async fn mount_search(server: &MockServer, body: serde_json::Value) {
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(server)
            .await;
    }

    /// Joue une requete au travers du router reel (clone, `oneshot` consomme).
    async fn appel(router: &Router, req: Request<Body>) -> Response {
        router.clone().oneshot(req).await.expect("appel du router")
    }

    async fn get(router: &Router, uri: &str) -> Response {
        appel(
            router,
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("requete GET"),
        )
        .await
    }

    async fn post_form(router: &Router, uri: &str, body: &str) -> Response {
        appel(
            router,
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body.to_string()))
                .expect("requete POST"),
        )
        .await
    }

    async fn corps_str(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("lecture du corps");
        String::from_utf8(bytes.to_vec()).expect("corps UTF-8")
    }

    /// Reponse a deux entites Carrefour, total egal au nombre renvoye (non tronque).
    fn deux_entites() -> serde_json::Value {
        serde_json::json!({
            "total_results": 2,
            "results": [
                {
                    "siren": "503932568",
                    "nom_complet": "CARREFOUR",
                    "activite_principale": "68.32A",
                    "etat_administratif": "A",
                    "nombre_etablissements_ouverts": 1,
                    "siege": { "siret": "50393256800010", "adresse": "1 AVENUE DES ECOLES 06110 LE CANNET", "est_siege": true }
                },
                {
                    "siren": "510761505",
                    "nom_complet": "CARREFOUR PROXIMITE FRANCE",
                    "activite_principale": "47.11D",
                    "etat_administratif": "A",
                    "nombre_etablissements_ouverts": 1,
                    "siege": { "siret": "51076150500013", "adresse": "ROUTE DE PARIS 91300 MASSY", "est_siege": true }
                }
            ]
        })
    }

    #[tokio::test]
    async fn get_select_entity_liste_les_entites_et_le_bouton() {
        let server = MockServer::start().await;
        mount_search(&server, deux_entites()).await;
        let (_state, router) = monter(&server).await;

        let res = get(&router, "/audit/select-entity?q=carrefour").await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        assert!(html.contains("CARREFOUR"));
        assert!(html.contains("CARREFOUR PROXIMITE FRANCE"));
        // Libelle du bouton (FR epingle).
        assert!(html.contains("Continuer"));
    }

    #[tokio::test]
    async fn get_select_entity_zero_resultat_rend_le_message_d_absence() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({ "results": [], "total_results": 0 }),
        )
        .await;
        let (_state, router) = monter(&server).await;

        let res = get(&router, "/audit/select-entity?q=zzzzzz").await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        assert!(html.contains("Aucune entreprise trouvée"));
    }

    #[tokio::test]
    async fn get_select_entity_tronque_affiche_l_invite_a_affiner() {
        let server = MockServer::start().await;
        // total_results > nombre d'entites renvoyees : tronque.
        let mut body = deux_entites();
        body["total_results"] = serde_json::json!(10000);
        mount_search(&server, body).await;
        let (_state, router) = monter(&server).await;

        let res = get(&router, "/audit/select-entity?q=carrefour").await;
        let html = corps_str(res).await;
        // Le message d'invite a affiner est present (sous-chaine sans apostrophe
        // pour ignorer l'echappement HTML d'Askama).
        assert!(html.contains("autres résultats existent"));
    }

    #[tokio::test]
    async fn post_select_entity_multi_etablissements_redirige_sans_creer_d_audit() {
        let server = MockServer::start().await;
        // Pas de mock /search necessaire : on ne resout rien dans cette branche.
        let (state, router) = monter(&server).await;

        let res = post_form(
            &router,
            "/audit/select-entity",
            "siren=552100554&open_establishments=3",
        )
        .await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            res.headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok()),
            Some("/audit/select-establishment?siren=552100554")
        );

        // Aucun audit ne doit avoir ete cree pour ce siren (la migration de demo
        // seede d'autres lignes, on filtre donc sur le siren teste).
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment WHERE siren = ?")
            .bind("552100554")
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment");
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn post_select_entity_mono_etablissement_cree_l_audit() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "552100554",
                    "nom_complet": "ENTREPRISE TEST",
                    "activite_principale": "62.01Z",
                    "etat_administratif": "A",
                    "siege": { "siret": "55210055400024", "adresse": "1 RUE DE TEST 75001 PARIS", "est_siege": true }
                }]
            }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let res = post_form(
            &router,
            "/audit/select-entity",
            "siren=552100554&open_establishments=1",
        )
        .await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let location = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location");
        assert!(location.starts_with("/audit/"));
        assert!(location.ends_with("/step/1"));

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment WHERE siren = ?")
            .bind("552100554")
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment");
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn post_select_entity_sans_open_establishments_cree_l_audit() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "552100554",
                    "nom_complet": "ENTREPRISE TEST",
                    "activite_principale": "62.01Z",
                    "etat_administratif": "A",
                    "siege": { "siret": "55210055400024", "adresse": "1 RUE DE TEST 75001 PARIS", "est_siege": true }
                }]
            }),
        )
        .await;
        let (state, router) = monter(&server).await;

        // open_establishments absent : traite comme <= 1, donc creation.
        let res = post_form(&router, "/audit/select-entity", "siren=552100554").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment WHERE siren = ?")
            .bind("552100554")
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment");
        assert_eq!(count, 1);
    }
}
