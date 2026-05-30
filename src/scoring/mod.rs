//! Moteur de scoring.
//!
//! Formule globale (voir docs/SCORING.md) :
//!   score_global = 0.4 × score_externes + 0.4 × score_self + 0.2 × score_usecase
//!
//! Références :
//!   - Cisco AI Readiness Index 2025 (6 piliers)
//!   - Bruton et al. 2023 (AI-CAM, 5 niveaux)
//!   - AlSheibani 2024 (facteurs de readiness)

pub mod benchmark;
pub mod dimensions;
pub mod recommendations;

// Effort est reexporte par anticipation : consomme par ReportData en T-01-07.
#[allow(unused_imports)]
pub use recommendations::{recommendations, ActionItem, Effort, Recommendations};

use crate::models::{Assessment, DimensionScores, MaturityLevel, Score};

/// Calcul du score complet à partir d'un audit.
pub fn compute(assessment: &Assessment) -> Score {
    let declared = dimensions::from_answers(&assessment.answers);
    let external = dimensions::from_external_signals(&assessment.enrichment);

    // Mix 60% déclaré / 40% externe pour chaque dimension
    let mixed = DimensionScores {
        strategy: mix(declared.strategy, external.strategy, 0.6),
        data: mix(declared.data, external.data, 0.6),
        infrastructure: mix(declared.infrastructure, external.infrastructure, 0.6),
        talent: mix(declared.talent, external.talent, 0.6),
        governance: mix(declared.governance, external.governance, 0.6),
        culture: mix(declared.culture, external.culture, 0.6),
    };

    let score_self = weighted_avg(&mixed);
    let score_external = weighted_avg(&external);
    let score_usecase = use_case_feasibility(&assessment.answers);

    let global = 0.4 * score_external + 0.4 * score_self + 0.2 * score_usecase;

    Score {
        global,
        level: MaturityLevel::from_score(global),
        by_dimension: mixed,
        gap_perception: score_self - score_external,
        score_self,
        score_external,
        score_usecase,
    }
}

fn mix(declared: f32, external: f32, declared_weight: f32) -> f32 {
    declared_weight * declared + (1.0 - declared_weight) * external
}

/// Pondération des 6 dimensions Cisco (voir docs/SCORING.md).
fn weighted_avg(d: &DimensionScores) -> f32 {
    0.20 * d.strategy
        + 0.20 * d.data
        + 0.15 * d.infrastructure
        + 0.20 * d.talent
        + 0.10 * d.governance
        + 0.15 * d.culture
}

/// Score de faisabilité du cas d'usage prioritaire (Q12 à Q15).
fn use_case_feasibility(answers: &serde_json::Value) -> f32 {
    let sponsor = answers
        .get("q14_sponsor")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let data_ready = answers
        .get("q13_data")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let horizon = answers
        .get("q15_horizon")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let s_sponsor = match sponsor {
        "comex" => 100.0,
        "directeur" => 75.0,
        "en_discussion" => 40.0,
        _ => 0.0,
    };
    let s_data = match data_ready {
        "propres" => 100.0,
        "a_nettoyer" => 70.0,
        "partielles" => 40.0,
        "a_collecter" => 10.0,
        _ => 0.0,
    };
    let s_horizon = match horizon {
        "moins_3" | "3_6" => 80.0,
        "6_12" => 70.0,
        "plus_12" => 50.0,
        _ => 30.0,
    };

    0.30 * s_sponsor + 0.30 * s_data + 0.25 * s_horizon + 0.15 * 50.0 // 50 par défaut sur l'adéquation type
}
