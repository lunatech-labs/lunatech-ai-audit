//! API Recherche d'Entreprises (data.gouv.fr).
//! Identification d'une entreprise à partir d'un SIREN ou d'un nom.
//! Doc : https://api.gouv.fr/documentation/api-recherche-entreprises

use crate::{
    config::AppConfig,
    error::{AppError, AppResult},
    i18n::Locale,
    models::Company,
};
use serde::Deserialize;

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
    let entities: Vec<EntityChoice> = resp
        .results
        .iter()
        .map(|r| to_entity_choice(r, locale))
        .collect();
    let total_results = resp.total_results.unwrap_or(0);
    let truncated = total_results as usize > entities.len();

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

    Ok(to_company(first, query))
}

/// Convertit un resultat de l'API Recherche d'Entreprises en `Company`.
///
/// Le `size_bucket` est normalise via `tranche_to_bucket` : la valeur brute
/// `tranche_effectif_salarie` suit la nomenclature INSEE des tranches
/// d'effectif, identique a celle de l'API Sirene.
fn to_company(result: ApiResult, query: &str) -> Company {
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
        // Contexte d'etablissement non determine par cette conversion generique.
        // resolve_one (T-12-05) le renseigne pour une entree de type SIRET.
        context_siret: None,
        context_is_siege: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_entity_search, matching_to_establishment, siege_to_establishment, to_company,
        ApiResponse, ApiResult, MatchingEtablissement, Siege,
    };
    use crate::i18n::Locale;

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
    fn to_company_normalise_la_tranche_connue() {
        let result = ApiResult {
            tranche_effectif_salarie: Some("32".to_string()),
            ..base_result()
        };
        assert_eq!(to_company(result, "q").size_bucket.as_deref(), Some("ETI"));
    }

    #[test]
    fn to_company_renvoie_none_sur_tranche_non_exploitable() {
        let result = ApiResult {
            tranche_effectif_salarie: Some("NN".to_string()),
            ..base_result()
        };
        assert_eq!(to_company(result, "q").size_bucket, None);

        let absent = base_result();
        assert_eq!(to_company(absent, "q").size_bucket, None);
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
}
