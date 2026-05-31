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
        // Dimensions sous-couvertes renforcées par une 2e question (spec 11).
        // L'agrégation tolérante exclut une clé absente de la moyenne au lieu de
        // la mélanger au neutre, ce qui préserve le seed de référence sans
        // recalcul : un audit sans q5b/q7b/q9b retombe sur la seule question
        // historique, donc sur exactement l'ancien score.
        data: slider_avg_present(answers, &["q5_data", "q5b_data_gov"]),
        infrastructure: checkbox_score(answers, "q6_stack", 5),
        talent: slider_avg_present(answers, &["q7_talents", "q7b_talent_training"]),
        governance: checkbox_score(answers, "q8_governance", 5),
        culture: slider_avg_present(answers, &["q9_culture", "q9b_culture_exec"]),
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
        // Bareme historique sur le volume d'offres AI rattachees (inchange,
        // garde la non-regression du seed de reference).
        let base_talent = match count {
            0 => 20.0,
            1..=2 => 40.0,
            3..=5 => 65.0,
            6..=10 => 80.0,
            _ => 95.0,
        };

        // Le rattachement des offres a l'entreprise (offers_for) expose sa
        // confiance via match_confidence. Quand ce champ est absent (audits
        // legacy et seed de reference), on conserve strictement le bareme
        // historique sans aucune borne ni ponderation.
        s.talent = match ft.get("match_confidence").and_then(|v| v.as_str()) {
            // Rattachement fort par SIRET : on borne l'override de France
            // Travail sur la dimension Talent. SCORING.md et
            // PUBLIC_DATA_SOURCES.md plafonnent cet override a 30% de
            // l'auto-declaration Q7. En melangeant le signal avec le neutre 50
            // par un facteur 0.75, la part externe globale 0.4 (mix de mod.rs)
            // multipliee par cette contribution bornee reste sous ce plafond.
            Some("siret") => 50.0 + 0.75 * (base_talent - 50.0),
            // Rattachement faible par nom : on pondere davantage vers le neutre
            // (facteur moitie) pour refleter l'incertitude du rapprochement par
            // nom, qui peut confondre des entreprises homonymes.
            Some("name") => 50.0 + 0.375 * (base_talent - 50.0),
            // Absent ou valeur inattendue : comportement legacy strictement
            // inchange, sans borne ni ponderation.
            _ => base_talent,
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

/// Vrai si `key` est présente ET parse en entier dans l'échelle 1 à 5.
///
/// Tolérant au type, cohérent avec `slider_to_score` : accepte un entier JSON
/// ou une chaîne numérique ("4"). Lecture défensive, jamais de panic. Une clé
/// absente, nulle, non numérique ou hors échelle 1 à 5 renvoie faux.
fn has_slider(answers: &serde_json::Value, key: &str) -> bool {
    let parsed = answers.get(key).and_then(|val| {
        val.as_i64()
            .or_else(|| val.as_str().and_then(|s| s.parse::<i64>().ok()))
    });
    matches!(parsed, Some(1..=5))
}

/// Moyenne des sliders présents parmi `keys`, en ignorant les clés absentes.
///
/// Une clé absente ne tire PAS la moyenne vers le neutre : elle est exclue.
/// On collecte `slider_to_score` des seules clés où `has_slider` est vrai, puis
/// on en fait la moyenne. Si AUCUNE clé n'est présente, on retombe sur
/// `NEUTRAL_SCORE` (dégradation gracieuse pour un audit totalement vide).
///
/// Cette exclusion (et non un mélange avec le neutre) préserve le seed de
/// référence sans recalcul : une nouvelle clé absente fait retomber la
/// dimension sur la seule question historique présente, donc sur exactement
/// l'ancien score (q5_data=4 seul donne 75.0, pas avg(75, 50) = 62.5).
fn slider_avg_present(answers: &serde_json::Value, keys: &[&str]) -> f32 {
    let present: Vec<f32> = keys
        .iter()
        .filter(|k| has_slider(answers, k))
        .map(|k| slider_to_score(answers, k))
        .collect();
    if present.is_empty() {
        NEUTRAL_SCORE
    } else {
        avg(&present)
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

    // --- France Travail : borne d'override Talent et confiance de rattachement ---

    #[test]
    fn france_travail_sans_match_confidence_garde_le_bareme_legacy() {
        // Le seed de reference fournit france_travail sans match_confidence :
        // le bareme historique doit s'appliquer tel quel (count=3 -> 65.0),
        // ce qui verrouille seed_demo_score_de_reference_inchange.
        let enrichment = json!({ "france_travail": { "ai_offers_count": 3 } });
        let s = from_external_signals(&enrichment);
        assert_eq!(s.talent, 65.0);
    }

    #[test]
    fn france_travail_match_confidence_siret_applique_la_borne() {
        // count=10 tombe dans 6..=10 -> base 80.0. Avec un rattachement fort,
        // on melange avec le neutre 50 par 0.75.
        let enrichment = json!({
            "france_travail": { "ai_offers_count": 10, "match_confidence": "siret" }
        });
        let s = from_external_signals(&enrichment);
        assert_eq!(s.talent, 50.0 + 0.75 * (80.0 - 50.0));
    }

    #[test]
    fn france_travail_match_confidence_name_pondere_vers_le_neutre() {
        // Pour un meme count, le rattachement faible par nom doit rester plus
        // proche du neutre 50 que le rattachement fort par SIRET, et son
        // override effectif (ecart a 50) reste borne.
        let siret = from_external_signals(&json!({
            "france_travail": { "ai_offers_count": 10, "match_confidence": "siret" }
        }));
        let name = from_external_signals(&json!({
            "france_travail": { "ai_offers_count": 10, "match_confidence": "name" }
        }));

        assert!(
            name.talent < siret.talent,
            "name {} doit etre sous siret {}",
            name.talent,
            siret.talent
        );
        assert!(
            (name.talent - 50.0).abs() < (siret.talent - 50.0).abs(),
            "name doit rester plus proche du neutre que siret"
        );
        // L'override effectif sur Talent reste sous celui du bareme brut.
        assert!((name.talent - 50.0).abs() <= 0.375 * (95.0 - 50.0));
    }

    #[test]
    fn france_travail_match_confidence_inattendu_retombe_en_legacy() {
        // Une valeur inattendue est traitee comme absente : bareme legacy.
        let enrichment = json!({
            "france_travail": { "ai_offers_count": 3, "match_confidence": "xyz" }
        });
        let s = from_external_signals(&enrichment);
        assert_eq!(s.talent, 65.0);
    }

    /// Petit utilitaire de lecture : talent externe pour un count et une
    /// confiance donnes, sans repeter la construction du JSON partout.
    fn ft_talent(count: u64, confidence: Option<&str>) -> f32 {
        let ft = match confidence {
            Some(c) => json!({ "ai_offers_count": count, "match_confidence": c }),
            None => json!({ "ai_offers_count": count }),
        };
        from_external_signals(&json!({ "france_travail": ft })).talent
    }

    #[test]
    fn france_travail_siret_borne_explicite_ecart_a_50_plafonne() {
        // Acceptance criteria 3 : l'override de France Travail sur Talent est
        // borne. Avec le facteur 0.75, l'ecart au neutre 50 ne peut depasser
        // 0.75 * (95 - 50) = 33.75 quel que soit le count. La part externe
        // globale etant a 0.4 dans le mix de mod.rs et Talent pesant 0.20 dans
        // weighted_avg, la contribution effective de cet ecart au score global
        // reste tres en dessous des 30 points d'override prevus par SCORING.md.
        // Ici on verrouille la borne a la source, sur la dimension.
        let ecart_max = 0.75 * (95.0 - 50.0); // 33.75
        for count in [0u64, 3, 10, 100] {
            let talent = ft_talent(count, Some("siret"));
            assert!(
                (talent - 50.0).abs() <= ecart_max + 0.001,
                "count {count} siret: ecart |{talent} - 50| doit rester <= {ecart_max}"
            );
        }
        // La borne est effectivement atteinte au plafond du bareme (count > 10
        // -> base 95), preuve que 33.75 est bien le maximum et non une marge
        // jamais sollicitee.
        assert!((ft_talent(100, Some("siret")) - 50.0).abs() - ecart_max < 0.001);
    }

    #[test]
    fn france_travail_name_borne_explicite_ecart_a_50_plafonne() {
        // Meme exigence pour le rattachement faible par nom : le facteur 0.375
        // borne l'ecart au neutre a 0.375 * (95 - 50) = 16.875, plus serre que
        // le SIRET car le rapprochement par nom est plus incertain.
        let ecart_max = 0.375 * (95.0 - 50.0); // 16.875
        for count in [0u64, 3, 10, 100] {
            let talent = ft_talent(count, Some("name"));
            assert!(
                (talent - 50.0).abs() <= ecart_max + 0.001,
                "count {count} name: ecart |{talent} - 50| doit rester <= {ecart_max}"
            );
        }
        assert!((ft_talent(100, Some("name")) - 50.0).abs() - ecart_max < 0.001);
    }

    #[test]
    fn france_travail_borne_symetrique_vers_le_bas() {
        // Un signal NEGATIF (aucune offre, count=0 -> base 20) est lui aussi
        // attenue vers le neutre : il ne descend pas jusqu'a 20. La borne est
        // symetrique. SIRET : 50 + 0.75 * (20 - 50) = 27.5. Name plus proche
        // encore du neutre : 50 + 0.375 * (20 - 50) = 38.75.
        let siret = ft_talent(0, Some("siret"));
        let name = ft_talent(0, Some("name"));
        assert!(
            (siret - 27.5).abs() < 0.001,
            "siret count=0 attendu 27.5, obtenu {siret}"
        );
        assert!(
            (name - 38.75).abs() < 0.001,
            "name count=0 attendu 38.75, obtenu {name}"
        );
        // Le signal negatif attenue reste au-dessus du bareme brut 20.0.
        assert!(siret > 20.0 && name > siret);
    }

    #[test]
    fn france_travail_siret_monotone_sur_le_count() {
        // Acceptance criteria 3 : a confiance egale (siret), un count plus eleve
        // ne peut jamais produire un talent inferieur. La transformation affine
        // 50 + 0.75 * (base - 50) preserve l'ordre du bareme (pente positive).
        let counts = [0u64, 1, 3, 6, 11, 100];
        let mut prev = f32::MIN;
        for count in counts {
            let talent = ft_talent(count, Some("siret"));
            assert!(
                talent >= prev,
                "monotonie rompue: count {count} donne {talent}, sous le precedent {prev}"
            );
            prev = talent;
        }
    }

    #[test]
    fn france_travail_ordre_legacy_siret_name_neutre_pour_un_count_fort() {
        // Acceptance criteria 3 : pour un meme count fort (10 -> base 80), plus
        // le rattachement est fiable, plus l'ecart au neutre est conserve.
        // Ordre attendu et valeurs exactes :
        //   legacy 80 > siret 72.5 > name 61.25 > neutre 50.
        let legacy = ft_talent(10, None);
        let siret = ft_talent(10, Some("siret"));
        let name = ft_talent(10, Some("name"));

        assert!(
            (legacy - 80.0).abs() < 0.001,
            "legacy attendu 80.0, obtenu {legacy}"
        );
        assert!(
            (siret - 72.5).abs() < 0.001,
            "siret attendu 72.5, obtenu {siret}"
        );
        assert!(
            (name - 61.25).abs() < 0.001,
            "name attendu 61.25, obtenu {name}"
        );
        assert!(
            legacy > siret && siret > name && name > 50.0,
            "ordre attendu legacy > siret > name > 50: {legacy} {siret} {name}"
        );
    }

    // --- Agregation tolerante a l'absence (spec 11, T-11-01 et T-11-02) ---

    #[test]
    fn slider_avg_present_cle_absente_exclue_pas_melangee_au_neutre() {
        // VERROU de non-regression du seed : q5_data=4 seul, q5b absent, doit
        // donner 75.0 (la seule question presente) et PAS avg(75, 50) = 62.5.
        let answers = json!({ "q5_data": 4 });
        assert_eq!(
            slider_avg_present(&answers, &["q5_data", "q5b_data_gov"]),
            75.0
        );
    }

    #[test]
    fn slider_avg_present_deux_cles_presentes_moyenne() {
        // q5_data=4 (75.0) et q5b=2 (25.0) -> moyenne 50.0.
        let answers = json!({ "q5_data": 4, "q5b_data_gov": 2 });
        assert_eq!(
            slider_avg_present(&answers, &["q5_data", "q5b_data_gov"]),
            50.0
        );
    }

    #[test]
    fn slider_avg_present_aucune_cle_retombe_sur_neutre() {
        let answers = json!({});
        assert_eq!(
            slider_avg_present(&answers, &["q5_data", "q5b_data_gov"]),
            NEUTRAL_SCORE
        );
    }

    #[test]
    fn slider_avg_present_accepte_chaine_numerique() {
        // Filet de securite : valeur persistee en chaine, coherent avec
        // slider_to_score et has_slider.
        let answers = json!({ "q5_data": "4", "q5b_data_gov": "2" });
        assert_eq!(
            slider_avg_present(&answers, &["q5_data", "q5b_data_gov"]),
            50.0
        );
    }

    #[test]
    fn has_slider_vrai_pour_entier_et_chaine_dans_l_echelle() {
        assert!(has_slider(&json!({ "k": 4 }), "k"));
        assert!(has_slider(&json!({ "k": "4" }), "k"));
        assert!(has_slider(&json!({ "k": 1 }), "k"));
        assert!(has_slider(&json!({ "k": 5 }), "k"));
    }

    #[test]
    fn has_slider_faux_pour_absent_null_non_numerique_et_hors_echelle() {
        assert!(!has_slider(&json!({}), "k"), "cle absente");
        assert!(!has_slider(&json!({ "k": null }), "k"), "valeur nulle");
        assert!(!has_slider(&json!({ "k": "abc" }), "k"), "non numerique");
        assert!(!has_slider(&json!({ "k": 0 }), "k"), "sous l'echelle");
        assert!(
            !has_slider(&json!({ "k": 6 }), "k"),
            "au-dessus de l'echelle"
        );
    }

    #[test]
    fn q5b_ne_touche_que_data_pas_talent_ni_culture() {
        // Comptage par pilier : une reponse a q5b ne deplace QUE Donnees.
        // On part d'une base ou q5/q7/q9 valent 4 (75.0), puis on ajoute q5b=2
        // qui doit faire passer data a 50.0 sans bouger talent ni culture.
        let base = json!({ "q5_data": 4, "q7_talents": 4, "q9_culture": 4 });
        let avec_q5b = json!({
            "q5_data": 4, "q5b_data_gov": 2,
            "q7_talents": 4, "q9_culture": 4
        });

        let d_base = from_answers(&base);
        let d_q5b = from_answers(&avec_q5b);

        assert_eq!(d_base.data, 75.0, "data avant q5b");
        assert_eq!(d_q5b.data, 50.0, "data apres q5b=2 -> moyenne(75,25)");
        assert_eq!(
            d_q5b.talent, d_base.talent,
            "talent inchange par une reponse a q5b"
        );
        assert_eq!(
            d_q5b.culture, d_base.culture,
            "culture inchangee par une reponse a q5b"
        );
    }

    #[test]
    fn q7b_ne_touche_que_talent_pas_data_ni_culture() {
        // Comptage par pilier, symetrique a q5b : une reponse a q7b ne deplace
        // QUE Talents. Base ou q5/q7/q9 valent 4 (75.0), q7b=2 fait passer
        // talent a moyenne(75,25)=50.0 sans bouger data ni culture.
        let base = json!({ "q5_data": 4, "q7_talents": 4, "q9_culture": 4 });
        let avec_q7b = json!({
            "q5_data": 4,
            "q7_talents": 4, "q7b_talent_training": 2,
            "q9_culture": 4
        });

        let d_base = from_answers(&base);
        let d_q7b = from_answers(&avec_q7b);

        assert_eq!(d_base.talent, 75.0, "talent avant q7b");
        assert_eq!(d_q7b.talent, 50.0, "talent apres q7b=2 -> moyenne(75,25)");
        assert_eq!(
            d_q7b.data, d_base.data,
            "data inchangee par une reponse a q7b"
        );
        assert_eq!(
            d_q7b.culture, d_base.culture,
            "culture inchangee par une reponse a q7b"
        );
    }

    #[test]
    fn q9b_ne_touche_que_culture_pas_data_ni_talent() {
        // Comptage par pilier, symetrique a q5b/q7b : une reponse a q9b ne
        // deplace QUE Culture. q9b=2 fait passer culture a moyenne(75,25)=50.0
        // sans bouger data ni talent.
        let base = json!({ "q5_data": 4, "q7_talents": 4, "q9_culture": 4 });
        let avec_q9b = json!({
            "q5_data": 4, "q7_talents": 4,
            "q9_culture": 4, "q9b_culture_exec": 2
        });

        let d_base = from_answers(&base);
        let d_q9b = from_answers(&avec_q9b);

        assert_eq!(d_base.culture, 75.0, "culture avant q9b");
        assert_eq!(d_q9b.culture, 50.0, "culture apres q9b=2 -> moyenne(75,25)");
        assert_eq!(
            d_q9b.data, d_base.data,
            "data inchangee par une reponse a q9b"
        );
        assert_eq!(
            d_q9b.talent, d_base.talent,
            "talent inchange par une reponse a q9b"
        );
    }
}
