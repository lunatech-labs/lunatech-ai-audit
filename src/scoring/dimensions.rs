//! Calcul des 6 dimensions à partir des réponses et des signaux externes.

use crate::models::DimensionScores;

/// Score déclaré à partir des réponses au questionnaire (Q3 à Q11).
pub fn from_answers(answers: &serde_json::Value) -> DimensionScores {
    DimensionScores {
        strategy: avg(&[
            slider_to_score(answers, "q3_stage"),
            slider_to_score(answers, "q4_roadmap"),
            slider_to_score(answers, "q10_budget"),
        ]),
        data: slider_to_score(answers, "q5_data"),
        infrastructure: checkbox_score(answers, "q6_stack", 5),
        talent: slider_to_score(answers, "q7_talents"),
        governance: checkbox_score(answers, "q8_governance", 5),
        culture: slider_to_score(answers, "q9_culture"),
    }
}

/// Score externe basé sur les signaux d'enrichissement.
/// V1 simple, calé sur des seuils. Voir docs/PUBLIC_DATA_SOURCES.md.
pub fn from_external_signals(enrichment: &serde_json::Value) -> DimensionScores {
    let mut s = DimensionScores::default();

    // Talent : nombre d'offres data/AI sur France Travail
    if let Some(ft) = enrichment.get("france_travail").and_then(|v| v.as_object()) {
        let count = ft
            .get("ai_offers_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        s.talent = match count {
            0 => 20.0,
            1..=2 => 40.0,
            3..=5 => 65.0,
            6..=10 => 80.0,
            _ => 95.0,
        };
    }

    // Culture + Infrastructure : GitHub
    if let Some(gh) = enrichment.get("github").and_then(|v| v.as_object()) {
        let repos = gh.get("repos_count").and_then(|v| v.as_u64()).unwrap_or(0);
        let active = gh
            .get("recent_commits")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let ai_repos = gh
            .get("ai_related_repos")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        s.culture = (repos.min(20) as f32 * 3.0 + if active { 20.0 } else { 0.0 }).min(100.0);
        s.infrastructure = (ai_repos.min(10) as f32 * 8.0 + 20.0).min(100.0);
    }

    // Stratégie : signaux INPI (brevets AI) + BODACC (levées récentes)
    if let Some(inpi_ai) = enrichment.get("inpi_ai_patents").and_then(|v| v.as_u64()) {
        if inpi_ai > 0 {
            s.strategy = (s.strategy + 30.0).min(100.0);
        }
    }

    // Données + Culture : scraping site web
    if let Some(web) = enrichment.get("website").and_then(|v| v.as_object()) {
        let mentions_ai = web
            .get("mentions_ai")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let has_tech_blog = web
            .get("has_tech_blog")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if mentions_ai {
            s.data = (s.data + 20.0).min(100.0);
        }
        if has_tech_blog {
            s.culture = (s.culture + 15.0).min(100.0);
        }
    }

    s
}

fn avg(values: &[f32]) -> f32 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f32>() / values.len() as f32
    }
}

fn slider_to_score(answers: &serde_json::Value, key: &str) -> f32 {
    let v = answers.get(key).and_then(|v| v.as_i64()).unwrap_or(0);
    // Slider 1 à 5 -> 0, 25, 50, 75, 100
    match v {
        1 => 0.0,
        2 => 25.0,
        3 => 50.0,
        4 => 75.0,
        5 => 100.0,
        _ => 0.0,
    }
}

fn checkbox_score(answers: &serde_json::Value, key: &str, max_checks: usize) -> f32 {
    let count = answers
        .get(key)
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    (count.min(max_checks) as f32) * (100.0 / max_checks as f32)
}
