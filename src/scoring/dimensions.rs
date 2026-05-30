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

/// Score neutre attribué à un slider absent ou hors échelle 1 à 5.
///
/// Milieu de l'échelle 0 à 100, conforme à la dégradation gracieuse : une
/// réponse manquante ne pénalise pas (ne tombe pas à 0).
const NEUTRAL_SCORE: f32 = 50.0;

/// Convertit un slider 1 à 5 en score 0/25/50/75/100.
///
/// Tolérant au type : accepte un entier JSON ou une chaîne numérique (filet
/// de sécurité pour les réponses persistées en chaîne par d'anciens audits).
/// Valeur absente ou hors échelle 1 à 5 : score neutre (50.0).
fn slider_to_score(answers: &serde_json::Value, key: &str) -> f32 {
    let v = answers.get(key).and_then(|val| {
        val.as_i64()
            .or_else(|| val.as_str().and_then(|s| s.parse::<i64>().ok()))
    });
    match v {
        Some(1) => 0.0,
        Some(2) => 25.0,
        Some(3) => 50.0,
        Some(4) => 75.0,
        Some(5) => 100.0,
        _ => NEUTRAL_SCORE,
    }
}

/// Score proportionnel au nombre de cases cochées, plafonné à `max_checks`.
///
/// Tolérant au type : un tableau JSON (compte les éléments), une chaîne unique
/// non vide (une case cochée) ou une valeur absente (zéro case).
fn checkbox_score(answers: &serde_json::Value, key: &str, max_checks: usize) -> f32 {
    let count = match answers.get(key) {
        Some(serde_json::Value::Array(a)) => a.len(),
        Some(serde_json::Value::String(s)) if !s.is_empty() => 1,
        _ => 0,
    };
    (count.min(max_checks) as f32) * (100.0 / max_checks as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slider_accepte_entier() {
        let answers = json!({ "q3_stage": 4 });
        assert_eq!(slider_to_score(&answers, "q3_stage"), 75.0);
    }

    #[test]
    fn slider_accepte_chaine_numerique() {
        // Coeur du bug : valeur persistée en chaîne.
        let answers = json!({ "q3_stage": "4" });
        assert_eq!(slider_to_score(&answers, "q3_stage"), 75.0);
    }

    #[test]
    fn slider_absent_est_neutre() {
        let answers = json!({});
        assert_eq!(slider_to_score(&answers, "q3_stage"), 50.0);
    }

    #[test]
    fn slider_hors_echelle_est_neutre() {
        assert_eq!(slider_to_score(&json!({ "k": 0 }), "k"), 50.0);
        assert_eq!(slider_to_score(&json!({ "k": 9 }), "k"), 50.0);
        assert_eq!(slider_to_score(&json!({ "k": "x" }), "k"), 50.0);
    }

    #[test]
    fn checkbox_tableau_proportionnel() {
        let answers = json!({ "q6_stack": ["a", "b", "c"] });
        assert_eq!(checkbox_score(&answers, "q6_stack", 5), 60.0);
    }

    #[test]
    fn checkbox_chaine_unique_vaut_une_case() {
        let answers = json!({ "q6_stack": "cloud" });
        assert_eq!(checkbox_score(&answers, "q6_stack", 5), 20.0);
    }

    #[test]
    fn checkbox_absent_est_zero() {
        let answers = json!({});
        assert_eq!(checkbox_score(&answers, "q6_stack", 5), 0.0);
    }

    #[test]
    fn slider_chaine_hors_echelle_est_neutre() {
        // Critere 6 et risque "slider hors echelle" de la spec : une valeur
        // numerique en chaine mais hors de l'echelle 1 a 5 tombe sur le neutre
        // 50.0, pas sur 0 (qui correspondrait au niveau 1).
        assert_eq!(slider_to_score(&json!({ "k": "0" }), "k"), NEUTRAL_SCORE);
        assert_eq!(slider_to_score(&json!({ "k": "6" }), "k"), NEUTRAL_SCORE);
        assert_eq!(slider_to_score(&json!({ "k": "-1" }), "k"), NEUTRAL_SCORE);
    }

    #[test]
    fn checkbox_plus_de_cases_score_plus_eleve() {
        // Monotonie : plus de cases cochees -> score superieur ou egal,
        // jusqu'au plafond max_checks (critere 2).
        let s1 = checkbox_score(&json!({ "k": ["a"] }), "k", 5);
        let s3 = checkbox_score(&json!({ "k": ["a", "b", "c"] }), "k", 5);
        let s5 = checkbox_score(&json!({ "k": ["a", "b", "c", "d", "e"] }), "k", 5);
        assert!(
            s1 < s3 && s3 < s5,
            "scores attendus croissants: {s1} {s3} {s5}"
        );
        assert_eq!(s1, 20.0);
        assert_eq!(s5, 100.0);
    }

    #[test]
    fn checkbox_au_dela_du_plafond_reste_max() {
        // Depasser max_checks ne fait pas exceder 100 (plafonnement).
        let s = checkbox_score(&json!({ "k": ["a", "b", "c", "d", "e", "f", "g"] }), "k", 5);
        assert_eq!(s, 100.0);
    }

    // --- Bout en bout du correctif : from_answers sur une soumission realiste ---

    #[test]
    fn from_answers_reponses_hautes_aucune_dimension_a_zero() {
        // Reproduit une soumission realiste normalisee (sliders en nombres,
        // checkboxes en tableaux), comme parse_answers la produit. Verrouille
        // le bug d'origine : la part declarative ne doit PAS retomber a 0.
        let answers = json!({
            "q3_stage": 4,
            "q4_roadmap": 4,
            "q5_data": 5,
            "q6_stack": ["python", "cloud", "api"],
            "q7_talents": 4,
            "q8_governance": ["charte", "dpo", "comite"],
            "q9_culture": 5,
            "q10_budget": 4,
        });

        let d = from_answers(&answers);

        // Aucune dimension declarative a 0 (c'etait le symptome du bug).
        for (name, value) in [
            ("strategy", d.strategy),
            ("data", d.data),
            ("infrastructure", d.infrastructure),
            ("talent", d.talent),
            ("governance", d.governance),
            ("culture", d.culture),
        ] {
            assert!(
                value > 0.0,
                "dimension {name} ne doit pas etre a 0, obtenu {value}"
            );
        }

        // Les valeurs refletent fidelement les reponses.
        assert_eq!(d.data, 100.0, "slider q5_data=5");
        assert_eq!(d.talent, 75.0, "slider q7_talents=4");
        assert_eq!(d.culture, 100.0, "slider q9_culture=5");
        assert_eq!(d.strategy, 75.0, "moyenne sliders 4,4,4");
        assert_eq!(d.infrastructure, 60.0, "3 cases sur 5");
        assert_eq!(d.governance, 60.0, "3 cases sur 5");
    }

    #[test]
    fn from_answers_reponses_hautes_dominent_reponses_basses() {
        // Critere 5 : monotonie de la part declaree. A enrichissement egal,
        // des reponses plus hautes produisent des dimensions plus hautes.
        let basses = json!({
            "q3_stage": 1, "q4_roadmap": 1, "q5_data": 1,
            "q6_stack": ["python"], "q7_talents": 1,
            "q8_governance": ["charte"], "q9_culture": 1, "q10_budget": 1,
        });
        let hautes = json!({
            "q3_stage": 5, "q4_roadmap": 5, "q5_data": 5,
            "q6_stack": ["python", "cloud", "api", "data", "ml"], "q7_talents": 5,
            "q8_governance": ["charte", "dpo", "comite", "audit", "registre"],
            "q9_culture": 5, "q10_budget": 5,
        });

        let lo = from_answers(&basses);
        let hi = from_answers(&hautes);

        assert!(hi.strategy > lo.strategy);
        assert!(hi.data > lo.data);
        assert!(hi.infrastructure > lo.infrastructure);
        assert!(hi.talent > lo.talent);
        assert!(hi.governance > lo.governance);
        assert!(hi.culture > lo.culture);
    }
}
