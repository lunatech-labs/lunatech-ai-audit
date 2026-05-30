//! API Sirene (INSEE).
//! Doc : https://portail-api.insee.fr/catalog/api/api-sirene/3.11

use crate::{config::AppConfig, error::AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct SireneData {
    pub siren: String,
    pub denomination: Option<String>,
    pub naf_code: Option<String>,
    pub size_bucket: Option<String>,
    pub created_year: Option<u16>,
    pub website: Option<String>,
}

pub async fn lookup(
    http: &reqwest::Client,
    config: &AppConfig,
    siren: &str,
) -> AppResult<SireneData> {
    let url = format!("{}/siret", config.insee_api_base);
    let mut req = http.get(&url).query(&[("q", format!("siren:{}", siren))]);
    if let Some(key) = &config.insee_api_key {
        req = req.header("X-INSEE-Api-Key-Integration", key);
    }
    let resp: serde_json::Value = req.send().await?.json().await?;

    // Parsing tolérant (le format INSEE est verbeux et imbriqué).
    let unite = resp
        .pointer("/etablissements/0/uniteLegale")
        .cloned()
        .unwrap_or_default();
    Ok(SireneData {
        siren: siren.to_string(),
        denomination: unite
            .get("denominationUniteLegale")
            .and_then(|v| v.as_str())
            .map(String::from),
        naf_code: unite
            .get("activitePrincipaleUniteLegale")
            .and_then(|v| v.as_str())
            .map(String::from),
        size_bucket: unite
            .get("trancheEffectifsUniteLegale")
            .and_then(|v| v.as_str())
            .map(String::from),
        created_year: unite
            .get("dateCreationUniteLegale")
            .and_then(|v| v.as_str())
            .and_then(|s| s.get(..4))
            .and_then(|y| y.parse().ok()),
        website: None,
    })
}
