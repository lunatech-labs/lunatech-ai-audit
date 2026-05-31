//! Clients pour les APIs publiques d'enrichissement.
//!
//! Tous les modules suivent le même pattern :
//!   - une fonction async qui prend `&reqwest::Client`, `&AppConfig` et le paramètre métier
//!   - retourne `AppResult<T>` où T est un type sérialisable
//!   - timeout, dégradation gracieuse, logs structurés
//!
//! Voir docs/PUBLIC_DATA_SOURCES.md pour le détail des endpoints.

pub mod bodacc;
pub mod france_travail;
pub mod github;
// Detection d'entree (SIREN/SIRET/nom). Branchee dans start_audit a partir de
// T-12-05 (resolve_one) et T-12-09 (dispatch) ; dead_code tolere d'ici la.
#[allow(dead_code)]
pub mod input;
pub mod insee_sirene;
// Les structs d'affichage et conversions de la spec 12 (EntityChoice, EntitySearch,
// EstablishmentChoice, to_entity_choice, build_entity_search, ...) sont consommees
// par resolve_one/search_entities/search_establishments a partir de T-12-05 a T-12-07 ;
// dead_code tolere d'ici la. La fonction find existante reste utilisee.
#[allow(dead_code)]
pub mod recherche_entreprises;
pub mod website_scraper;

/// Normalise un code de tranche d'effectif INSEE vers un bucket simplifie.
///
/// Mappe la nomenclature INSEE des tranches d'effectif salarie
/// (`trancheEffectifsUniteLegale` / `tranche_effectif_salarie`) vers les
/// buckets utilises en aval : `TPE`, `PE`, `ME`, `ETI`, `GE`.
///
/// Retourne `None` pour les codes inconnus, le code "NN" (effectif non renseigne)
/// ou une chaine vide, afin de respecter la degradation gracieuse.
pub(crate) fn tranche_to_bucket(insee_code: &str) -> Option<String> {
    let bucket = match insee_code {
        // Moins de 10 salaries.
        "00" | "01" | "02" | "03" => "TPE",
        // 10 a 49 salaries.
        "11" | "12" => "PE",
        // 50 a 249 salaries.
        "21" | "22" | "31" => "ME",
        // 250 a 4999 salaries.
        "32" | "41" | "42" | "51" => "ETI",
        // 5000 salaries et plus.
        "52" | "53" => "GE",
        // "NN", chaine vide ou code inconnu : effectif non exploitable.
        _ => return None,
    };
    Some(bucket.to_string())
}

#[cfg(test)]
mod tests {
    use super::tranche_to_bucket;

    #[test]
    fn tranche_to_bucket_mappe_chaque_palier() {
        assert_eq!(tranche_to_bucket("00").as_deref(), Some("TPE"));
        assert_eq!(tranche_to_bucket("01").as_deref(), Some("TPE"));
        assert_eq!(tranche_to_bucket("03").as_deref(), Some("TPE"));
        assert_eq!(tranche_to_bucket("11").as_deref(), Some("PE"));
        assert_eq!(tranche_to_bucket("12").as_deref(), Some("PE"));
        assert_eq!(tranche_to_bucket("21").as_deref(), Some("ME"));
        assert_eq!(tranche_to_bucket("22").as_deref(), Some("ME"));
        assert_eq!(tranche_to_bucket("31").as_deref(), Some("ME"));
        assert_eq!(tranche_to_bucket("32").as_deref(), Some("ETI"));
        assert_eq!(tranche_to_bucket("41").as_deref(), Some("ETI"));
        assert_eq!(tranche_to_bucket("51").as_deref(), Some("ETI"));
        assert_eq!(tranche_to_bucket("52").as_deref(), Some("GE"));
        assert_eq!(tranche_to_bucket("53").as_deref(), Some("GE"));
    }

    #[test]
    fn tranche_to_bucket_retourne_none_sur_code_non_exploitable() {
        assert_eq!(tranche_to_bucket("NN"), None);
        assert_eq!(tranche_to_bucket(""), None);
        assert_eq!(tranche_to_bucket("99"), None);
    }
}
