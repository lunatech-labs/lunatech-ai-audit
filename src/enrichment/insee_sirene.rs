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
    Ok(parse_unite(siren, &unite))
}

/// Extrait un `SireneData` depuis l'objet `uniteLegale` brut de l'API Sirene.
///
/// Le `size_bucket` est normalise via `tranche_to_bucket` : il contient donc
/// un bucket simplifie (`TPE`, `PE`, `ME`, `ETI`, `GE`) ou `None` si le code
/// INSEE est absent, vaut "NN" ou est inconnu.
fn parse_unite(siren: &str, unite: &serde_json::Value) -> SireneData {
    SireneData {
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
            .and_then(crate::enrichment::tranche_to_bucket),
        created_year: unite
            .get("dateCreationUniteLegale")
            .and_then(|v| v.as_str())
            .and_then(|s| s.get(..4))
            .and_then(|y| y.parse().ok()),
        website: None,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_unite;
    use serde_json::json;

    #[test]
    fn parse_unite_normalise_la_tranche_connue() {
        let unite = json!({ "trancheEffectifsUniteLegale": "21" });
        assert_eq!(
            parse_unite("123456789", &unite).size_bucket.as_deref(),
            Some("ME")
        );
    }

    #[test]
    fn parse_unite_renvoie_none_sur_tranche_non_renseignee() {
        let unite = json!({ "trancheEffectifsUniteLegale": "NN" });
        assert_eq!(parse_unite("123456789", &unite).size_bucket, None);
    }

    #[test]
    fn parse_unite_renvoie_none_sur_tranche_absente() {
        let unite = json!({});
        assert_eq!(parse_unite("123456789", &unite).size_bucket, None);
    }
}
