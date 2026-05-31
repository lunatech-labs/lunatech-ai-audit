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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Construit un Assessment a partir de answers et enrichment, sans DB.
    fn assessment(answers: serde_json::Value, enrichment: serde_json::Value) -> Assessment {
        Assessment {
            id: "test".into(),
            siren: "000000000".into(),
            company_name: "Test".into(),
            naf_code: None,
            size_bucket: None,
            answers,
            enrichment,
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    /// Reproduit a l'identique l'audit de demo du seed
    /// (migrations/0002_seed_demo_assessment.sql), deja au bon format typé.
    fn seed_demo() -> Assessment {
        assessment(
            json!({
                "q3_stage": 4, "q4_roadmap": 3, "q5_data": 3,
                "q6_stack": ["python", "cloud", "api"], "q7_talents": 3,
                "q8_governance": ["charte", "dpo"], "q9_culture": 4, "q10_budget": 3,
                "q12_usecase": "Automatiser le traitement des demandes clients par un assistant IA interne.",
                "q13_data": "a_nettoyer", "q14_sponsor": "comex", "q15_horizon": "3_6"
            }),
            json!({
                "github": {"repos_count": 12, "recent_commits": true, "ai_related_repos": 2},
                "france_travail": {"ai_offers_count": 3},
                "website": {"mentions_ai": true, "has_tech_blog": true},
                "inpi_ai_patents": 1
            }),
        )
    }

    #[test]
    fn seed_demo_score_de_reference_inchange() {
        // Critere 7 : non-regression du seed. Valeur de reference capturee
        // apres le correctif. Le seed est deja au bon format (nombres et
        // tableaux), donc ce score est la verite attendue cote demo. Tout
        // changement de formule, poids ou seuil casse ce test volontairement.
        let score = compute(&seed_demo());

        // Bornes contractuelles.
        assert!((0.0..=100.0).contains(&score.global));
        // Le declaratif contribue effectivement (non nul, non degenere).
        assert!(
            score.score_self > 0.0,
            "score_self doit contribuer, {}",
            score.score_self
        );
        // Valeurs de reference figees apres le correctif (le seed est deja au
        // bon format). Tout changement de poids, formule ou seuil casse ce
        // test volontairement (critere 8). Tolerance flottante etroite.
        assert!(
            (score.global - 50.988).abs() < 0.05,
            "global ref 50.988, obtenu {}",
            score.global
        );
        assert!(
            (score.score_self - 49.170).abs() < 0.05,
            "self ref 49.170, obtenu {}",
            score.score_self
        );
        assert!(
            (score.score_external - 39.05).abs() < 0.05,
            "external ref 39.05, obtenu {}",
            score.score_external
        );
        assert!(
            (score.score_usecase - 78.5).abs() < 0.01,
            "usecase ref 78.5, obtenu {}",
            score.score_usecase
        );
    }

    #[test]
    fn use_case_feasibility_reste_correct_apres_correctif() {
        // Le correctif ne touche pas au cas d'usage : q13/q14/q15 sont des
        // chaines lues par as_str. On verrouille le mapping.
        // comex (100) + a_nettoyer (70) + 3_6 (80) + adequation defaut (50).
        let s = use_case_feasibility(&json!({
            "q14_sponsor": "comex", "q13_data": "a_nettoyer", "q15_horizon": "3_6"
        }));
        // 0.30*100 + 0.30*70 + 0.25*80 + 0.15*50 = 30 + 21 + 20 + 7.5 = 78.5
        assert!((s - 78.5).abs() < 0.01, "attendu 78.5, obtenu {s}");
    }

    #[test]
    fn use_case_feasibility_valeurs_absentes_sans_panic() {
        // Critere 6 : enums absents -> branches par defaut, pas de panic.
        let s = use_case_feasibility(&json!({}));
        // 0 + 0 + 0.25*30 + 0.15*50 = 7.5 + 7.5 = 15.0
        assert!((s - 15.0).abs() < 0.01, "attendu 15.0, obtenu {s}");
    }

    #[test]
    fn compute_audit_realiste_score_non_degenere() {
        // Criteres 1, 2, 4 : un audit rempli avec des reponses moyennes a
        // hautes produit un score nettement superieur au 25/100 du bug.
        let a = assessment(
            json!({
                "q3_stage": 4, "q4_roadmap": 4, "q5_data": 4,
                "q6_stack": ["python", "cloud", "api"], "q7_talents": 4,
                "q8_governance": ["charte", "dpo"], "q9_culture": 4, "q10_budget": 4,
                "q13_data": "a_nettoyer", "q14_sponsor": "comex", "q15_horizon": "3_6"
            }),
            json!({}), // enrichissement vide : on isole la contribution declarative.
        );

        let score = compute(&a);

        assert!(score.score_self > 0.0, "le declaratif doit contribuer");
        assert!(
            score.global > 25.0,
            "score global doit depasser nettement 25, obtenu {}",
            score.global
        );
        assert!((0.0..=100.0).contains(&score.global));
    }

    #[test]
    fn compute_declaratif_plus_haut_donne_global_strictement_superieur() {
        // Critere 5 : deux audits identiques sauf des reponses declarees plus
        // hautes ; le plus haut obtient un global strictement superieur.
        let enrichment = json!({
            "github": {"repos_count": 5, "recent_commits": true, "ai_related_repos": 1},
            "france_travail": {"ai_offers_count": 2}
        });
        let base_uc = json!({
            "q13_data": "a_nettoyer", "q14_sponsor": "comex", "q15_horizon": "3_6"
        });

        let mut bas = base_uc.clone();
        let mut haut = base_uc.clone();
        for (k, v) in [
            ("q3_stage", 2),
            ("q4_roadmap", 2),
            ("q5_data", 2),
            ("q7_talents", 2),
            ("q9_culture", 2),
            ("q10_budget", 2),
            // Spec 11 : on inclut les trois nouvelles questions dans la branche
            // haute (5) et basse (2) pour prouver qu'elles participent a la
            // monotonie du global au meme titre que les questions historiques.
            ("q5b_data_gov", 2),
            ("q7b_talent_training", 2),
            ("q9b_culture_exec", 2),
        ] {
            bas[k] = json!(v);
            haut[k] = json!(v + 3); // 5
        }
        bas["q6_stack"] = json!(["python"]);
        haut["q6_stack"] = json!(["python", "cloud", "api", "data", "ml"]);
        bas["q8_governance"] = json!(["charte"]);
        haut["q8_governance"] = json!(["charte", "dpo", "comite", "audit", "registre"]);

        let s_bas = compute(&assessment(bas, enrichment.clone()));
        let s_haut = compute(&assessment(haut, enrichment));

        assert!(
            s_haut.global > s_bas.global,
            "global haut ({}) doit depasser bas ({})",
            s_haut.global,
            s_bas.global
        );
    }

    #[test]
    fn nouvelles_questions_q5b_q7b_q9b_participent_a_la_monotonie_globale() {
        // Spec 11, T-11-05 : prouve que les trois nouvelles questions
        // (q5b_data_gov, q7b_talent_training, q9b_culture_exec) participent
        // effectivement au score. Deux audits identiques par ailleurs (memes
        // q3 a q10, meme cas d'usage, meme enrichissement) ne different que par
        // les trois nouvelles cles : HAUTES (5) dans une branche, BASSES (1)
        // dans l'autre. Le global de la branche haute doit etre STRICTEMENT
        // superieur. Si l'agregation tolerante ignorait ces cles, les deux
        // globals seraient egaux et ce test echouerait.
        let enrichment = json!({
            "github": {"repos_count": 5, "recent_commits": true, "ai_related_repos": 1},
            "france_travail": {"ai_offers_count": 2}
        });
        // Base commune : q3 a q10 figes a une valeur moyenne pour isoler l'effet
        // des seules nouvelles questions. q5/q7/q9 a 3 (50.0) laissent de la
        // marge a la moyenne dans les deux sens.
        let base = json!({
            "q3_stage": 3, "q4_roadmap": 3, "q5_data": 3,
            "q6_stack": ["python", "cloud", "api"], "q7_talents": 3,
            "q8_governance": ["charte", "dpo", "comite"], "q9_culture": 3, "q10_budget": 3,
            "q13_data": "a_nettoyer", "q14_sponsor": "comex", "q15_horizon": "3_6"
        });

        let mut bas = base.clone();
        let mut haut = base.clone();
        for k in ["q5b_data_gov", "q7b_talent_training", "q9b_culture_exec"] {
            bas[k] = json!(1);
            haut[k] = json!(5);
        }

        let s_bas = compute(&assessment(bas, enrichment.clone()));
        let s_haut = compute(&assessment(haut, enrichment));

        assert!(
            s_haut.global > s_bas.global,
            "les nouvelles questions hautes doivent relever le global: haut {} doit depasser bas {}",
            s_haut.global,
            s_bas.global
        );
        // Et la contribution passe bien par les trois dimensions visees.
        assert!(
            s_haut.by_dimension.data > s_bas.by_dimension.data,
            "q5b doit relever data"
        );
        assert!(
            s_haut.by_dimension.talent > s_bas.by_dimension.talent,
            "q7b doit relever talent"
        );
        assert!(
            s_haut.by_dimension.culture > s_bas.by_dimension.culture,
            "q9b doit relever culture"
        );
    }

    #[test]
    fn france_travail_name_attenue_le_score_external_vs_seed() {
        // Non-regression croisee (acceptance criteria 3) : un audit identique
        // au seed mais dont l'enrichissement France Travail porte un
        // match_confidence "name" produit un score_external STRICTEMENT
        // inferieur a celui du seed. Le rattachement faible attenue le signal
        // talent (count=3 -> base 65 ; legacy garde 65, "name" descend a
        // 50 + 0.375*(65-50) = 55.625), ce qui tire weighted_avg vers le bas
        // via le poids 0.20 de Talent. On compare deux scores calcules, sans
        // figer de constante fragile.
        let seed = seed_demo();
        let baseline = compute(&seed);

        let mut faible = seed;
        faible.enrichment["france_travail"]["match_confidence"] = json!("name");
        let attenue = compute(&faible);

        assert!(
            attenue.score_external < baseline.score_external,
            "name doit attenuer le score_external: attenue {} >= baseline {}",
            attenue.score_external,
            baseline.score_external
        );
        // Seules les dimensions externes Talent changent : les autres
        // contributions externes restent identiques, donc l'ecart vient bien
        // du signal France Travail attenue.
        assert!(
            attenue.by_dimension.talent < baseline.by_dimension.talent,
            "le talent mixe doit baisser: attenue {} >= baseline {}",
            attenue.by_dimension.talent,
            baseline.by_dimension.talent
        );
    }
}
