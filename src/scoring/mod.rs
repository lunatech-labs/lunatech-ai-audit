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

pub struct Recommendations {
    pub thirty_days: Vec<String>,
    pub sixty_days: Vec<String>,
    pub ninety_days: Vec<String>,
}

/// Stub V1 : on retourne des recommandations placeholders.
/// V1.1 chargera data/recommendations.json et choisira les recos en fonction des dimensions faibles.
pub fn recommendations(_assessment: &Assessment, score: &Score) -> Recommendations {
    let mut thirty = Vec::new();
    let mut sixty = Vec::new();
    let mut ninety = Vec::new();

    if score.by_dimension.strategy < 50.0 {
        thirty.push("Réunir un comité de pilotage AI avec un sponsor COMEX et rédiger une roadmap à 12 mois.".into());
    }
    if score.by_dimension.data < 50.0 {
        thirty.push(
            "Cartographier les 3 jeux de données critiques pour votre premier use case.".into(),
        );
    }
    if score.by_dimension.talent < 50.0 {
        sixty.push("Recruter ou former 1 référent AI interne (formation Lunatech AI Foundations, 5 jours).".into());
    }
    if score.by_dimension.governance < 50.0 {
        sixty.push(
            "Adopter une charte d'usage AI alignée NIST AI RMF et démarrer la conformité AI Act."
                .into(),
        );
    }
    if score.by_dimension.infrastructure < 50.0 {
        ninety.push(
            "Déployer un environnement MLOps minimal (Hugging Face / MLflow + GitHub Actions)."
                .into(),
        );
    }
    ninety.push("Livrer un POC mesurable du cas d'usage prioritaire avec metric de succès business définie.".into());

    Recommendations {
        thirty_days: thirty,
        sixty_days: sixty,
        ninety_days: ninety,
    }
}
