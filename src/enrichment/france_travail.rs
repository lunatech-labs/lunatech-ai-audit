//! API France Travail (offres d'emploi).
//! Doc : https://francetravail.io/produits-partages/catalogue/offres-emploi

use crate::{config::AppConfig, error::AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct FranceTravailSignals {
    pub total_offers: u32,
    pub ai_offers_count: u32,
    pub data_offers_count: u32,
    pub keywords_found: Vec<String>,
}

const AI_KEYWORDS: &[&str] = &[
    "machine learning",
    "deep learning",
    "data scientist",
    "ml engineer",
    "ai engineer",
    "intelligence artificielle",
    "llm",
    "rag",
    "mlops",
    "natural language processing",
    "nlp",
    "computer vision",
];

pub async fn offers_for(
    http: &reqwest::Client,
    config: &AppConfig,
    siret_or_siren: &str,
) -> AppResult<FranceTravailSignals> {
    // V1 : sans OAuth, on retourne un stub à 0 si les credentials sont absents.
    // V1.1 : implémenter le flow OAuth2 client_credentials et requêter /offres/search.

    if config.france_travail_client_id.is_none() {
        return Ok(FranceTravailSignals::default());
    }

    // TODO : implémenter le flow OAuth + appel API. Squelette ci-dessous.
    let _ = (http, siret_or_siren);
    tracing::debug!("France Travail enrichment : OAuth flow non implémenté en V1");
    Ok(FranceTravailSignals {
        total_offers: 0,
        ai_offers_count: 0,
        data_offers_count: 0,
        keywords_found: vec![],
    })
}

#[allow(dead_code)]
fn count_ai_keywords(description: &str) -> usize {
    let lower = description.to_lowercase();
    AI_KEYWORDS.iter().filter(|k| lower.contains(*k)).count()
}
