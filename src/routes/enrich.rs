//! Création d'un audit + lancement de l'enrichissement parallèle.
//!
//! POST /audit  body: { siren_or_name: "..." }
//! - Classe la saisie (SIREN, SIRET ou nom) via `enrichment::input::classify`.
//! - SIRET : resolution directe de l'etablissement vise puis creation de l'audit.
//! - SIREN : recherche d'entites, puis selon le nombre d'etablissements ouverts
//!   on bascule sur la page de selection d'etablissement ou on cree l'audit.
//! - Nom : recherche d'entites, puis 0 ou plusieurs resultats renvoient vers la
//!   page de selection d'entite (PRG, sans creer d'audit) et un resultat unique
//!   enchaine directement.
//! - La creation d'un audit lance en parallèle (tokio::join!) les appels INSEE,
//!   France Travail, GitHub, BODACC et le scraping, persiste l'audit en SQLite et
//!   redirige vers /audit/:id/step/1.

use crate::enrichment;
use crate::enrichment::input::QueryKind;
use crate::enrichment::recherche_entreprises::{self, EntityChoice, EstablishmentChoice};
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
/// Porte le terme recherche, les entites candidates, l'indicateur de troncature,
/// la marque (`company_name`, `primary_color`) et une reference statique vers
/// les libelles i18n FR (`labels`). Le rendu reste FR (coherent avec specs 02
/// et 03).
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

/// `POST /audit` : point d'entree du parcours, aiguille selon la nature de la
/// saisie (AC 1, 2, 3, 5, 6, 7).
///
/// La saisie est classee par `enrichment::input::classify` :
/// - `Siret` : l'etablissement est specifie, on resout directement et on cree
///   l'audit (303 vers le questionnaire), sans aucun choix a faire.
/// - `Siren` : on recherche les entites ; une liste vide est une erreur claire
///   (numero invalide), sinon la premiere entite est poursuivie via
///   `proceed_with_entity`.
/// - `Name` : on recherche les entites ; 0 ou plusieurs resultats redirigent
///   (303, PRG) vers la page de selection d'entite SANS creer d'audit (AC 7),
///   un resultat unique enchaine via `proceed_with_entity`.
///
/// Le type de retour est `Response` car les branches melangent redirections et
/// reponses construites (`Redirect` et `(StatusCode, headers)` implementent
/// `IntoResponse`).
pub async fn start_audit(
    State(state): State<AppState>,
    Form(form): Form<StartForm>,
) -> AppResult<Response> {
    let query = form.siren_or_name.trim();
    if query.is_empty() {
        return Err(AppError::BadRequest(
            "Indiquez un SIREN ou un nom d'entreprise".into(),
        ));
    }

    match enrichment::input::classify(query) {
        // SIRET : l'etablissement est specifie par le numero, pas de choix.
        QueryKind::Siret(s) => {
            let company = recherche_entreprises::resolve_one(
                &state.http,
                &state.config,
                &QueryKind::Siret(s),
            )
            .await?;
            let id = create_audit(&state, company).await?;
            Ok(Redirect::to(&format!("/audit/{}/step/1", id)).into_response())
        }
        // SIREN : on resout via la recherche d'entites pour connaitre le nombre
        // d'etablissements ouverts, puis on poursuit avec la premiere entite.
        QueryKind::Siren(s) => {
            let search =
                recherche_entreprises::search_entities(&state.http, &state.config, &s).await?;
            let entity = search.entities.first().ok_or_else(|| {
                AppError::BadRequest(
                    "Aucune entreprise trouvee pour ce SIREN, verifiez le numero".into(),
                )
            })?;
            proceed_with_entity(&state, entity).await
        }
        // Nom : 0 ou plusieurs resultats passent par la page de selection (PRG,
        // sans creer d'audit) ; un resultat unique enchaine directement.
        QueryKind::Name(name) => {
            let search =
                recherche_entreprises::search_entities(&state.http, &state.config, &name).await?;
            match search.entities.len() {
                1 => proceed_with_entity(&state, &search.entities[0]).await,
                // 0 (la page affichera l'absence de resultat, AC 7) ou plusieurs
                // (page de selection) : redirection PRG vers select-entity.
                _ => Ok(redirect_to_select_entity(&name)),
            }
        }
    }
}

/// Construit la redirection 303 (PRG) vers la page de selection d'entite pour le
/// terme `name`, URL-encode (le nom peut contenir espaces et accents).
fn redirect_to_select_entity(name: &str) -> Response {
    (
        StatusCode::SEE_OTHER,
        [(
            header::LOCATION,
            format!("/audit/select-entity?q={}", urlencoding::encode(name)),
        )],
    )
        .into_response()
}

/// Poursuit le flux pour une entite deja identifiee : si elle a plus d'un
/// etablissement ouvert, redirige vers la page de selection d'etablissement ;
/// sinon resout l'entite par son SIREN, cree l'audit et redirige vers le
/// questionnaire (le siege reste l'adresse de contexte par defaut).
async fn proceed_with_entity(state: &AppState, entity: &EntityChoice) -> AppResult<Response> {
    // Le SIREN vient de l'API (toujours 9 chiffres) et alimente le header
    // Location sans encodage. On verrouille l'invariant "purement numerique" a
    // cout nul : un SIREN non numerique signalerait une anomalie de la source.
    debug_assert!(
        entity.siren.bytes().all(|b| b.is_ascii_digit()),
        "SIREN non numerique recu de l'API : {}",
        entity.siren
    );
    if entity.open_establishments.is_some_and(|n| n > 1) {
        // SIREN purement numerique, donc URL-safe : pas d'encodage.
        return Ok((
            StatusCode::SEE_OTHER,
            [(
                header::LOCATION,
                format!("/audit/select-establishment?siren={}", entity.siren),
            )],
        )
            .into_response());
    }

    let company = recherche_entreprises::resolve_one(
        &state.http,
        &state.config,
        &QueryKind::Siren(entity.siren.clone()),
    )
    .await?;
    let id = create_audit(state, company).await?;
    Ok(Redirect::to(&format!("/audit/{}/step/1", id)).into_response())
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

/// Page de selection d'etablissement (rendu epingle FR).
///
/// Porte la marque (`company_name`, `primary_color`), la liste des
/// etablissements selectionnables, un drapeau `degraded` (vrai quand seul le
/// siege est enumerable alors que l'entite a plusieurs etablissements ouverts)
/// et une reference statique vers les libelles i18n FR (`labels`). Le rendu
/// reste FR (coherent avec specs 02 et 03).
#[derive(Template)]
#[template(path = "select_establishment.html")]
struct SelectEstablishmentTemplate {
    company_name: String,
    primary_color: String,
    establishments: Vec<EstablishmentChoice>,
    degraded: bool,
    labels: &'static DisambiguationStrings,
}

/// Parametres de la page de selection d'etablissement : le SIREN de l'entite
/// choisie en amont (purement numerique, donc URL-safe).
#[derive(Deserialize)]
pub struct SelectEstablishmentQuery {
    pub siren: String,
}

/// Formulaire de selection d'un etablissement : le SIRET de l'etablissement
/// choisi (poste par la carte selectionnee).
#[derive(Deserialize)]
pub struct SelectEstablishmentForm {
    pub siret: String,
}

/// `GET /audit/select-establishment?siren=<siren>` : page de selection
/// d'etablissement (AC 9, 10, 11, 14).
///
/// Resout d'abord l'entite par son SIREN pour recuperer son nom (necessaire a
/// la recherche des etablissements) et une `Company` de repli, puis liste les
/// etablissements selectionnables. En degradation extreme (aucun etablissement
/// enumerable, meme pas le siege), on cree directement l'audit avec la `Company`
/// de repli et on redirige (303) vers le questionnaire : pas de page a afficher.
/// Sinon on rend la page (200). Le drapeau `degraded` signale le cas ou seul le
/// siege ressort alors que l'entite compte plusieurs etablissements ouverts.
/// Une indisponibilite de la source se propage en 503 via `?`.
pub async fn show_select_establishment(
    State(state): State<AppState>,
    Query(query): Query<SelectEstablishmentQuery>,
) -> AppResult<Response> {
    let company = recherche_entreprises::resolve_one(
        &state.http,
        &state.config,
        &QueryKind::Siren(query.siren.clone()),
    )
    .await?;

    let establishments = recherche_entreprises::search_establishments(
        &state.http,
        &state.config,
        &query.siren,
        &company.name,
    )
    .await?;

    // Degradation extreme : meme le siege manque. On cree l'audit directement
    // avec la Company telle quelle et on file au questionnaire (pas de page).
    if establishments.is_empty() {
        let id = create_audit(&state, company).await?;
        return Ok(Redirect::to(&format!("/audit/{}/step/1", id)).into_response());
    }

    // Un seul etablissement ressort (le siege seul, matching vide ou tous
    // fermes) alors qu'on arrive ici parce que l'entite a plusieurs
    // etablissements ouverts : on affiche la mention de degradation.
    let degraded = establishments.len() == 1;
    let labels = &Catalog::global().get(Locale::Fr).disambiguation;
    Ok(SelectEstablishmentTemplate {
        company_name: state.config.company_name.clone(),
        primary_color: state.config.company_primary_color.clone(),
        establishments,
        degraded,
        labels,
    }
    .into_response())
}

/// `POST /audit/select-establishment` : traite l'etablissement choisi (AC 9, 14).
///
/// Resout le SIRET retenu en `Company` deja contextualisee (resolve_one pose
/// `context_siret`, `context_is_siege` et l'adresse de l'etablissement), cree
/// l'audit et redirige (303) vers le questionnaire. Les erreurs se propagent en
/// 503/BadRequest standard via `?`.
pub async fn submit_select_establishment(
    State(state): State<AppState>,
    Form(form): Form<SelectEstablishmentForm>,
) -> AppResult<Response> {
    let company = recherche_entreprises::resolve_one(
        &state.http,
        &state.config,
        &QueryKind::Siret(form.siret),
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
    use wiremock::matchers::{method, path, query_param};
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

    // -----------------------------------------------------------------------
    // Page de selection d'etablissement (T-12-12).
    // -----------------------------------------------------------------------

    /// Entite avec son siege et deux etablissements secondaires actifs. Une
    /// reponse unique riche : `resolve_one(siren)` y trouve l'entite par son
    /// premier resultat ; `search_establishments` y trouve l'entite par son
    /// siren et exploite siege + matching.
    fn entite_avec_etablissements() -> serde_json::Value {
        serde_json::json!({
            "total_results": 1,
            "results": [{
                "siren": "356000000",
                "nom_complet": "LA POSTE",
                "activite_principale": "53.10Z",
                "etat_administratif": "A",
                "nombre_etablissements_ouverts": 3,
                "siege": {
                    "siret": "35600000000048",
                    "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                    "code_postal": "75015",
                    "libelle_commune": "PARIS",
                    "est_siege": true,
                    "etat_administratif": "A"
                },
                "matching_etablissements": [
                    {
                        "siret": "35600000024221",
                        "adresse": "12 RUE DU PORT 72300 SABLE-SUR-SARTHE",
                        "code_postal": "72300",
                        "libelle_commune": "SABLE-SUR-SARTHE",
                        "est_siege": false,
                        "etat_administratif": "A"
                    },
                    {
                        "siret": "35600000024230",
                        "adresse": "3 PLACE DE LA GARE 72120 SAINT-CALAIS",
                        "code_postal": "72120",
                        "libelle_commune": "SAINT-CALAIS",
                        "est_siege": false,
                        "etat_administratif": "A"
                    }
                ]
            }]
        })
    }

    #[tokio::test]
    async fn get_select_establishment_liste_les_etablissements_et_le_siege() {
        let server = MockServer::start().await;
        mount_search(&server, entite_avec_etablissements()).await;
        let (_state, router) = monter(&server).await;

        let res = get(&router, "/audit/select-establishment?siren=356000000").await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        // Les trois SIRET sont listes.
        assert!(html.contains("35600000000048"));
        assert!(html.contains("35600000024221"));
        assert!(html.contains("35600000024230"));
        // Les adresses sont presentes.
        assert!(html.contains("SABLE-SUR-SARTHE"));
        // Badge siege (libelle FR epingle).
        assert!(html.contains("Siège"));
        // Bouton de soumission (FR epingle).
        assert!(html.contains("Continuer"));
    }

    #[tokio::test]
    async fn get_select_establishment_siege_seul_affiche_la_degradation() {
        let server = MockServer::start().await;
        // L'entite a plusieurs etablissements ouverts declares, mais le seul
        // etablissement remonte par le matching est FERME ("C"). Apres filtrage
        // des fermes, seul le siege ressort : cas de degradation.
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "etat_administratif": "A",
                    "nombre_etablissements_ouverts": 4,
                    "siege": {
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "code_postal": "75015",
                        "libelle_commune": "PARIS",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        { "siret": "35600000099999", "adresse": "AGENCE FERMEE", "est_siege": false, "etat_administratif": "C" }
                    ]
                }]
            }),
        )
        .await;
        let (_state, router) = monter(&server).await;

        let res = get(&router, "/audit/select-establishment?siren=356000000").await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        // Le siege reste propose.
        assert!(html.contains("35600000000048"));
        // L'etablissement ferme est exclu : son SIRET ne doit PAS apparaitre
        // (contraste negatif, confirme que la degradation ne liste que le siege).
        assert!(!html.contains("35600000099999"));
        // La mention de degradation est presente (sous-chaine sans apostrophe
        // pour ignorer l'echappement HTML d'Askama).
        assert!(html.contains("Seul le siège est disponible"));
    }

    #[tokio::test]
    async fn get_select_establishment_aucun_etablissement_cree_l_audit_directement() {
        let server = MockServer::start().await;
        // Le siege est sans SIRET : aucun etablissement enumerable. resolve_one
        // (premier resultat) reussit, search_establishments retombe a vide.
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "etat_administratif": "A",
                    "siege": {
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "est_siege": true,
                        "etat_administratif": "A"
                    }
                }]
            }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let res = get(&router, "/audit/select-establishment?siren=356000000").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let location = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location");
        assert!(location.starts_with("/audit/"));
        assert!(location.ends_with("/step/1"));

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment WHERE siren = ?")
            .bind("356000000")
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment");
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn post_select_establishment_cree_l_audit_et_pose_le_contexte_siret() {
        let server = MockServer::start().await;
        mount_search(&server, entite_avec_etablissements()).await;
        let (state, router) = monter(&server).await;

        let res = post_form(
            &router,
            "/audit/select-establishment",
            "siret=35600000024221",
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

        // Une ligne assessment est creee et son blob enrichment porte le SIRET
        // choisi (context_siret pose par resolve_one(Siret)).
        let blob: String = sqlx::query_scalar("SELECT enrichment FROM assessment WHERE siren = ?")
            .bind("356000000")
            .fetch_one(&state.db)
            .await
            .expect("lecture enrichment");
        assert!(blob.contains("35600000024221"));
    }

    #[tokio::test]
    async fn post_select_establishment_siret_inconnu_donne_bad_request() {
        let server = MockServer::start().await;
        // 0 resultat : resolve_one(Siret) renvoie BadRequest.
        mount_search(
            &server,
            serde_json::json!({ "results": [], "total_results": 0 }),
        )
        .await;
        let (_state, router) = monter(&server).await;

        let res = post_form(
            &router,
            "/audit/select-establishment",
            "siret=00000000000000",
        )
        .await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    // -----------------------------------------------------------------------
    // Dispatch de start_audit selon la nature de la saisie (T-12-09).
    // POST /audit au travers du router reel + wiremock sur /search.
    // -----------------------------------------------------------------------

    /// Compte les lignes assessment pour un SIREN donne (la migration de demo
    /// seede d'autres lignes, on filtre donc sur le siren teste).
    async fn count_assessments(state: &AppState, siren: &str) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM assessment WHERE siren = ?")
            .bind(siren)
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment")
    }

    /// Reponse a une entite mono-etablissement (open_establishments = 1).
    fn entite_mono(siren: &str) -> serde_json::Value {
        serde_json::json!({
            "total_results": 1,
            "results": [{
                "siren": siren,
                "nom_complet": "ENTREPRISE TEST",
                "activite_principale": "62.01Z",
                "nombre_etablissements_ouverts": 1,
                "siege": { "siret": format!("{}00024", siren), "adresse": "1 RUE DE TEST 75001 PARIS", "est_siege": true }
            }]
        })
    }

    #[tokio::test]
    async fn start_audit_siren_mono_etablissement_cree_l_audit() {
        let server = MockServer::start().await;
        mount_search(&server, entite_mono("552100554")).await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=552100554").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let location = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location");
        assert!(location.starts_with("/audit/"));
        assert!(location.ends_with("/step/1"));

        assert_eq!(count_assessments(&state, "552100554").await, 1);
    }

    #[tokio::test]
    async fn start_audit_siren_multi_etablissements_redirige_sans_creer_d_audit() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "nombre_etablissements_ouverts": 5,
                    "siege": { "siret": "35600000000048", "adresse": "9 RUE 75015 PARIS", "est_siege": true }
                }]
            }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=356000000").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            res.headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok()),
            Some("/audit/select-establishment?siren=356000000")
        );

        // Aucun audit cree a ce stade : le choix d'etablissement reste a faire.
        assert_eq!(count_assessments(&state, "356000000").await, 0);
    }

    #[tokio::test]
    async fn start_audit_siren_open_deux_redirige_vers_etablissement() {
        // Borne exacte de proceed_with_entity : open_establishments == 2 (> 1)
        // doit basculer sur la page de selection d'etablissement, pas creer l'audit.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "nombre_etablissements_ouverts": 2,
                    "siege": { "siret": "35600000000048", "adresse": "9 RUE 75015 PARIS", "est_siege": true }
                }]
            }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=356000000").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            res.headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok()),
            Some("/audit/select-establishment?siren=356000000")
        );
        assert_eq!(count_assessments(&state, "356000000").await, 0);
    }

    #[tokio::test]
    async fn start_audit_siret_cree_l_audit_avec_le_contexte_siret() {
        let server = MockServer::start().await;
        // Le SIRET vise est un etablissement secondaire (matching_etablissements).
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "siege": { "siret": "35600000000048", "adresse": "9 RUE 75015 PARIS", "est_siege": true },
                    "matching_etablissements": [{
                        "siret": "35600000024221",
                        "adresse": "12 RUE DU PORT 72300 SABLE-SUR-SARTHE",
                        "est_siege": false,
                        "etat_administratif": "A"
                    }]
                }]
            }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=35600000024221").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let location = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location");
        assert!(location.starts_with("/audit/"));
        assert!(location.ends_with("/step/1"));

        // Le blob enrichment porte le SIRET de contexte (resolve_one(Siret)).
        let blob: String = sqlx::query_scalar("SELECT enrichment FROM assessment WHERE siren = ?")
            .bind("356000000")
            .fetch_one(&state.db)
            .await
            .expect("lecture enrichment");
        assert!(blob.contains("35600000024221"));
    }

    #[tokio::test]
    async fn start_audit_nom_ambigu_redirige_vers_select_entity_encode() {
        let server = MockServer::start().await;
        // Plusieurs entites : on redirige vers la page de selection (PRG).
        mount_search(&server, deux_entites()).await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=Credit+Agricole").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let location = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location");
        assert!(location.starts_with("/audit/select-entity?q="));
        // L'espace du terme est URL-encode (urlencoding : espace -> %20).
        assert!(
            location.contains("Credit%20Agricole"),
            "Location inattendu : {location}"
        );

        // Aucun audit cree : la selection d'entite reste a faire (AC 7).
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment");
        // La migration de demo seede des lignes : on verifie surtout qu'aucune
        // ligne pour les deux SIREN candidats n'a ete creee.
        assert_eq!(count_assessments(&state, "503932568").await, 0);
        assert_eq!(count_assessments(&state, "510761505").await, 0);
        let _ = total;
    }

    #[tokio::test]
    async fn start_audit_nom_inconnu_redirige_sans_creer_d_audit() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({ "results": [], "total_results": 0 }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let avant: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment");

        let res = post_form(&router, "/audit", "siren_or_name=Entreprise+Inexistante").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let location = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location");
        assert!(location.starts_with("/audit/select-entity?q="));

        // Aucun audit cree (AC 7) : le compte global est inchange.
        let apres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage assessment");
        assert_eq!(avant, apres);
    }

    #[tokio::test]
    async fn start_audit_nom_unique_enchaine_la_creation() {
        let server = MockServer::start().await;
        // Un seul resultat mono-etablissement : on enchaine directement.
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "552100554",
                    "nom_complet": "ENTREPRISE UNIQUE",
                    "activite_principale": "62.01Z",
                    "nombre_etablissements_ouverts": 1,
                    "siege": { "siret": "55210055400024", "adresse": "1 RUE DE TEST 75001 PARIS", "est_siege": true }
                }]
            }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=Entreprise+Unique").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let location = res
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location");
        assert!(location.starts_with("/audit/"));
        assert!(location.ends_with("/step/1"));

        assert_eq!(count_assessments(&state, "552100554").await, 1);
    }

    #[tokio::test]
    async fn start_audit_saisie_vide_donne_bad_request() {
        let server = MockServer::start().await;
        let (_state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=").await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    // -----------------------------------------------------------------------
    // Parcours de bout en bout enchaines (T-12-14).
    //
    // On suit les redirections 303 d'un bout a l'autre : on lit l'entete
    // Location de chaque reponse et on rejoue une requete (GET ou POST selon le
    // contrat PRG) sur ce chemin via le MEME router. L'assertion forte est
    // l'ETAT FINAL (nombre d'audits crees, contenu du blob enrichment), pas le
    // detail d'implementation. Le mock /search sert une reponse unique calibree
    // pour satisfaire toutes les requetes d'un meme parcours (par nom, puis par
    // SIREN, puis par SIRET).
    // -----------------------------------------------------------------------

    /// Lit l'entete Location d'une reponse 303 (panique si absente : un parcours
    /// de redirection cassé doit faire echouer le test).
    fn location(res: &Response) -> String {
        res.headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .expect("entete Location attendu sur une 303")
            .to_string()
    }

    /// Lit le blob enrichment de l'unique audit cree pour ce SIREN.
    async fn enrichment_blob(state: &AppState, siren: &str) -> String {
        sqlx::query_scalar("SELECT enrichment FROM assessment WHERE siren = ?")
            .bind(siren)
            .fetch_one(&state.db)
            .await
            .expect("lecture du blob enrichment")
    }

    /// Reponse riche unique : entite multi-etablissements (open > 1) avec siege
    /// porteur d'un SIRET et deux etablissements secondaires actifs. Couvre tout
    /// le parcours nom -> entite -> etablissement : recherche par nom (plusieurs
    /// entites homonymes pour declencher la page de selection), resolution par
    /// SIREN (premier resultat), liste des etablissements (selection par siren),
    /// et resolution par SIRET (matching_etablissements porte le SIRET choisi).
    fn poste_multi_etablissements() -> serde_json::Value {
        serde_json::json!({
            "total_results": 2,
            "results": [
                {
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "etat_administratif": "A",
                    "nombre_etablissements_ouverts": 3,
                    "siege": {
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "code_postal": "75015",
                        "libelle_commune": "PARIS",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        {
                            "siret": "35600000024221",
                            "adresse": "12 RUE DU PORT 72300 SABLE-SUR-SARTHE",
                            "code_postal": "72300",
                            "libelle_commune": "SABLE-SUR-SARTHE",
                            "est_siege": false,
                            "etat_administratif": "A"
                        },
                        {
                            "siret": "35600000024230",
                            "adresse": "3 PLACE DE LA GARE 72120 SAINT-CALAIS",
                            "code_postal": "72120",
                            "libelle_commune": "SAINT-CALAIS",
                            "est_siege": false,
                            "etat_administratif": "A"
                        }
                    ]
                },
                {
                    "siren": "999999999",
                    "nom_complet": "LA POSTE MOBILE",
                    "activite_principale": "61.20Z",
                    "etat_administratif": "A",
                    "nombre_etablissements_ouverts": 1,
                    "siege": { "siret": "99999999900011", "adresse": "AILLEURS", "est_siege": true }
                }
            ]
        })
    }

    /// Reponse a UNE seule entite (356000000), telle que la vraie API la renvoie
    /// pour une recherche par identifiant (q=siren) ou par nom_complet exact
    /// (q=LA POSTE) ou par SIRET. Sert a calibrer les requetes du parcours multi
    /// par `query_param` plutot que de servir la liste a toutes les queries, ce
    /// qui ferait reposer le test sur l'ordre des resultats.
    fn poste_356_only() -> serde_json::Value {
        let multi = poste_multi_etablissements();
        serde_json::json!({
            "total_results": 1,
            "results": [multi["results"][0].clone()]
        })
    }

    #[tokio::test]
    async fn e2e_nom_ambigu_vers_entite_multi_etablissements_jusqu_a_l_audit() {
        // Parcours complet AC 4, 5, 9, 10 : nom ambigu -> page de selection
        // d'entite -> choix d'une entite multi-etablissements -> page de
        // selection d'etablissement -> choix d'un SIRET -> audit cree sur le bon
        // SIREN avec le SIRET retenu comme contexte.
        let server = MockServer::start().await;
        // Mocks calibres par query_param (comme le ferait la vraie API) pour ne
        // pas dependre de l'ordre des resultats : la recherche par nom renvoie la
        // liste des homonymes, tandis que la resolution par SIREN, par nom_complet
        // (search_establishments) et par SIRET ne renvoient que l'entite visee.
        Mock::given(method("GET"))
            .and(path("/search"))
            .and(query_param("q", "La Poste"))
            .respond_with(ResponseTemplate::new(200).set_body_json(poste_multi_etablissements()))
            .mount(&server)
            .await;
        for q in ["356000000", "LA POSTE", "35600000024221"] {
            Mock::given(method("GET"))
                .and(path("/search"))
                .and(query_param("q", q))
                .respond_with(ResponseTemplate::new(200).set_body_json(poste_356_only()))
                .mount(&server)
                .await;
        }
        let (state, router) = monter(&server).await;

        // 1. POST /audit avec un nom ambigu (2 entites) -> 303 vers select-entity.
        let res = post_form(&router, "/audit", "siren_or_name=La+Poste").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        assert!(
            loc.starts_with("/audit/select-entity?q="),
            "Location inattendu : {loc}"
        );
        // Aucun audit cree a ce stade (PRG, AC 7).
        assert_eq!(count_assessments(&state, "356000000").await, 0);

        // 2. GET le Location -> 200 listant les entites homonymes.
        let res = get(&router, &loc).await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        assert!(html.contains("LA POSTE"));
        assert!(html.contains("356000000"));

        // 3. POST /audit/select-entity avec le SIREN d'une entite multi (open=3)
        //    -> 303 vers select-establishment, toujours aucun audit.
        let res = post_form(
            &router,
            "/audit/select-entity",
            "siren=356000000&open_establishments=3",
        )
        .await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        assert_eq!(loc, "/audit/select-establishment?siren=356000000");
        assert_eq!(count_assessments(&state, "356000000").await, 0);

        // 4. GET le Location -> 200 listant le siege + les etablissements actifs.
        let res = get(&router, &loc).await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        assert!(html.contains("35600000000048")); // siege
        assert!(html.contains("35600000024221")); // etablissement secondaire
        assert!(html.contains("35600000024230"));

        // 5. POST /audit/select-establishment avec un SIRET secondaire
        //    -> 303 vers le questionnaire, UN audit cree.
        let res = post_form(
            &router,
            "/audit/select-establishment",
            "siret=35600000024221",
        )
        .await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        assert!(loc.starts_with("/audit/"));
        assert!(loc.ends_with("/step/1"));

        // Etat final : exactement un audit sur le bon SIREN, aucun sur l'homonyme.
        assert_eq!(count_assessments(&state, "356000000").await, 1);
        assert_eq!(count_assessments(&state, "999999999").await, 0);
        // Le blob enrichment porte le SIRET de contexte choisi (context_siret).
        let blob = enrichment_blob(&state, "356000000").await;
        assert!(blob.contains("\"context_siret\":\"35600000024221\""));
    }

    #[tokio::test]
    async fn e2e_nom_vers_entite_mono_etablissement_jusqu_a_l_audit() {
        // Parcours AC 6 partiel : nom -> page de selection (2 entites) -> choix
        // d'une entite MONO-etablissement (open=1) -> enchainement direct vers le
        // questionnaire, sans page de selection d'etablissement, audit cree.
        //
        // On monte deux Mock distincts par query_param("q", ...) car le parcours
        // emet deux requetes differentes : la recherche par nom (liste des
        // entites homonymes) puis la resolution par SIREN de l'entite choisie
        // (resolve_one prend le PREMIER resultat, qui doit donc etre l'entite
        // 999999999 quand on requete q=999999999, comme le ferait la vraie API).
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .and(query_param("q", "La Poste"))
            .respond_with(ResponseTemplate::new(200).set_body_json(poste_multi_etablissements()))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .and(query_param("q", "999999999"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "999999999",
                    "nom_complet": "LA POSTE MOBILE",
                    "activite_principale": "61.20Z",
                    "etat_administratif": "A",
                    "nombre_etablissements_ouverts": 1,
                    "siege": { "siret": "99999999900011", "adresse": "AILLEURS 75001 PARIS", "est_siege": true }
                }]
            })))
            .mount(&server)
            .await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=La+Poste").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        assert!(loc.starts_with("/audit/select-entity?q="));

        let res = get(&router, &loc).await;
        assert_eq!(res.status(), StatusCode::OK);

        // Choix de l'entite mono-etablissement (open=1) : enchainement direct.
        let res = post_form(
            &router,
            "/audit/select-entity",
            "siren=999999999&open_establishments=1",
        )
        .await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        assert!(loc.starts_with("/audit/"));
        assert!(loc.ends_with("/step/1"));

        // Audit cree sur l'entite mono, aucun sur l'autre.
        assert_eq!(count_assessments(&state, "999999999").await, 1);
        assert_eq!(count_assessments(&state, "356000000").await, 0);
    }

    #[tokio::test]
    async fn e2e_siren_direct_mono_cree_l_audit_sans_page_de_selection() {
        // Non-regression du chemin historique (AC 1, 13) : un SIREN a 9 chiffres
        // sur une entite mono-etablissement cree l'audit directement, sans
        // jamais passer par une page de selection.
        let server = MockServer::start().await;
        mount_search(&server, entite_mono("552100554")).await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=552100554").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        // Pas de detour par select-entity ou select-establishment.
        assert!(!loc.contains("select-entity"));
        assert!(!loc.contains("select-establishment"));
        assert!(loc.starts_with("/audit/"));
        assert!(loc.ends_with("/step/1"));

        assert_eq!(count_assessments(&state, "552100554").await, 1);
    }

    #[tokio::test]
    async fn e2e_siret_direct_cree_l_audit_avec_contexte_siret() {
        // Parcours AC 2 : un SIRET a 14 chiffres cree l'audit directement, sans
        // page de selection, et l'etablissement saisi devient le contexte
        // (context_siret = le SIRET, adresse = celle de l'etablissement).
        let server = MockServer::start().await;
        mount_search(&server, poste_multi_etablissements()).await;
        let (state, router) = monter(&server).await;

        let res = post_form(&router, "/audit", "siren_or_name=35600000024221").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        assert!(!loc.contains("select-entity"));
        assert!(!loc.contains("select-establishment"));
        assert!(loc.starts_with("/audit/"));
        assert!(loc.ends_with("/step/1"));

        // L'audit porte sur l'entite (SIREN) et fixe le SIRET et l'adresse de
        // l'etablissement comme contexte.
        assert_eq!(count_assessments(&state, "356000000").await, 1);
        let blob = enrichment_blob(&state, "356000000").await;
        assert!(blob.contains("\"context_siret\":\"35600000024221\""));
        assert!(blob.contains("SABLE-SUR-SARTHE"));
        // Le SIRET vise est un etablissement secondaire (siege = ...00048), donc
        // le contexte n'est pas le siege.
        assert!(blob.contains("\"context_is_siege\":false"));
    }

    #[tokio::test]
    async fn e2e_nom_inconnu_aucun_audit_a_aucune_etape() {
        // Parcours AC 7 : nom a 0 resultat -> 303 vers select-entity -> GET rend
        // 200 avec le message d'absence de resultat -> aucun audit a aucune etape.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({ "results": [], "total_results": 0 }),
        )
        .await;
        let (state, router) = monter(&server).await;

        let avant: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage global avant");

        let res = post_form(&router, "/audit", "siren_or_name=Entreprise+Inexistante").await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let loc = location(&res);
        assert!(loc.starts_with("/audit/select-entity?q="));

        let res = get(&router, &loc).await;
        assert_eq!(res.status(), StatusCode::OK);
        let html = corps_str(res).await;
        assert!(html.contains("Aucune entreprise trouvée"));

        // Aucun audit cree a aucune etape : le compte global est inchange.
        let apres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage global apres");
        assert_eq!(avant, apres);
    }

    #[tokio::test]
    async fn e2e_api_indisponible_port_mort_renvoie_503_sans_creer_d_audit() {
        // Parcours AC 12 : la base Recherche d'Entreprises pointe un port mort,
        // l'envoi reseau echoue. POST /audit renvoie 503 (CompanyLookupUnavailable)
        // et aucun audit n'est cree.
        let server = MockServer::start().await;
        let (mut state, _router) = monter(&server).await;
        // On force la base sur un port mort APRES le montage (le router clone
        // l'etat, on reconstruit donc l'etat et le router avec la base morte).
        state.config.recherche_entreprises_base = "http://127.0.0.1:1".to_string();
        let router = crate::routes::router(state.clone());

        let avant: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage global avant");

        let res = post_form(&router, "/audit", "siren_or_name=552100554").await;
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);

        let apres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage global apres");
        assert_eq!(avant, apres);
    }

    #[tokio::test]
    async fn e2e_api_503_du_mock_renvoie_503_sans_creer_d_audit() {
        // Parcours AC 12, variante : la source repond 503. POST /audit propage un
        // 503 CompanyLookupUnavailable et ne cree aucun audit.
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        let (state, router) = monter(&server).await;

        let avant: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage global avant");

        let res = post_form(&router, "/audit", "siren_or_name=La+Poste").await;
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);

        let apres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assessment")
            .fetch_one(&state.db)
            .await
            .expect("comptage global apres");
        assert_eq!(avant, apres);
    }
}
