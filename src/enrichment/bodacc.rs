//! BODACC : annonces légales (modifications, levées, procédures collectives).

use crate::{config::AppConfig, error::AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct BodaccSignals {
    pub recent_announcements: u32,
    pub has_procedure_collective: bool,
    pub has_capital_increase: bool,
}

pub async fn recent_for(
    http: &reqwest::Client,
    config: &AppConfig,
    siren: &str,
) -> AppResult<BodaccSignals> {
    let url = format!("{}/search", config.bodacc_base);
    let resp = http
        .get(&url)
        .query(&[
            ("dataset", "annonces-commerciales"),
            ("q", siren),
            ("rows", "20"),
            ("sort", "-dateparution"),
        ])
        .send()
        .await;

    let json: serde_json::Value = match resp {
        Ok(r) => r.json().await.unwrap_or_else(|_| serde_json::json!({})),
        Err(_) => return Ok(BodaccSignals::default()),
    };

    let records = json
        .get("records")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut sig = BodaccSignals {
        recent_announcements: records.len() as u32,
        ..Default::default()
    };

    for r in &records {
        let kind = r
            .pointer("/fields/familleavis_lib")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if kind.contains("Procédure") || kind.contains("procedure") {
            sig.has_procedure_collective = true;
        }
        if kind.contains("Modification") {
            sig.has_capital_increase = true;
        }
    }

    Ok(sig)
}
