//! API Recherche d'Entreprises (data.gouv.fr).
//! Identification d'une entreprise à partir d'un SIREN ou d'un nom.
//! Doc : https://api.gouv.fr/documentation/api-recherche-entreprises

use std::time::Duration;

use serde::Deserialize;

use crate::{
    config::AppConfig,
    enrichment::input::QueryKind,
    error::{AppError, AppResult},
    i18n::Locale,
    models::Company,
};

/// Timeout par requete de resolution d'identifiant (regle d'or projet : 3 s).
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(3);

/// Borne d'affichage des entites candidates sur la page de selection (AC 8).
/// On demande `per_page=12` a l'API ET on plafonne localement a la meme valeur :
/// la borne devient un invariant local, independant du respect de `per_page`
/// par l'API tierce.
const MAX_ENTITIES: usize = 12;

#[derive(Deserialize)]
struct ApiResponse {
    results: Vec<ApiResult>,
    // Nombre total de correspondances, plafonne a 10000 cote API.
    total_results: Option<u32>,
}

#[derive(Deserialize)]
struct ApiResult {
    siren: String,
    nom_complet: Option<String>,
    nom_raison_sociale: Option<String>,
    activite_principale: Option<String>,
    tranche_effectif_salarie: Option<String>,
    // Etat administratif de l'entite : "A" (actif) ou "C" (cesse).
    etat_administratif: Option<String>,
    // Nombre total d'etablissements (ouverts plus fermes).
    nombre_etablissements: Option<u32>,
    // Nombre d'etablissements actifs, compteur fiable et toujours present.
    nombre_etablissements_ouverts: Option<u32>,
    // Etablissements filtres par pertinence vis-a-vis du terme recherche,
    // vide sur une recherche par SIREN pur.
    matching_etablissements: Option<Vec<MatchingEtablissement>>,
    siege: Option<Siege>,
}

#[derive(Deserialize)]
struct Siege {
    siret: Option<String>,
    adresse: Option<String>,
    code_postal: Option<String>,
    libelle_commune: Option<String>,
    est_siege: Option<bool>,
    // Etat administratif de l'etablissement : "A" (ouvert) ou "C" (ferme).
    etat_administratif: Option<String>,
}

/// Etablissement remonte dans `matching_etablissements`, filtre par pertinence
/// vis-a-vis du terme recherche. Tous les champs sont optionnels (diffusion
/// partielle INSEE, mode minimal).
#[derive(Deserialize)]
struct MatchingEtablissement {
    siret: Option<String>,
    adresse: Option<String>,
    code_postal: Option<String>,
    libelle_commune: Option<String>,
    est_siege: Option<bool>,
    // Etat administratif de l'etablissement : "A" (ouvert) ou "C" (ferme).
    etat_administratif: Option<String>,
}

/// Vue d'affichage d'une entite candidate (page de selection d'entite).
pub struct EntityChoice {
    /// SIREN de l'entite, identifiant a retenir.
    pub siren: String,
    /// Nom d'affichage : `nom_complet` sinon `nom_raison_sociale` sinon le SIREN.
    pub display_name: String,
    /// Libelle du secteur, resolu via la table NAF locale. None si le code NAF
    /// est absent (l'API ne fournit jamais le libelle en clair).
    pub naf_label: Option<String>,
    /// Adresse du siege sur une ligne, si disponible.
    pub siege_address: Option<String>,
    /// Nombre d'etablissements ouverts, indice de taille de l'entite.
    pub open_establishments: Option<u32>,
    /// true si l'entite est active (`etat_administratif == "A"`).
    pub is_active: bool,
}

/// Resultat d'une recherche par nom, avec information de troncature.
pub struct EntitySearch {
    /// Entites candidates, dans l'ordre de pertinence renvoye par l'API.
    pub entities: Vec<EntityChoice>,
    /// Nombre total de correspondances tel que renvoye par l'API (plafonne a
    /// 10000), 0 si absent.
    pub total_results: u32,
    /// true si le total depasse le nombre d'entites affichees (resultats omis).
    pub truncated: bool,
}

/// Vue d'affichage d'un etablissement (page de selection d'etablissement).
pub struct EstablishmentChoice {
    /// SIRET de l'etablissement, identifiant a retenir.
    pub siret: String,
    /// Adresse complete sur une ligne, si disponible.
    pub address: Option<String>,
    /// Code postal, si disponible.
    pub postal_code: Option<String>,
    /// Libelle de la commune, si disponible.
    pub city: Option<String>,
    /// true si l'etablissement est le siege de l'entite.
    pub is_siege: bool,
}

/// Convertit un resultat d'API en `EntityChoice` pour l'affichage de selection.
///
/// Le `display_name` suit la priorite `nom_complet` puis `nom_raison_sociale`
/// puis le SIREN. Le `naf_label` n'est resolu que si `activite_principale` est
/// present. `is_active` vaut true par defaut quand `etat_administratif` est
/// absent : on ne masque pas une entite faute de donnee de diffusion.
fn to_entity_choice(result: &ApiResult, locale: Locale) -> EntityChoice {
    let display_name = result
        .nom_complet
        .clone()
        .or_else(|| result.nom_raison_sociale.clone())
        .unwrap_or_else(|| result.siren.clone());

    let naf_label = result
        .activite_principale
        .as_deref()
        .map(|code| crate::models::company_profile::naf_label(code, locale));

    EntityChoice {
        siren: result.siren.clone(),
        display_name,
        naf_label,
        siege_address: result.siege.as_ref().and_then(|s| s.adresse.clone()),
        open_establishments: result.nombre_etablissements_ouverts,
        is_active: result
            .etat_administratif
            .as_deref()
            .is_none_or(|e| e == "A"),
    }
}

/// Construit un `EntitySearch` a partir d'une reponse d'API.
///
/// `total_results` reprend la valeur de l'API (0 si absente) et `truncated`
/// signale que des resultats au-dela des entites affichees existent.
fn build_entity_search(resp: ApiResponse, locale: Locale) -> EntitySearch {
    // Nombre de correspondances effectivement renvoyees par l'API (avant cap).
    let returned = resp.results.len();
    // Plafonnement local a MAX_ENTITIES : garde-fou si l'API n'honore pas
    // `per_page`, pour que la borne d'affichage reste un invariant local (AC 8).
    let entities: Vec<EntityChoice> = resp
        .results
        .iter()
        .take(MAX_ENTITIES)
        .map(|r| to_entity_choice(r, locale))
        .collect();
    let total_results = resp.total_results.unwrap_or(0);
    // Tronque si le total annonce par l'API depasse l'affichage, ou si on a
    // cape localement plus de correspondances que la borne (cas ou l'API
    // renvoie plus de MAX_ENTITIES alors que total_results serait absent ou faux).
    let truncated = total_results as usize > entities.len() || returned > entities.len();

    EntitySearch {
        entities,
        total_results,
        truncated,
    }
}

/// Convertit un `MatchingEtablissement` en `EstablishmentChoice`.
///
/// Renvoie None si le SIRET est absent : un etablissement sans SIRET n'est pas
/// selectionnable. Le filtrage des etablissements fermes et la deduplication
/// sont effectues par l'appelant (search_establishments), pas ici.
fn matching_to_establishment(e: &MatchingEtablissement) -> Option<EstablishmentChoice> {
    let siret = e.siret.clone()?;
    Some(EstablishmentChoice {
        siret,
        address: e.adresse.clone(),
        postal_code: e.code_postal.clone(),
        city: e.libelle_commune.clone(),
        is_siege: e.est_siege.unwrap_or(false),
    })
}

/// Convertit un `Siege` en `EstablishmentChoice`.
///
/// Renvoie None si le SIRET est absent. `is_siege` est force a true puisque
/// la source est l'etablissement siege de l'entite.
fn siege_to_establishment(siege: &Siege) -> Option<EstablishmentChoice> {
    let siret = siege.siret.clone()?;
    Some(EstablishmentChoice {
        siret,
        address: siege.adresse.clone(),
        postal_code: siege.code_postal.clone(),
        city: siege.libelle_commune.clone(),
        is_siege: true,
    })
}

pub async fn find(http: &reqwest::Client, config: &AppConfig, query: &str) -> AppResult<Company> {
    let url = format!("{}/search", config.recherche_entreprises_base);
    let resp: ApiResponse = http
        .get(&url)
        .query(&[("q", query), ("per_page", "1")])
        .send()
        .await?
        .json()
        .await?;

    let first = resp.results.into_iter().next().ok_or_else(|| {
        AppError::BadRequest(format!("Aucune entreprise trouvée pour '{}'", query))
    })?;

    Ok(base_company(first, query))
}

/// Construit les champs de base d'un `Company` a partir d'un resultat d'API.
///
/// Couvre `siren`, `name` (avec repli `query`), `naf_code`, `size_bucket`
/// (normalise via `tranche_to_bucket`, nomenclature INSEE) et l'adresse du
/// siege. Le contexte d'etablissement (`context_siret`, `context_is_siege`)
/// est laisse a None : c'est a l'appelant de le renseigner si pertinent
/// (resolve_one pour une entree SIRET).
fn base_company(result: ApiResult, query: &str) -> Company {
    Company {
        siren: result.siren,
        name: result
            .nom_complet
            .or(result.nom_raison_sociale)
            .unwrap_or_else(|| query.to_string()),
        naf_code: result.activite_principale,
        size_bucket: result
            .tranche_effectif_salarie
            .as_deref()
            .and_then(crate::enrichment::tranche_to_bucket),
        website: None,
        address: result.siege.and_then(|s| s.adresse),
        created_year: None,
        context_siret: None,
        context_is_siege: None,
    }
}

/// Resout un identifiant (SIREN ou SIRET) en `Company` via l'API Recherche
/// d'Entreprises.
///
/// Seuls les `QueryKind::Siren` et `QueryKind::Siret` sont acceptes : passer un
/// `QueryKind::Name` renvoie `AppError::BadRequest` (mauvais usage, les noms
/// passent par la recherche d'entites). La requete porte un timeout de 3 s
/// (regle d'or projet).
///
/// Toute indisponibilite de la source (erreur reseau, timeout, statut non 2xx,
/// JSON illisible) est journalisee cote serveur puis convertie en
/// `AppError::CompanyLookupUnavailable`, sans fuiter le detail technique. Un
/// resultat vide (identifiant inconnu) donne un `AppError::BadRequest` invitant
/// a reformuler, ce qui n'est pas une indisponibilite.
///
/// Pour un SIRET, l'etablissement de contexte est resolu : `context_siret` est
/// renseigne, `context_is_siege` est determine via l'etablissement remonte dans
/// `matching_etablissements` (la recherche par SIRET y renvoie l'etablissement
/// vise) ou via le siege, et l'adresse est remplacee par celle de cet
/// etablissement si disponible.
pub async fn resolve_one(
    http: &reqwest::Client,
    config: &AppConfig,
    kind: &QueryKind,
) -> AppResult<Company> {
    let value = match kind {
        QueryKind::Siren(s) | QueryKind::Siret(s) => s.as_str(),
        QueryKind::Name(_) => {
            return Err(AppError::BadRequest(
                "resolve_one ne resout que des identifiants SIREN ou SIRET, pas un nom".to_string(),
            ));
        }
    };

    let url = format!("{}/search", config.recherche_entreprises_base);
    let resp = match http
        .get(&url)
        .query(&[("q", value), ("per_page", "1")])
        .timeout(RESOLVE_TIMEOUT)
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(e) => {
            // Echec d'envoi ou timeout : on journalise le detail cote serveur
            // mais on ne le propage pas (la variante n'a pas de payload).
            tracing::warn!(error = %e, "Recherche d'Entreprises : echec reseau lors de la resolution");
            return Err(AppError::CompanyLookupUnavailable);
        }
    };

    let status = resp.status();
    if !status.is_success() {
        tracing::warn!(%status, "Recherche d'Entreprises : statut non 2xx lors de la resolution");
        return Err(AppError::CompanyLookupUnavailable);
    }

    let body: ApiResponse = match resp.json().await {
        Ok(body) => body,
        Err(e) => {
            tracing::warn!(error = %e, "Recherche d'Entreprises : reponse JSON illisible");
            return Err(AppError::CompanyLookupUnavailable);
        }
    };

    let first = body.results.into_iter().next().ok_or_else(|| {
        AppError::BadRequest(format!(
            "Aucune entreprise trouvée pour '{}', merci de reformuler votre recherche",
            value
        ))
    })?;

    match kind {
        QueryKind::Siren(_) => Ok(base_company(first, value)),
        QueryKind::Siret(siret) => Ok(company_for_siret(first, value, siret)),
        // Inatteignable (Name est filtre en tete de fonction). Par securite on
        // renvoie la meme erreur d'usage que le filtre amont plutot qu'une
        // indisponibilite, et sans paniquer.
        QueryKind::Name(_) => Err(AppError::BadRequest(
            "resolve_one ne resout que des identifiants SIREN ou SIRET, pas un nom".to_string(),
        )),
    }
}

/// Recherche des entites candidates a partir d'un nom libre via l'API
/// Recherche d'Entreprises.
///
/// Appelle `GET /search?q=<name>&per_page=12` avec un timeout de 3 s (regle d'or
/// projet). Le rendu est epingle en francais (coherent avec les specs 02 et 03),
/// d'ou `Locale::Fr` en dur pour la resolution des libelles NAF.
///
/// Toute indisponibilite de la source (erreur reseau, timeout, statut non 2xx,
/// JSON illisible) est journalisee cote serveur puis convertie en
/// `AppError::CompanyLookupUnavailable`, sans fuiter le detail technique.
///
/// Contrairement a `resolve_one`, une liste vide n'est PAS une erreur : la
/// fonction renvoie alors un `EntitySearch` avec `entities` vide et
/// `total_results = 0`. C'est au handler de decider du message d'absence de
/// resultat.
pub async fn search_entities(
    http: &reqwest::Client,
    config: &AppConfig,
    name: &str,
) -> AppResult<EntitySearch> {
    let url = format!("{}/search", config.recherche_entreprises_base);
    // per_page aligne sur la borne d'affichage locale (MAX_ENTITIES) pour eviter
    // toute derive entre la demande a l'API et le plafond applique au resultat.
    let per_page = MAX_ENTITIES.to_string();
    let resp = match http
        .get(&url)
        .query(&[("q", name), ("per_page", per_page.as_str())])
        .timeout(RESOLVE_TIMEOUT)
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(e) => {
            // Echec d'envoi ou timeout : on journalise le detail cote serveur
            // mais on ne le propage pas (la variante n'a pas de payload).
            tracing::warn!(error = %e, "Recherche d'Entreprises : echec reseau lors de la recherche par nom");
            return Err(AppError::CompanyLookupUnavailable);
        }
    };

    let status = resp.status();
    if !status.is_success() {
        tracing::warn!(%status, "Recherche d'Entreprises : statut non 2xx lors de la recherche par nom");
        return Err(AppError::CompanyLookupUnavailable);
    }

    let body: ApiResponse = match resp.json().await {
        Ok(body) => body,
        Err(e) => {
            tracing::warn!(error = %e, "Recherche d'Entreprises : reponse JSON illisible");
            return Err(AppError::CompanyLookupUnavailable);
        }
    };

    Ok(build_entity_search(body, Locale::Fr))
}

/// Borne d'etablissements remontes dans `matching_etablissements` (max API).
/// On demande le maximum autorise pour peupler au mieux la liste (cf doc API,
/// borne dure a 100, impossible d'enumerer exhaustivement une grande entite).
/// Volontairement typee `&str` : c'est la valeur du parametre de requete, passee
/// telle quelle a `query(&[...])` sans `to_string()`.
const MATCHING_LIMIT: &str = "100";

/// Liste les etablissements selectionnables d'une entite (page de selection
/// d'etablissement), avec degradation gracieuse.
///
/// # Pourquoi une re-requete par nom
///
/// `matching_etablissements` est VIDE sur une recherche par SIREN pur (un SIREN
/// ne matche aucun etablissement textuellement, fait verifie cote API). Pour
/// peupler la liste, on RE-REQUETE par le `nom_complet` de l'entite :
/// `GET /search?q=<nom_complet>&limite_matching_etablissements=100` (timeout 3 s,
/// regle d'or projet). Cette recherche par nom peut renvoyer PLUSIEURS entites
/// homonymes : on selectionne dans `results` celle dont le `siren` correspond a
/// l'argument, puis on n'exploite QUE son `siege` et SES
/// `matching_etablissements`. On ne melange jamais les etablissements d'une
/// autre entite homonyme.
///
/// # Construction de la liste
///
/// 1. Le `siege` de l'entite EN PREMIER (choix par defaut, `is_siege = true`).
///    Absent si le siege n'a pas de SIRET.
/// 2. Puis les `matching_etablissements` filtres sur `etat_administratif == "A"`
///    (actifs uniquement, les fermes "C" exclus). Selection CONSERVATRICE : un
///    etablissement sans `etat_administratif` (donnee absente) est EXCLU. C'est
///    un ecart volontaire avec `to_entity_choice`, qui traite l'absence comme
///    actif au niveau entite (on ne masque pas une entite faute de donnee). Au
///    niveau etablissement on prefere ne proposer que des etablissements dont
///    l'activite est confirmee, le siege restant toujours disponible par defaut.
/// 3. Deduplication par SIRET : le siege prime, tout matching de meme SIRET que
///    le siege est exclu pour ne pas le lister deux fois.
///
/// # Degradation gracieuse
///
/// - Aucune entite de `results` ne porte le `siren` demande (homonyme non
///   remonte, ou nom trop generique) : on renvoie un `Vec` VIDE, pas une erreur.
///   L'appelant retombera sur le siege deja connu cote `Company`.
/// - Apres filtrage il ne reste que le siege (matching vide ou tous fermes) :
///   on renvoie le siege seul (AC 11).
/// - Siege sans SIRET et aucun matching actif : `Vec` vide.
///
/// Toute indisponibilite de la source (erreur reseau, timeout, statut non 2xx
/// dont 429, JSON illisible) est journalisee cote serveur puis convertie en
/// `AppError::CompanyLookupUnavailable`, sans fuiter le detail technique.
pub async fn search_establishments(
    http: &reqwest::Client,
    config: &AppConfig,
    siren: &str,
    nom_complet: &str,
) -> AppResult<Vec<EstablishmentChoice>> {
    let url = format!("{}/search", config.recherche_entreprises_base);
    let resp = match http
        .get(&url)
        .query(&[
            ("q", nom_complet),
            ("limite_matching_etablissements", MATCHING_LIMIT),
        ])
        .timeout(RESOLVE_TIMEOUT)
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(e) => {
            // Echec d'envoi ou timeout : on journalise le detail cote serveur
            // mais on ne le propage pas (la variante n'a pas de payload).
            tracing::warn!(error = %e, "Recherche d'Entreprises : echec reseau lors de la liste des etablissements");
            return Err(AppError::CompanyLookupUnavailable);
        }
    };

    let status = resp.status();
    if !status.is_success() {
        tracing::warn!(%status, "Recherche d'Entreprises : statut non 2xx lors de la liste des etablissements");
        return Err(AppError::CompanyLookupUnavailable);
    }

    let body: ApiResponse = match resp.json().await {
        Ok(body) => body,
        Err(e) => {
            tracing::warn!(error = %e, "Recherche d'Entreprises : reponse JSON illisible");
            return Err(AppError::CompanyLookupUnavailable);
        }
    };

    // Selection de l'entite par siren parmi les homonymes. Introuvable n'est PAS
    // une erreur : degradation, l'appelant garde le siege connu cote Company.
    let entity = match body.results.iter().find(|r| r.siren == siren) {
        Some(entity) => entity,
        None => return Ok(Vec::new()),
    };

    Ok(build_establishment_list(entity))
}

/// Assemble la liste d'etablissements d'une entite : siege en premier, puis
/// matching actifs, dedupliques par SIRET (le siege prime).
///
/// Fonction pure extraite pour etre testable sans reseau. Voir
/// `search_establishments` pour la strategie et la degradation.
fn build_establishment_list(entity: &ApiResult) -> Vec<EstablishmentChoice> {
    let mut choices = Vec::new();

    // Le siege (s'il a un SIRET) ouvre la liste comme choix par defaut.
    let siege_siret = entity.siege.as_ref().and_then(|siege| {
        siege_to_establishment(siege).map(|choice| {
            let siret = choice.siret.clone();
            choices.push(choice);
            siret
        })
    });

    if let Some(matching) = entity.matching_etablissements.as_ref() {
        for etab in matching {
            // Actifs uniquement. Selection conservatrice : on exclut les fermes
            // ("C") ET les etablissements sans etat_administratif (donnee absente),
            // contrairement au niveau entite qui traite l'absence comme actif.
            if etab.etat_administratif.as_deref() != Some("A") {
                continue;
            }
            if let Some(choice) = matching_to_establishment(etab) {
                // Deduplication : on ne reliste pas le siege deja en tete.
                if siege_siret.as_deref() == Some(choice.siret.as_str()) {
                    continue;
                }
                choices.push(choice);
            }
        }
    }

    choices
}

/// Construit un `Company` pour une entree SIRET en fixant l'etablissement de
/// contexte.
///
/// On cherche l'etablissement correspondant au SIRET demande d'abord dans
/// `matching_etablissements` (une recherche par SIRET y renvoie l'etablissement
/// vise), sinon dans le siege. Si on le trouve, `context_is_siege` reflete son
/// etat de siege et l'adresse de base est remplacee par celle de cet
/// etablissement quand elle est disponible. Si on ne le trouve pas, on conserve
/// `context_siret` (l'utilisateur l'a saisi) avec `context_is_siege = None` et
/// l'adresse du siege.
fn company_for_siret(result: ApiResult, query: &str, siret: &str) -> Company {
    // On lit le contexte d'etablissement avant que base_company ne consomme
    // le siege.
    let matching = result.matching_etablissements.as_ref().and_then(|etabs| {
        etabs
            .iter()
            .find(|e| e.siret.as_deref() == Some(siret))
            .map(|e| (e.adresse.clone(), e.est_siege))
    });

    let siege_match = result.siege.as_ref().and_then(|s| {
        if s.siret.as_deref() == Some(siret) {
            // Un siege qui correspond est par definition le siege.
            Some((s.adresse.clone(), Some(true)))
        } else {
            None
        }
    });

    let establishment = matching.or(siege_match);

    let mut company = base_company(result, query);
    company.context_siret = Some(siret.to_string());
    match establishment {
        Some((address, est_siege)) => {
            company.context_is_siege = est_siege;
            if let Some(address) = address {
                company.address = Some(address);
            }
        }
        None => {
            company.context_is_siege = None;
        }
    }
    company
}

#[cfg(test)]
mod tests {
    use super::{
        base_company, build_entity_search, build_establishment_list, matching_to_establishment,
        siege_to_establishment, ApiResponse, ApiResult, MatchingEtablissement, Siege,
    };
    use crate::i18n::Locale;

    /// Fabrique un `Siege` minimal (siret + etat actif) pour les tests de la
    /// fonction pure `build_establishment_list`.
    fn siege(siret: Option<&str>) -> Siege {
        Siege {
            siret: siret.map(str::to_string),
            adresse: None,
            code_postal: None,
            libelle_commune: None,
            est_siege: Some(true),
            etat_administratif: Some("A".to_string()),
        }
    }

    /// Fabrique un `MatchingEtablissement` (siret optionnel, etat et est_siege
    /// parametrables) pour les tests de la fonction pure.
    fn matching(siret: Option<&str>, etat: &str, est_siege: bool) -> MatchingEtablissement {
        MatchingEtablissement {
            siret: siret.map(str::to_string),
            adresse: None,
            code_postal: None,
            libelle_commune: None,
            est_siege: Some(est_siege),
            etat_administratif: Some(etat.to_string()),
        }
    }

    /// Fabrique un `ApiResult` avec un siege et une liste de matching donnes,
    /// le reste a None (suffisant pour build_establishment_list).
    fn entity_with(siege: Option<Siege>, matching: Vec<MatchingEtablissement>) -> ApiResult {
        ApiResult {
            siege,
            matching_etablissements: Some(matching),
            ..base_result()
        }
    }

    fn base_result() -> ApiResult {
        ApiResult {
            siren: "123456789".to_string(),
            nom_complet: Some("Acme".to_string()),
            nom_raison_sociale: None,
            activite_principale: None,
            tranche_effectif_salarie: None,
            etat_administratif: None,
            nombre_etablissements: None,
            nombre_etablissements_ouverts: None,
            matching_etablissements: None,
            siege: None,
        }
    }

    #[test]
    fn base_company_normalise_la_tranche_connue() {
        let result = ApiResult {
            tranche_effectif_salarie: Some("32".to_string()),
            ..base_result()
        };
        assert_eq!(
            base_company(result, "q").size_bucket.as_deref(),
            Some("ETI")
        );
    }

    #[test]
    fn base_company_renvoie_none_sur_tranche_non_exploitable() {
        let result = ApiResult {
            tranche_effectif_salarie: Some("NN".to_string()),
            ..base_result()
        };
        assert_eq!(base_company(result, "q").size_bucket, None);

        let absent = base_result();
        assert_eq!(base_company(absent, "q").size_bucket, None);
    }

    // Extrait reel de l'exemple Carrefour (recherche-entreprises.md, exemple A).
    const CARREFOUR_JSON: &str = r#"{
        "total_results": 10000,
        "page": 1,
        "per_page": 2,
        "results": [
            {
                "siren": "503932568",
                "nom_complet": "CARREFOUR",
                "nom_raison_sociale": "CARREFOUR",
                "activite_principale": "68.32A",
                "etat_administratif": "A",
                "nombre_etablissements": 1,
                "nombre_etablissements_ouverts": 1,
                "siege": {
                    "siret": "50393256800010",
                    "adresse": "1 AVENUE DES ECOLES 06110 LE CANNET",
                    "code_postal": "06110",
                    "libelle_commune": "LE CANNET",
                    "etat_administratif": "A",
                    "est_siege": true
                }
            },
            {
                "siren": "510761505",
                "nom_complet": "CARREFOUR (CTIM)",
                "nom_raison_sociale": "CARREFOUR",
                "sigle": "CTIM",
                "activite_principale": "68.32A",
                "nombre_etablissements": 1,
                "nombre_etablissements_ouverts": 1,
                "siege": {
                    "siret": "51076150500013",
                    "adresse": "15 AVENUE DES ECOLES 06110 LE CANNET",
                    "code_postal": "06110",
                    "libelle_commune": "LE CANNET",
                    "est_siege": true
                }
            }
        ]
    }"#;

    #[test]
    fn build_entity_search_mappe_les_entites_carrefour() {
        let resp: ApiResponse = serde_json::from_str(CARREFOUR_JSON).expect("JSON valide");
        let search = build_entity_search(resp, Locale::Fr);

        assert_eq!(search.entities.len(), 2);
        let first = &search.entities[0];
        assert_eq!(first.siren, "503932568");
        assert_eq!(first.display_name, "CARREFOUR");
        assert!(first.naf_label.is_some());
        assert_eq!(
            first.siege_address.as_deref(),
            Some("1 AVENUE DES ECOLES 06110 LE CANNET")
        );
        assert_eq!(first.open_establishments, Some(1));
        assert!(first.is_active);

        // total_results plafonne a 10000, donc tronque face a 2 entites.
        assert_eq!(search.total_results, 10000);
        assert!(search.truncated);
    }

    #[test]
    fn to_entity_choice_sans_activite_principale_donne_naf_label_none() {
        let resp = ApiResponse {
            results: vec![base_result()],
            total_results: Some(1),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert_eq!(search.entities[0].naf_label, None);
    }

    #[test]
    fn display_name_retombe_sur_raison_sociale_puis_siren() {
        let raison = ApiResult {
            nom_complet: None,
            nom_raison_sociale: Some("Acme SARL".to_string()),
            ..base_result()
        };
        let siren_seul = ApiResult {
            nom_complet: None,
            nom_raison_sociale: None,
            ..base_result()
        };
        let resp = ApiResponse {
            results: vec![raison, siren_seul],
            total_results: Some(2),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert_eq!(search.entities[0].display_name, "Acme SARL");
        assert_eq!(search.entities[1].display_name, "123456789");
    }

    #[test]
    fn matching_to_establishment_exige_un_siret() {
        let avec_siret = MatchingEtablissement {
            siret: Some("35600000024221".to_string()),
            adresse: Some("... 72300 SABLE-SUR-SARTHE".to_string()),
            code_postal: Some("72300".to_string()),
            libelle_commune: Some("SABLE-SUR-SARTHE".to_string()),
            est_siege: Some(true),
            etat_administratif: Some("A".to_string()),
        };
        let choice = matching_to_establishment(&avec_siret).expect("siret present");
        assert_eq!(choice.siret, "35600000024221");
        assert!(choice.is_siege);
        assert_eq!(choice.city.as_deref(), Some("SABLE-SUR-SARTHE"));

        let sans_siret = MatchingEtablissement {
            siret: None,
            adresse: None,
            code_postal: None,
            libelle_commune: None,
            est_siege: None,
            etat_administratif: Some("A".to_string()),
        };
        assert!(matching_to_establishment(&sans_siret).is_none());
    }

    #[test]
    fn truncated_selon_total_results() {
        // Total egal au nombre d'entites : non tronque.
        let resp_egal = ApiResponse {
            results: vec![base_result()],
            total_results: Some(1),
        };
        assert!(!build_entity_search(resp_egal, Locale::Fr).truncated);

        // Total a 10000 avec une poignee d'entites : tronque.
        let resp_plafond = ApiResponse {
            results: vec![base_result(), base_result(), base_result()],
            total_results: Some(10000),
        };
        assert!(build_entity_search(resp_plafond, Locale::Fr).truncated);
    }

    // ---------------------------------------------------------------------
    // Desserialisation robuste : reponse minimale, champs absents.
    // ---------------------------------------------------------------------

    // Reponse reduite au strict minimum : un seul resultat avec son siren,
    // sans total_results, sans siege, sans matching_etablissements. Aucun de
    // ces champs ne doit faire paniquer la desserialisation.
    const MINIMAL_JSON: &str = r#"{
        "results": [
            { "siren": "356000000" }
        ]
    }"#;

    #[test]
    fn build_entity_search_ne_panique_pas_sur_reponse_minimale() {
        let resp: ApiResponse = serde_json::from_str(MINIMAL_JSON).expect("JSON valide");
        let search = build_entity_search(resp, Locale::Fr);

        assert_eq!(search.entities.len(), 1);
        let entity = &search.entities[0];
        // A defaut de nom, le display_name retombe sur le siren.
        assert_eq!(entity.display_name, "356000000");
        // Les champs absents tombent a None et restent exploitables.
        assert_eq!(entity.naf_label, None);
        assert_eq!(entity.siege_address, None);
        assert_eq!(entity.open_establishments, None);
        // etat_administratif absent : actif par defaut documente.
        assert!(entity.is_active);
        // total_results absent : 0, donc non tronque.
        assert_eq!(search.total_results, 0);
        assert!(!search.truncated);
    }

    #[test]
    fn deserialise_un_resultat_sans_champs_optionnels() {
        // Verifie directement que serde tolere l'absence de tous les champs
        // optionnels au niveau d'un resultat unique (siren seul obligatoire).
        let json = r#"{ "siren": "123456789" }"#;
        let result: ApiResult = serde_json::from_str(json).expect("JSON valide");
        assert_eq!(result.siren, "123456789");
        assert_eq!(result.nom_complet, None);
        assert!(result.siege.is_none());
        assert!(result.matching_etablissements.is_none());
    }

    // ---------------------------------------------------------------------
    // is_active : "C" -> false, "A" -> true, absent -> true.
    // ---------------------------------------------------------------------

    #[test]
    fn is_active_false_sur_etat_cesse() {
        let cesse = ApiResult {
            etat_administratif: Some("C".to_string()),
            ..base_result()
        };
        let resp = ApiResponse {
            results: vec![cesse],
            total_results: Some(1),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert!(!search.entities[0].is_active);
    }

    #[test]
    fn is_active_true_sur_etat_actif() {
        let actif = ApiResult {
            etat_administratif: Some("A".to_string()),
            ..base_result()
        };
        let resp = ApiResponse {
            results: vec![actif],
            total_results: Some(1),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert!(search.entities[0].is_active);
    }

    #[test]
    fn is_active_true_par_defaut_quand_etat_absent() {
        // base_result() a etat_administratif None : on ne masque pas faute
        // de donnee de diffusion.
        let resp = ApiResponse {
            results: vec![base_result()],
            total_results: Some(1),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert!(search.entities[0].is_active);
    }

    // ---------------------------------------------------------------------
    // truncated : couverture fine des bornes.
    // ---------------------------------------------------------------------

    #[test]
    fn truncated_false_quand_total_absent_avec_entites() {
        // total_results None -> 0, donc jamais superieur au nombre d'entites.
        let resp = ApiResponse {
            results: vec![base_result(), base_result()],
            total_results: None,
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert_eq!(search.total_results, 0);
        assert!(!search.truncated);
    }

    #[test]
    fn truncated_true_quand_total_strictement_superieur() {
        let resp = ApiResponse {
            results: vec![base_result(), base_result()],
            total_results: Some(3),
        };
        assert!(build_entity_search(resp, Locale::Fr).truncated);
    }

    #[test]
    fn truncated_false_quand_total_egal_au_nombre_entites() {
        let resp = ApiResponse {
            results: vec![base_result(), base_result()],
            total_results: Some(2),
        };
        assert!(!build_entity_search(resp, Locale::Fr).truncated);
    }

    #[test]
    fn truncated_true_au_plafond_dix_mille() {
        let resp = ApiResponse {
            results: vec![base_result()],
            total_results: Some(10000),
        };
        assert!(build_entity_search(resp, Locale::Fr).truncated);
    }

    // ---------------------------------------------------------------------
    // display_name : trois niveaux de repli isoles.
    // ---------------------------------------------------------------------

    #[test]
    fn display_name_utilise_nom_complet_en_priorite() {
        let avec_nom_complet = ApiResult {
            nom_complet: Some("Acme Corporation".to_string()),
            // raison sociale presente aussi : nom_complet doit primer.
            nom_raison_sociale: Some("Acme SARL".to_string()),
            ..base_result()
        };
        let resp = ApiResponse {
            results: vec![avec_nom_complet],
            total_results: Some(1),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert_eq!(search.entities[0].display_name, "Acme Corporation");
    }

    #[test]
    fn display_name_retombe_sur_raison_sociale_si_nom_complet_absent() {
        let sans_nom_complet = ApiResult {
            nom_complet: None,
            nom_raison_sociale: Some("Acme SARL".to_string()),
            ..base_result()
        };
        let resp = ApiResponse {
            results: vec![sans_nom_complet],
            total_results: Some(1),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert_eq!(search.entities[0].display_name, "Acme SARL");
    }

    #[test]
    fn display_name_retombe_sur_siren_si_aucun_nom() {
        let sans_nom = ApiResult {
            siren: "987654321".to_string(),
            nom_complet: None,
            nom_raison_sociale: None,
            ..base_result()
        };
        let resp = ApiResponse {
            results: vec![sans_nom],
            total_results: Some(1),
        };
        let search = build_entity_search(resp, Locale::Fr);
        assert_eq!(search.entities[0].display_name, "987654321");
    }

    // ---------------------------------------------------------------------
    // matching_to_establishment : etablissement ferme converti, mapping champs.
    // ---------------------------------------------------------------------

    #[test]
    fn matching_to_establishment_convertit_meme_un_etablissement_ferme() {
        // Le filtrage etat_administratif "C" n'est PAS la responsabilite de
        // cette fonction (c'est T-12-07). Un etablissement ferme avec siret
        // doit donc tout de meme etre converti en Some.
        let ferme = MatchingEtablissement {
            siret: Some("35600000024230".to_string()),
            adresse: None,
            code_postal: Some("72120".to_string()),
            libelle_commune: Some("SAINT-CALAIS".to_string()),
            est_siege: Some(false),
            etat_administratif: Some("C".to_string()),
        };
        let choice = matching_to_establishment(&ferme).expect("siret present, donc Some");
        assert_eq!(choice.siret, "35600000024230");
        assert!(!choice.is_siege);
        assert_eq!(choice.city.as_deref(), Some("SAINT-CALAIS"));
    }

    #[test]
    fn matching_to_establishment_mappe_les_champs_adresse() {
        // Verifie le mapping adresse/code_postal/libelle_commune vers
        // address/postal_code/city.
        let etab = MatchingEtablissement {
            siret: Some("35600000024221".to_string()),
            adresse: Some("12 RUE DU PORT 72300 SABLE-SUR-SARTHE".to_string()),
            code_postal: Some("72300".to_string()),
            libelle_commune: Some("SABLE-SUR-SARTHE".to_string()),
            est_siege: Some(false),
            etat_administratif: Some("A".to_string()),
        };
        let choice = matching_to_establishment(&etab).expect("siret present");
        assert_eq!(
            choice.address.as_deref(),
            Some("12 RUE DU PORT 72300 SABLE-SUR-SARTHE")
        );
        assert_eq!(choice.postal_code.as_deref(), Some("72300"));
        assert_eq!(choice.city.as_deref(), Some("SABLE-SUR-SARTHE"));
    }

    #[test]
    fn matching_to_establishment_none_sans_siret() {
        let sans_siret = MatchingEtablissement {
            siret: None,
            adresse: Some("adresse presente mais inutile sans siret".to_string()),
            code_postal: Some("72300".to_string()),
            libelle_commune: Some("SABLE-SUR-SARTHE".to_string()),
            est_siege: Some(true),
            etat_administratif: Some("A".to_string()),
        };
        assert!(matching_to_establishment(&sans_siret).is_none());
    }

    // ---------------------------------------------------------------------
    // siege_to_establishment : siege force is_siege true, mapping, None sans siret.
    // ---------------------------------------------------------------------

    #[test]
    fn siege_to_establishment_force_is_siege_true_et_mappe_les_champs() {
        let siege = Siege {
            siret: Some("50393256800010".to_string()),
            adresse: Some("1 AVENUE DES ECOLES 06110 LE CANNET".to_string()),
            code_postal: Some("06110".to_string()),
            libelle_commune: Some("LE CANNET".to_string()),
            // est_siege intentionnellement false : la fonction force true.
            est_siege: Some(false),
            etat_administratif: Some("A".to_string()),
        };
        let choice = siege_to_establishment(&siege).expect("siret present");
        assert_eq!(choice.siret, "50393256800010");
        assert!(choice.is_siege);
        assert_eq!(
            choice.address.as_deref(),
            Some("1 AVENUE DES ECOLES 06110 LE CANNET")
        );
        assert_eq!(choice.postal_code.as_deref(), Some("06110"));
        assert_eq!(choice.city.as_deref(), Some("LE CANNET"));
    }

    #[test]
    fn siege_to_establishment_none_sans_siret() {
        let siege = Siege {
            siret: None,
            adresse: Some("adresse sans siret".to_string()),
            code_postal: Some("06110".to_string()),
            libelle_commune: Some("LE CANNET".to_string()),
            est_siege: Some(true),
            etat_administratif: Some("A".to_string()),
        };
        assert!(siege_to_establishment(&siege).is_none());
    }

    // ---------------------------------------------------------------------
    // build_establishment_list : logique pure de dedup/filtrage/ordre, isolee
    // du transport. Complemente les tests wiremock de search_establishments.
    // ---------------------------------------------------------------------

    #[test]
    fn build_establishment_list_siege_en_tete_puis_actifs() {
        // Siege S0 puis trois matching actifs distincts : ordre = siege puis
        // les actifs dans l'ordre de la reponse.
        let entity = entity_with(
            Some(siege(Some("00000000000000"))),
            vec![
                matching(Some("00000000000001"), "A", false),
                matching(Some("00000000000003"), "A", false),
                matching(Some("00000000000005"), "A", false),
            ],
        );
        let list = build_establishment_list(&entity);
        let sirets: Vec<&str> = list.iter().map(|c| c.siret.as_str()).collect();
        assert_eq!(
            sirets,
            vec![
                "00000000000000",
                "00000000000001",
                "00000000000003",
                "00000000000005"
            ]
        );
        assert!(list[0].is_siege);
    }

    #[test]
    fn build_establishment_list_filtre_les_fermes_et_garde_l_ordre_des_actifs() {
        // Matching melange actifs/fermes : seuls les actifs S1, S3, S5 dans cet
        // ordre apres le siege ; les fermes intercales sont exclus.
        let entity = entity_with(
            Some(siege(Some("00000000000000"))),
            vec![
                matching(Some("00000000000001"), "A", false),
                matching(Some("00000000000002"), "C", false),
                matching(Some("00000000000003"), "A", false),
                matching(Some("00000000000004"), "C", false),
                matching(Some("00000000000005"), "A", false),
            ],
        );
        let list = build_establishment_list(&entity);
        let sirets: Vec<&str> = list.iter().map(|c| c.siret.as_str()).collect();
        assert_eq!(
            sirets,
            vec![
                "00000000000000",
                "00000000000001",
                "00000000000003",
                "00000000000005"
            ]
        );
    }

    #[test]
    fn build_establishment_list_exclut_un_matching_sans_siret() {
        // Un matching actif SANS siret est exclu (matching_to_establishment None),
        // l'actif avec siret reste. Aucune entree sans siret ne se glisse.
        let entity = entity_with(
            Some(siege(Some("00000000000000"))),
            vec![
                matching(None, "A", false),
                matching(Some("00000000000001"), "A", false),
            ],
        );
        let list = build_establishment_list(&entity);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].siret, "00000000000000");
        assert_eq!(list[1].siret, "00000000000001");
    }

    #[test]
    fn build_establishment_list_dedup_siege_prime_sur_la_version_matching() {
        // Le siege S0 est aussi present dans matching, actif, mais avec
        // est_siege=false. Apres dedup, une seule occurrence de S0 et c'est la
        // version siege (is_siege true), pas la version matching (false).
        let entity = entity_with(
            Some(siege(Some("00000000000000"))),
            vec![
                matching(Some("00000000000000"), "A", false),
                matching(Some("00000000000001"), "A", false),
            ],
        );
        let list = build_establishment_list(&entity);
        assert_eq!(list.len(), 2);
        let count_s0 = list.iter().filter(|c| c.siret == "00000000000000").count();
        assert_eq!(count_s0, 1);
        // C'est bien la version siege qui prime : is_siege force a true.
        assert_eq!(list[0].siret, "00000000000000");
        assert!(list[0].is_siege);
        assert_eq!(list[1].siret, "00000000000001");
    }

    #[test]
    fn build_establishment_list_aucun_etablissement_exploitable_donne_vide() {
        // Siege sans siret ET matching tous fermes : liste vide, pas d'erreur.
        let entity = entity_with(
            Some(siege(None)),
            vec![
                matching(Some("00000000000002"), "C", false),
                matching(Some("00000000000004"), "C", false),
            ],
        );
        let list = build_establishment_list(&entity);
        assert!(list.is_empty());
    }

    #[test]
    fn build_establishment_list_siege_sans_siret_et_matching_vide_donne_vide() {
        // Siege sans siret et aucun matching : liste vide.
        let entity = entity_with(Some(siege(None)), Vec::new());
        let list = build_establishment_list(&entity);
        assert!(list.is_empty());
    }
}

#[cfg(test)]
mod resolve_tests {
    use super::{resolve_one, search_entities, search_establishments};
    use crate::config::AppConfig;
    use crate::enrichment::input::QueryKind;
    use crate::error::AppError;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Monte une reponse 200 servant le corps JSON fourni sur `/search`.
    async fn mount_search(server: &MockServer, body: serde_json::Value) {
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn resolve_one_siren_connu_renvoie_company_sans_contexte_siret() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "503932568",
                    "nom_complet": "CARREFOUR",
                    "activite_principale": "68.32A",
                    "etat_administratif": "A",
                    "siege": {
                        "siret": "50393256800010",
                        "adresse": "1 AVENUE DES ECOLES 06110 LE CANNET",
                        "code_postal": "06110",
                        "libelle_commune": "LE CANNET",
                        "est_siege": true
                    }
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let company = resolve_one(&http, &config, &QueryKind::Siren("503932568".to_string()))
            .await
            .expect("SIREN connu doit resoudre");

        assert_eq!(company.siren, "503932568");
        assert_eq!(company.name, "CARREFOUR");
        assert_eq!(
            company.address.as_deref(),
            Some("1 AVENUE DES ECOLES 06110 LE CANNET")
        );
        assert_eq!(company.context_siret, None);
        assert_eq!(company.context_is_siege, None);
    }

    #[tokio::test]
    async fn resolve_one_siret_fixe_le_contexte_depuis_matching_etablissements() {
        let server = MockServer::start().await;
        // Recherche par SIRET : matching_etablissements contient l'etablissement
        // vise, ici un etablissement secondaire avec sa propre adresse.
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
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "code_postal": "75015",
                        "libelle_commune": "PARIS",
                        "est_siege": true
                    },
                    "matching_etablissements": [{
                        "siret": "35600000024221",
                        "adresse": "12 RUE DU PORT 72300 SABLE-SUR-SARTHE",
                        "code_postal": "72300",
                        "libelle_commune": "SABLE-SUR-SARTHE",
                        "est_siege": false,
                        "etat_administratif": "A"
                    }]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let company = resolve_one(
            &http,
            &config,
            &QueryKind::Siret("35600000024221".to_string()),
        )
        .await
        .expect("SIRET connu doit resoudre");

        assert_eq!(company.siren, "356000000");
        assert_eq!(company.context_siret.as_deref(), Some("35600000024221"));
        assert_eq!(company.context_is_siege, Some(false));
        assert_eq!(
            company.address.as_deref(),
            Some("12 RUE DU PORT 72300 SABLE-SUR-SARTHE")
        );
    }

    #[tokio::test]
    async fn resolve_one_zero_resultat_donne_bad_request() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({ "results": [], "total_results": 0 }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let err = resolve_one(&http, &config, &QueryKind::Siren("000000000".to_string()))
            .await
            .expect_err("0 resultat doit echouer");

        assert!(matches!(err, AppError::BadRequest(_)));
    }

    #[tokio::test]
    async fn resolve_one_statut_non_2xx_donne_lookup_unavailable() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let err = resolve_one(&http, &config, &QueryKind::Siren("503932568".to_string()))
            .await
            .expect_err("un 503 doit echouer");

        assert!(matches!(err, AppError::CompanyLookupUnavailable));
    }

    #[tokio::test]
    async fn resolve_one_indisponibilite_reseau_donne_lookup_unavailable() {
        // Port mort : l'envoi reseau echoue, comme un timeout.
        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = "http://127.0.0.1:1".to_string();
        let http = reqwest::Client::new();

        let err = resolve_one(&http, &config, &QueryKind::Siren("503932568".to_string()))
            .await
            .expect_err("un port mort doit echouer");

        assert!(matches!(err, AppError::CompanyLookupUnavailable));
    }

    #[tokio::test]
    async fn resolve_one_refuse_un_name() {
        // resolve_one ne resout que des identifiants : un Name est un mauvais usage.
        let config = AppConfig::for_tests();
        let http = reqwest::Client::new();

        let err = resolve_one(&http, &config, &QueryKind::Name("Carrefour".to_string()))
            .await
            .expect_err("un Name doit etre refuse");

        assert!(matches!(err, AppError::BadRequest(_)));
    }

    // ---------------------------------------------------------------------
    // Cas limites SIRET : siege, introuvable, etablissement non-siege.
    // ---------------------------------------------------------------------

    #[tokio::test]
    async fn resolve_one_siret_egal_au_siege_pose_le_contexte_siege() {
        // Le SIRET demande est celui du siege et n'apparait PAS dans
        // matching_etablissements : la resolution doit retomber sur le siege,
        // poser context_is_siege = true et l'adresse du siege.
        let server = MockServer::start().await;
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
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "code_postal": "75015",
                        "libelle_commune": "PARIS",
                        "est_siege": true
                    }
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let company = resolve_one(
            &http,
            &config,
            &QueryKind::Siret("35600000000048".to_string()),
        )
        .await
        .expect("SIRET du siege doit resoudre");

        assert_eq!(company.context_siret.as_deref(), Some("35600000000048"));
        // Un siege qui correspond est par definition le siege.
        assert_eq!(company.context_is_siege, Some(true));
        assert_eq!(
            company.address.as_deref(),
            Some("9 RUE DU COLONEL PIERRE AVIA 75015 PARIS")
        );
    }

    #[tokio::test]
    async fn resolve_one_siret_introuvable_degrade_sans_erreur() {
        // L'entite est renvoyee mais ni matching ni siege ne portent le SIRET
        // demande : degradation gracieuse, on garde le SIRET saisi, is_siege None
        // et l'adresse du siege. Aucune erreur.
        let server = MockServer::start().await;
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
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "code_postal": "75015",
                        "libelle_commune": "PARIS",
                        "est_siege": true
                    },
                    "matching_etablissements": [{
                        "siret": "35600000024221",
                        "adresse": "12 RUE DU PORT 72300 SABLE-SUR-SARTHE",
                        "code_postal": "72300",
                        "libelle_commune": "SABLE-SUR-SARTHE",
                        "est_siege": false,
                        "etat_administratif": "A"
                    }]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        // SIRET demande absent de matching et du siege.
        let company = resolve_one(
            &http,
            &config,
            &QueryKind::Siret("35600000099999".to_string()),
        )
        .await
        .expect("SIRET introuvable doit degrader, pas echouer");

        assert_eq!(company.context_siret.as_deref(), Some("35600000099999"));
        assert_eq!(company.context_is_siege, None);
        // Adresse du siege conservee faute de mieux.
        assert_eq!(
            company.address.as_deref(),
            Some("9 RUE DU COLONEL PIERRE AVIA 75015 PARIS")
        );
    }

    #[tokio::test]
    async fn resolve_one_siret_non_siege_utilise_l_adresse_de_l_etablissement() {
        // L'etablissement vise est dans matching avec est_siege=false et une
        // adresse propre. On verifie que l'adresse de l'etablissement est
        // utilisee et NON celle du siege.
        let server = MockServer::start().await;
        let siege_address = "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS";
        let etab_address = "12 RUE DU PORT 72300 SABLE-SUR-SARTHE";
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
                        "siret": "35600000000048",
                        "adresse": siege_address,
                        "code_postal": "75015",
                        "libelle_commune": "PARIS",
                        "est_siege": true
                    },
                    "matching_etablissements": [{
                        "siret": "35600000024221",
                        "adresse": etab_address,
                        "code_postal": "72300",
                        "libelle_commune": "SABLE-SUR-SARTHE",
                        "est_siege": false,
                        "etat_administratif": "A"
                    }]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let company = resolve_one(
            &http,
            &config,
            &QueryKind::Siret("35600000024221".to_string()),
        )
        .await
        .expect("SIRET non-siege doit resoudre");

        assert_eq!(company.context_is_siege, Some(false));
        assert_eq!(company.address.as_deref(), Some(etab_address));
        // Verification explicite que l'adresse du siege n'a pas ete utilisee.
        assert_ne!(company.address.as_deref(), Some(siege_address));
    }

    // ---------------------------------------------------------------------
    // Cas limites indisponibilite : JSON illisible en 200, autre statut non-2xx.
    // ---------------------------------------------------------------------

    #[tokio::test]
    async fn resolve_one_corps_illisible_en_200_donne_lookup_unavailable() {
        // Statut 200 mais corps qui n'est pas du JSON : la deserialisation
        // echoue, on doit retomber sur CompanyLookupUnavailable (pas un 500).
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_string("pas du json"))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let err = resolve_one(&http, &config, &QueryKind::Siren("503932568".to_string()))
            .await
            .expect_err("un corps illisible doit echouer");

        assert!(matches!(err, AppError::CompanyLookupUnavailable));
    }

    #[tokio::test]
    async fn resolve_one_statut_429_donne_lookup_unavailable() {
        // Rate limit : tout statut non-2xx est traite comme une indisponibilite,
        // pas seulement le 503.
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let err = resolve_one(&http, &config, &QueryKind::Siren("503932568".to_string()))
            .await
            .expect_err("un 429 doit echouer");

        assert!(matches!(err, AppError::CompanyLookupUnavailable));
    }

    // ---------------------------------------------------------------------
    // Cas reel SIREN pur : matching_etablissements vide, parite to_company.
    // ---------------------------------------------------------------------

    #[tokio::test]
    async fn resolve_one_siren_avec_matching_vide_ne_panique_pas() {
        // Une recherche par SIREN pur renvoie un matching_etablissements vide :
        // le Company doit etre correct, sans contexte SIRET, sans panique.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "etat_administratif": "A",
                    "matching_etablissements": [],
                    "siege": {
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "code_postal": "75015",
                        "libelle_commune": "PARIS",
                        "est_siege": true
                    }
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let company = resolve_one(&http, &config, &QueryKind::Siren("356000000".to_string()))
            .await
            .expect("SIREN avec matching vide doit resoudre");

        assert_eq!(company.siren, "356000000");
        assert_eq!(company.context_siret, None);
        assert_eq!(company.context_is_siege, None);
        assert_eq!(
            company.address.as_deref(),
            Some("9 RUE DU COLONEL PIERRE AVIA 75015 PARIS")
        );
    }

    #[tokio::test]
    async fn resolve_one_siren_porte_name_naf_et_size_bucket() {
        // Parite avec to_company : on s'assure que base_company remonte bien
        // name, naf_code et size_bucket (tranche INSEE normalisee).
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    // Tranche INSEE "32" -> bucket ETI (cf. test to_company).
                    "tranche_effectif_salarie": "32",
                    "etat_administratif": "A"
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let company = resolve_one(&http, &config, &QueryKind::Siren("356000000".to_string()))
            .await
            .expect("SIREN doit resoudre");

        assert_eq!(company.name, "LA POSTE");
        assert_eq!(company.naf_code.as_deref(), Some("53.10Z"));
        assert_eq!(company.size_bucket.as_deref(), Some("ETI"));
    }

    // ---------------------------------------------------------------------
    // search_entities : recherche par nom, troncature, indisponibilite.
    // ---------------------------------------------------------------------

    #[tokio::test]
    async fn search_entities_nom_ambigu_renvoie_les_entites_dans_l_ordre_et_tronque() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 42,
                "results": [
                    {
                        "siren": "503932568",
                        "nom_complet": "CARREFOUR",
                        "activite_principale": "68.32A",
                        "etat_administratif": "A",
                        "siege": {
                            "siret": "50393256800010",
                            "adresse": "1 AVENUE DES ECOLES 06110 LE CANNET"
                        }
                    },
                    {
                        "siren": "510761505",
                        "nom_complet": "CARREFOUR (CTIM)",
                        "activite_principale": "68.32A",
                        "etat_administratif": "A"
                    }
                ]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "Carrefour")
            .await
            .expect("nom ambigu doit renvoyer un EntitySearch");

        assert_eq!(search.entities.len(), 2);
        // Ordre preserve.
        assert_eq!(search.entities[0].siren, "503932568");
        assert_eq!(search.entities[1].siren, "510761505");
        assert_eq!(search.total_results, 42);
        assert!(search.truncated);

        // Verifie le mapping des champs d'affichage sur la premiere entite.
        let first = &search.entities[0];
        assert_eq!(first.display_name, "CARREFOUR");
        assert!(first.naf_label.is_some());
        assert_eq!(
            first.siege_address.as_deref(),
            Some("1 AVENUE DES ECOLES 06110 LE CANNET")
        );
    }

    #[tokio::test]
    async fn search_entities_demande_per_page_douze() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .and(query_param("per_page", "12"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "total_results": 1,
                "results": [{ "siren": "503932568", "nom_complet": "CARREFOUR" }]
            })))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "Carrefour")
            .await
            .expect("la requete doit porter per_page=12");

        assert_eq!(search.entities.len(), 1);
    }

    #[tokio::test]
    async fn search_entities_nom_unique_une_entite_non_tronque() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "activite_principale": "53.10Z",
                    "etat_administratif": "A"
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "La Poste")
            .await
            .expect("nom unique doit renvoyer une entite");

        assert_eq!(search.entities.len(), 1);
        assert_eq!(search.entities[0].siren, "356000000");
        assert_eq!(search.total_results, 1);
        assert!(!search.truncated);
    }

    #[tokio::test]
    async fn search_entities_nom_inconnu_renvoie_liste_vide_sans_erreur() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({ "results": [], "total_results": 0 }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "Entreprise Inexistante XYZ")
            .await
            .expect("un nom inconnu ne doit pas etre une erreur");

        assert!(search.entities.is_empty());
        assert_eq!(search.total_results, 0);
        assert!(!search.truncated);
    }

    #[tokio::test]
    async fn search_entities_plafond_dix_mille_marque_tronque() {
        let server = MockServer::start().await;
        // 12 entites mais un total plafonne a 10000 : signal d'ambiguite forte.
        let mut results = Vec::new();
        for i in 0..12 {
            results.push(serde_json::json!({
                "siren": format!("10000000{:01}", i),
                "nom_complet": format!("SOCIETE {}", i),
                "etat_administratif": "A"
            }));
        }
        mount_search(
            &server,
            serde_json::json!({ "total_results": 10000, "results": results }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "Societe")
            .await
            .expect("doit renvoyer un EntitySearch");

        assert_eq!(search.entities.len(), 12);
        assert_eq!(search.total_results, 10000);
        assert!(search.truncated);
    }

    #[tokio::test]
    async fn search_entities_statut_non_2xx_donne_lookup_unavailable() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let result = search_entities(&http, &config, "Carrefour").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    #[tokio::test]
    async fn search_entities_indisponibilite_reseau_donne_lookup_unavailable() {
        // Port mort : l'envoi reseau echoue, comme un timeout.
        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = "http://127.0.0.1:1".to_string();
        let http = reqwest::Client::new();

        let result = search_entities(&http, &config, "Carrefour").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    // ---------------------------------------------------------------------
    // search_entities : cas limites complementaires (T-12-06).
    // JSON illisible en 200, 429, naf_label mixte, ordre, total absent, borne 12.
    // ---------------------------------------------------------------------

    #[tokio::test]
    async fn search_entities_corps_illisible_en_200_donne_lookup_unavailable() {
        // Statut 200 mais corps non-JSON : la deserialisation echoue et doit
        // retomber sur CompanyLookupUnavailable, branche distincte du 503 (echec
        // de desserialisation et non d'envoi ou de statut).
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_string("pas du json"))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let result = search_entities(&http, &config, "Carrefour").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    #[tokio::test]
    async fn search_entities_statut_429_donne_lookup_unavailable() {
        // Rate limit : tout statut non-2xx est traite comme une indisponibilite,
        // pas seulement le 503. Verrouille la regle "tout non-2xx".
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let result = search_entities(&http, &config, "Carrefour").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    #[tokio::test]
    async fn search_entities_naf_label_present_seulement_si_activite_principale() {
        // Dans une meme reponse, une entite avec activite_principale doit avoir
        // un naf_label Some, et une entite sans activite_principale un None.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 2,
                "results": [
                    {
                        "siren": "503932568",
                        "nom_complet": "AVEC NAF",
                        "activite_principale": "68.32A",
                        "etat_administratif": "A"
                    },
                    {
                        "siren": "510761505",
                        "nom_complet": "SANS NAF",
                        "etat_administratif": "A"
                    }
                ]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "test")
            .await
            .expect("doit renvoyer un EntitySearch");

        assert_eq!(search.entities.len(), 2);
        // Entite avec activite_principale : libelle NAF resolu.
        assert!(search.entities[0].naf_label.is_some());
        // Entite sans activite_principale : pas de libelle (l'API ne fournit
        // jamais le libelle en clair).
        assert_eq!(search.entities[1].naf_label, None);
    }

    #[tokio::test]
    async fn search_entities_preserve_l_ordre_de_l_api() {
        // Trois entites de sirens distincts dans un ordre donne : search_entities
        // ne trie pas cote client, l'ordre de l'API est conserve tel quel.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 3,
                "results": [
                    { "siren": "900000003", "nom_complet": "TROISIEME", "etat_administratif": "A" },
                    { "siren": "100000001", "nom_complet": "PREMIER", "etat_administratif": "A" },
                    { "siren": "500000002", "nom_complet": "DEUXIEME", "etat_administratif": "A" }
                ]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "test")
            .await
            .expect("doit renvoyer un EntitySearch");

        // Ordre identique a celui de la reponse de l'API, sans tri par siren.
        let sirens: Vec<&str> = search.entities.iter().map(|e| e.siren.as_str()).collect();
        assert_eq!(sirens, vec!["900000003", "100000001", "500000002"]);
    }

    #[tokio::test]
    async fn search_entities_total_results_absent_avec_entites_donne_zero_non_tronque() {
        // total_results omis du JSON : build_entity_search retombe a 0, donc
        // truncated reste false meme s'il y a des entites (coherence documentee).
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "results": [
                    { "siren": "100000001", "nom_complet": "ALPHA", "etat_administratif": "A" },
                    { "siren": "200000002", "nom_complet": "BETA", "etat_administratif": "A" }
                ]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "test")
            .await
            .expect("doit renvoyer un EntitySearch");

        assert_eq!(search.entities.len(), 2);
        assert_eq!(search.total_results, 0);
        assert!(!search.truncated);
    }

    #[tokio::test]
    async fn search_entities_plafonne_a_douze_cote_serveur() {
        // Garde-fou local (AC 8, revue SUG-01) : si l'API renvoyait plus de 12
        // resultats dans `results` (ici 13), search_entities plafonne a 12 cote
        // serveur, independamment du respect de per_page par l'API. La liste est
        // donc bornee et `truncated` signale l'omission.
        let server = MockServer::start().await;
        let mut results = Vec::new();
        for i in 0..13 {
            results.push(serde_json::json!({
                "siren": format!("90000{:04}", i),
                "nom_complet": format!("SOCIETE {}", i),
                "etat_administratif": "A"
            }));
        }
        mount_search(
            &server,
            serde_json::json!({ "total_results": 13, "results": results }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "Societe")
            .await
            .expect("doit renvoyer un EntitySearch");

        // Plafonnement a 12 entites affichees, le reste est omis et signale.
        assert_eq!(search.entities.len(), 12);
        assert_eq!(search.total_results, 13);
        assert!(search.truncated);
        // L'ordre est preserve : la premiere entite reste la premiere de l'API.
        assert_eq!(search.entities[0].siren, "900000000");
    }

    #[tokio::test]
    async fn search_entities_plafonne_meme_si_total_results_absent() {
        // Cas ou l'API renvoie plus de 12 resultats SANS total_results fiable :
        // le cap local s'applique quand meme et truncated reste vrai grace au
        // nombre de correspondances renvoyees (returned > borne).
        let server = MockServer::start().await;
        let mut results = Vec::new();
        for i in 0..13 {
            results.push(serde_json::json!({
                "siren": format!("90000{:04}", i),
                "nom_complet": format!("SOCIETE {}", i)
            }));
        }
        mount_search(&server, serde_json::json!({ "results": results })).await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let search = search_entities(&http, &config, "Societe")
            .await
            .expect("doit renvoyer un EntitySearch");

        assert_eq!(search.entities.len(), 12);
        assert_eq!(search.total_results, 0);
        assert!(
            search.truncated,
            "13 correspondances capees a 12 doivent marquer tronque"
        );
    }

    // ---------------------------------------------------------------------
    // search_establishments : siege en tete, filtrage actif, dedup, degradation.
    // ---------------------------------------------------------------------

    #[tokio::test]
    async fn search_establishments_siege_en_tete_actifs_seuls_et_dedup() {
        // L'entite (bon siren) a un siege S0 et des matching contenant un actif
        // S1, un ferme S2 ("C") et un doublon du siege S0. Resultat attendu :
        // [siege S0 (is_siege true) EN PREMIER, S1] ; S2 exclu (ferme), S0
        // dedoublonne dans matching.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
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
                            "code_postal": "72120",
                            "libelle_commune": "SAINT-CALAIS",
                            "est_siege": false,
                            "etat_administratif": "C"
                        },
                        {
                            "siret": "35600000000048",
                            "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                            "est_siege": true,
                            "etat_administratif": "A"
                        }
                    ]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("doit renvoyer la liste d'etablissements");

        // Siege en premier, is_siege, puis le seul actif non-siege. S2 et le
        // doublon S0 absents.
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].siret, "35600000000048");
        assert!(list[0].is_siege);
        assert_eq!(list[1].siret, "35600000024221");
        assert!(!list[1].is_siege);
        // S0 n'apparait qu'une fois (deduplication).
        let count_s0 = list.iter().filter(|c| c.siret == "35600000000048").count();
        assert_eq!(count_s0, 1);
    }

    #[tokio::test]
    async fn search_establishments_matching_vide_renvoie_le_siege_seul() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": []
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("matching vide doit degrader sur le siege seul");

        assert_eq!(list.len(), 1);
        assert_eq!(list[0].siret, "35600000000048");
        assert!(list[0].is_siege);
    }

    #[tokio::test]
    async fn search_establishments_tous_les_matching_fermes_renvoie_le_siege_seul() {
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "siret": "35600000000048",
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        { "siret": "35600000024230", "est_siege": false, "etat_administratif": "C" },
                        { "siret": "35600000024249", "est_siege": false, "etat_administratif": "C" }
                    ]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("tous fermes doit degrader sur le siege seul");

        assert_eq!(list.len(), 1);
        assert_eq!(list[0].siret, "35600000000048");
    }

    #[tokio::test]
    async fn search_establishments_selectionne_la_bonne_entite_parmi_les_homonymes() {
        // Deux entites homonymes de sirens differents, chacune avec ses propres
        // etablissements. On verifie que seuls ceux du siren demande remontent et
        // qu'on ne melange pas avec l'autre entite.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 2,
                "results": [
                    {
                        "siren": "111111111",
                        "nom_complet": "ACME",
                        "siege": {
                            "siret": "11111111100001",
                            "adresse": "1 RUE A",
                            "est_siege": true,
                            "etat_administratif": "A"
                        },
                        "matching_etablissements": [
                            { "siret": "11111111100020", "adresse": "20 RUE A", "est_siege": false, "etat_administratif": "A" }
                        ]
                    },
                    {
                        "siren": "222222222",
                        "nom_complet": "ACME",
                        "siege": {
                            "siret": "22222222200001",
                            "adresse": "1 RUE B",
                            "est_siege": true,
                            "etat_administratif": "A"
                        },
                        "matching_etablissements": [
                            { "siret": "22222222200030", "adresse": "30 RUE B", "est_siege": false, "etat_administratif": "A" }
                        ]
                    }
                ]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        // On demande la seconde entite : seuls ses etablissements doivent remonter.
        let list = search_establishments(&http, &config, "222222222", "ACME")
            .await
            .expect("doit selectionner l'entite par siren");

        assert_eq!(list.len(), 2);
        assert_eq!(list[0].siret, "22222222200001");
        assert!(list[0].is_siege);
        assert_eq!(list[1].siret, "22222222200030");
        // Aucun etablissement de la premiere entite ne doit apparaitre.
        assert!(list.iter().all(|c| c.siret.starts_with("22222222")));
    }

    #[tokio::test]
    async fn search_establishments_siren_duplique_prend_la_premiere_entree() {
        // Cas theorique (l'API garantit l'unicite du SIREN, mais on verrouille le
        // comportement de `.find`) : deux entrees `results` portant le MEME siren.
        // On retient la PREMIERE, conformement a `iter().find`.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 2,
                "results": [
                    {
                        "siren": "333333333",
                        "nom_complet": "DOUBLON",
                        "siege": {
                            "siret": "33333333300001",
                            "adresse": "1 RUE PREMIERE",
                            "est_siege": true,
                            "etat_administratif": "A"
                        },
                        "matching_etablissements": []
                    },
                    {
                        "siren": "333333333",
                        "nom_complet": "DOUBLON",
                        "siege": {
                            "siret": "33333333300099",
                            "adresse": "99 RUE SECONDE",
                            "est_siege": true,
                            "etat_administratif": "A"
                        },
                        "matching_etablissements": []
                    }
                ]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "333333333", "DOUBLON")
            .await
            .expect("doit resoudre la liste");

        // La premiere entree gagne : son siege (SIRET ...00001), pas le second.
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].siret, "33333333300001");
    }

    #[tokio::test]
    async fn search_establishments_entite_introuvable_renvoie_vide_sans_erreur() {
        // Aucun result ne porte le siren demande (homonyme non remonte) :
        // degradation, Vec vide, pas d'erreur.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "999999999",
                    "nom_complet": "AUTRE ENTITE",
                    "siege": {
                        "siret": "99999999900001",
                        "est_siege": true,
                        "etat_administratif": "A"
                    }
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "INTROUVABLE")
            .await
            .expect("entite introuvable n'est pas une erreur");

        assert!(list.is_empty());
    }

    #[tokio::test]
    async fn search_establishments_siege_sans_siret_renvoie_les_matching_actifs() {
        // Siege present mais sans SIRET (non injectable) : la liste est composee
        // des seuls matching actifs, sans siege en tete.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        { "siret": "35600000024221", "adresse": "12 RUE DU PORT", "est_siege": false, "etat_administratif": "A" },
                        { "siret": "35600000024230", "est_siege": false, "etat_administratif": "C" }
                    ]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("siege sans siret doit lister les matching actifs");

        // Pas de siege injectable, seul l'actif S1 remonte (S2 ferme exclu).
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].siret, "35600000024221");
        assert!(!list[0].is_siege);
    }

    #[tokio::test]
    async fn search_establishments_demande_limite_matching_cent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .and(query_param("limite_matching_etablissements", "100"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "siret": "35600000000048",
                        "est_siege": true,
                        "etat_administratif": "A"
                    }
                }]
            })))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("la requete doit porter limite_matching_etablissements=100");

        assert_eq!(list.len(), 1);
    }

    #[tokio::test]
    async fn search_establishments_statut_503_donne_lookup_unavailable() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let result = search_establishments(&http, &config, "356000000", "LA POSTE").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    #[tokio::test]
    async fn search_establishments_statut_429_donne_lookup_unavailable() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let result = search_establishments(&http, &config, "356000000", "LA POSTE").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    #[tokio::test]
    async fn search_establishments_indisponibilite_reseau_donne_lookup_unavailable() {
        // Port mort : l'envoi reseau echoue, comme un timeout.
        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = "http://127.0.0.1:1".to_string();
        let http = reqwest::Client::new();

        let result = search_establishments(&http, &config, "356000000", "LA POSTE").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    #[tokio::test]
    async fn search_establishments_corps_illisible_en_200_donne_lookup_unavailable() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_string("pas du json"))
            .mount(&server)
            .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let result = search_establishments(&http, &config, "356000000", "LA POSTE").await;

        assert!(matches!(result, Err(AppError::CompanyLookupUnavailable)));
    }

    // ---------------------------------------------------------------------
    // search_establishments : cas limites complementaires (renfort T-12-07).
    // matching sans siret, entite en 3e position, aucun etablissement
    // exploitable, dedup siege vs matching, ordre des actifs preserve.
    // ---------------------------------------------------------------------

    #[tokio::test]
    async fn search_establishments_exclut_un_matching_sans_siret() {
        // Un matching actif SANS siret ne doit pas se glisser dans la liste
        // (non selectionnable), l'autre actif avec siret reste. Verifie le
        // chemin complet (transport plus build).
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "siret": "35600000000048",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        { "adresse": "adresse sans siret", "est_siege": false, "etat_administratif": "A" },
                        { "siret": "35600000024221", "adresse": "12 RUE DU PORT", "est_siege": false, "etat_administratif": "A" }
                    ]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("doit renvoyer la liste sans l'element sans siret");

        // Siege plus l'unique matching avec siret : aucun element vide ne passe.
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].siret, "35600000000048");
        assert_eq!(list[1].siret, "35600000024221");
        assert!(list.iter().all(|c| !c.siret.is_empty()));
    }

    #[tokio::test]
    async fn search_establishments_selectionne_l_entite_en_troisieme_position() {
        // L'entite cible n'est ni la 1re ni la 2e de results mais la 3e : la
        // selection par siren la retrouve quand meme et ne prend que SES
        // etablissements.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 3,
                "results": [
                    {
                        "siren": "111111111",
                        "nom_complet": "ACME",
                        "siege": { "siret": "11111111100001", "est_siege": true, "etat_administratif": "A" },
                        "matching_etablissements": [
                            { "siret": "11111111100020", "est_siege": false, "etat_administratif": "A" }
                        ]
                    },
                    {
                        "siren": "222222222",
                        "nom_complet": "ACME",
                        "siege": { "siret": "22222222200001", "est_siege": true, "etat_administratif": "A" },
                        "matching_etablissements": [
                            { "siret": "22222222200030", "est_siege": false, "etat_administratif": "A" }
                        ]
                    },
                    {
                        "siren": "333333333",
                        "nom_complet": "ACME",
                        "siege": { "siret": "33333333300001", "est_siege": true, "etat_administratif": "A" },
                        "matching_etablissements": [
                            { "siret": "33333333300040", "est_siege": false, "etat_administratif": "A" }
                        ]
                    }
                ]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "333333333", "ACME")
            .await
            .expect("doit retrouver l'entite en 3e position");

        assert_eq!(list.len(), 2);
        assert_eq!(list[0].siret, "33333333300001");
        assert!(list[0].is_siege);
        assert_eq!(list[1].siret, "33333333300040");
        // Aucun etablissement des deux premieres entites.
        assert!(list.iter().all(|c| c.siret.starts_with("33333333")));
    }

    #[tokio::test]
    async fn search_establishments_entite_trouvee_mais_aucun_etablissement_donne_vide() {
        // L'entite est bien selectionnee (bon siren) mais siege sans siret ET
        // matching tous fermes : Ok(vec![]) (liste vide), pas d'erreur.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "adresse": "9 RUE DU COLONEL PIERRE AVIA 75015 PARIS",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        { "siret": "35600000024230", "est_siege": false, "etat_administratif": "C" },
                        { "siret": "35600000024249", "est_siege": false, "etat_administratif": "C" }
                    ]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("aucun etablissement exploitable n'est pas une erreur");

        assert!(list.is_empty());
    }

    #[tokio::test]
    async fn search_establishments_dedup_siege_prime_sur_la_version_matching() {
        // Le SIRET du siege apparait aussi dans matching, actif, mais avec
        // est_siege=false. Apres dedup : une seule occurrence du SIRET du siege,
        // c'est la version siege (is_siege true) qui ouvre la liste, pas la
        // version matching (qui aurait is_siege false).
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "siret": "35600000000048",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        { "siret": "35600000000048", "est_siege": false, "etat_administratif": "A" },
                        { "siret": "35600000024221", "est_siege": false, "etat_administratif": "A" }
                    ]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("doit dedoublonner le siege");

        assert_eq!(list.len(), 2);
        let count_siege = list.iter().filter(|c| c.siret == "35600000000048").count();
        assert_eq!(count_siege, 1);
        // C'est bien la version siege en tete (is_siege true), pas la version
        // matching (est_siege false).
        assert_eq!(list[0].siret, "35600000000048");
        assert!(list[0].is_siege);
        assert_eq!(list[1].siret, "35600000024221");
    }

    #[tokio::test]
    async fn search_establishments_preserve_l_ordre_des_matching_actifs() {
        // Plusieurs actifs S1, S3, S5 dans cet ordre dans la reponse : meme ordre
        // apres le siege, sans tri cote client. Un ferme intercale est exclu sans
        // perturber l'ordre des actifs.
        let server = MockServer::start().await;
        mount_search(
            &server,
            serde_json::json!({
                "total_results": 1,
                "results": [{
                    "siren": "356000000",
                    "nom_complet": "LA POSTE",
                    "siege": {
                        "siret": "35600000000048",
                        "est_siege": true,
                        "etat_administratif": "A"
                    },
                    "matching_etablissements": [
                        { "siret": "35600000000101", "est_siege": false, "etat_administratif": "A" },
                        { "siret": "35600000000202", "est_siege": false, "etat_administratif": "C" },
                        { "siret": "35600000000303", "est_siege": false, "etat_administratif": "A" },
                        { "siret": "35600000000505", "est_siege": false, "etat_administratif": "A" }
                    ]
                }]
            }),
        )
        .await;

        let mut config = AppConfig::for_tests();
        config.recherche_entreprises_base = server.uri();
        let http = reqwest::Client::new();

        let list = search_establishments(&http, &config, "356000000", "LA POSTE")
            .await
            .expect("doit preserver l'ordre des actifs");

        let sirets: Vec<&str> = list.iter().map(|c| c.siret.as_str()).collect();
        assert_eq!(
            sirets,
            vec![
                "35600000000048",
                "35600000000101",
                "35600000000303",
                "35600000000505"
            ]
        );
    }
}
