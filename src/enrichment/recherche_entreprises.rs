//! API Recherche d'Entreprises (data.gouv.fr).
//! Identification d'une entreprise à partir d'un SIREN ou d'un nom.
//! Doc : https://api.gouv.fr/documentation/api-recherche-entreprises

use crate::{
    config::AppConfig,
    error::{AppError, AppResult},
    models::Company,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct ApiResponse {
    results: Vec<ApiResult>,
}

#[derive(Deserialize)]
struct ApiResult {
    siren: String,
    nom_complet: Option<String>,
    nom_raison_sociale: Option<String>,
    activite_principale: Option<String>,
    tranche_effectif_salarie: Option<String>,
    siege: Option<Siege>,
}

#[derive(Deserialize)]
struct Siege {
    adresse: Option<String>,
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
    }
}

#[cfg(test)]
mod tests {
    use super::{to_company, ApiResult};

    fn base_result() -> ApiResult {
        ApiResult {
            siren: "123456789".to_string(),
            nom_complet: Some("Acme".to_string()),
            nom_raison_sociale: None,
            activite_principale: None,
            tranche_effectif_salarie: None,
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
}
