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

    Ok(Company {
        siren: first.siren,
        name: first
            .nom_complet
            .or(first.nom_raison_sociale)
            .unwrap_or_else(|| query.to_string()),
        naf_code: first.activite_principale,
        size_bucket: first.tranche_effectif_salarie,
        website: None,
        address: first.siege.and_then(|s| s.adresse),
        created_year: None,
    })
}
