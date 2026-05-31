//! Construction du plan d'action 30-60-90 jours.
//!
//! Chaque action est un `ActionItem` structuré (titre, description, effort,
//! mapping vers une offre Lunatech ou un outil open source), conformément a
//! l'AC 8 de la spec 01-pdf-report. Les actions sont déclenchées par les
//! dimensions faibles du score (seuil < 50, voir SCORING.md), avec un POC
//! toujours présent a 90 jours.

use serde::Serialize;

use crate::i18n::{Catalog, Locale};
use crate::models::{Assessment, Score};

/// Effort estimé pour une action du plan 30-60-90.
///
/// Les libellés exposés (JSON et UI) restent en français (voir CLAUDE.md).
/// L'identifiant `Eleve` est sans accent pour rester idiomatique en Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Effort {
    #[serde(rename = "Faible")]
    Faible,
    #[serde(rename = "Moyen")]
    Moyen,
    #[serde(rename = "Eleve")]
    Eleve,
}

impl Effort {
    /// Libellé localisé de l'effort, lu dans le catalogue (`[report.effort]`).
    ///
    /// Source unique du libellé d'effort pour le PDF, l'email et la page de
    /// résultats HTML, qui rendent tous dans la locale courante (spec 03).
    pub fn label_for(&self, locale: Locale) -> &'static str {
        let effort = &Catalog::global().get(locale).report.effort;
        match self {
            Self::Faible => effort.low.as_str(),
            Self::Moyen => effort.medium.as_str(),
            Self::Eleve => effort.high.as_str(),
        }
    }
}

/// Une action concrète du plan d'action, avec mapping vers une offre
/// Lunatech ou un outil open source (spec 01-pdf-report, AC 8).
#[derive(Debug, Clone, Serialize)]
pub struct ActionItem {
    pub title: String,
    pub description: String,
    pub effort: Effort,
    /// Libelle d'effort deja localise dans la locale du plan (`faible`/`low`...),
    /// lu tel quel par le template Typst. Resoud le rendu multilingue de l'effort
    /// sans exposer la variante serde FR au template (spec 03).
    pub effort_label: String,
    pub mapping: String,
}

impl ActionItem {
    /// Raccourci de construction interne (chaines littérales en français).
    ///
    /// `effort_label` est rempli depuis le catalogue dans la `locale` donnee, de
    /// sorte que le template n'a pas a deviner la traduction de l'effort.
    fn new(title: &str, description: &str, effort: Effort, mapping: &str, locale: Locale) -> Self {
        Self {
            title: title.to_string(),
            description: description.to_string(),
            effort,
            effort_label: effort.label_for(locale).to_string(),
            mapping: mapping.to_string(),
        }
    }
}

/// Plan d'action 30-60-90 jours, regroupé par horizon.
#[derive(Debug, Clone, Serialize)]
pub struct Recommendations {
    pub thirty_days: Vec<ActionItem>,
    pub sixty_days: Vec<ActionItem>,
    pub ninety_days: Vec<ActionItem>,
}

/// Construit le plan d'action a partir des réponses déclarées, dans la locale
/// demandée.
///
/// Les actions de dimension sont déclenchées par le score DECLARE (les réponses
/// au questionnaire, via [`crate::scoring::dimensions::from_answers`]) et non par
/// le score mixé. Le score mixé est en partie déflaté par l'absence de signal
/// externe sur certaines dimensions (la Gouvernance n'a aucun signal externe par
/// exemple), ce qui déclencherait des actions correctives sans rapport avec ce
/// que l'entreprise a réellement déclaré. Le déclenchement reflète donc
/// fidèlement l'auto-évaluation. Le seuil reste < 50 (voir SCORING.md), avec un
/// POC toujours présent a 90 jours. Les titres et descriptions sont lus dans le
/// catalogue i18n (section `[recommendations]`) ; les `mapping` (offres Lunatech,
/// outils) restent en dur car ce sont des noms propres non traduisibles.
pub fn recommendations(assessment: &Assessment, _score: &Score, locale: Locale) -> Recommendations {
    let r = &Catalog::global().get(locale).recommendations;
    let declared = crate::scoring::dimensions::from_answers(&assessment.answers);
    let mut thirty = Vec::new();
    let mut sixty = Vec::new();
    let mut ninety = Vec::new();

    if declared.strategy < 50.0 {
        thirty.push(ActionItem::new(
            &r.strategy_title,
            &r.strategy_desc,
            Effort::Moyen,
            "Lunatech AI Strategy Sprint",
            locale,
        ));
    }
    if declared.data < 50.0 {
        thirty.push(ActionItem::new(
            &r.data_title,
            &r.data_desc,
            Effort::Faible,
            "OpenMetadata",
            locale,
        ));
    }
    if declared.talent < 50.0 {
        sixty.push(ActionItem::new(
            &r.talent_title,
            &r.talent_desc,
            Effort::Moyen,
            "Lunatech AI Foundations",
            locale,
        ));
    }
    if declared.governance < 50.0 {
        sixty.push(ActionItem::new(
            &r.governance_title,
            &r.governance_desc,
            Effort::Moyen,
            "NIST AI RMF",
            locale,
        ));
    }
    if declared.infrastructure < 50.0 {
        ninety.push(ActionItem::new(
            &r.infrastructure_title,
            &r.infrastructure_desc,
            Effort::Eleve,
            "Hugging Face, MLflow, GitHub Actions",
            locale,
        ));
    }
    ninety.push(ActionItem::new(
        &r.poc_title,
        &r.poc_desc,
        Effort::Eleve,
        "Lunatech AI Strategy Sprint",
        locale,
    ));

    Recommendations {
        thirty_days: thirty,
        sixty_days: sixty,
        ninety_days: ninety,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{DimensionScores, MaturityLevel, Score};

    /// Construit un Score dont toutes les dimensions sont faibles (< 50).
    fn low_score() -> Score {
        let dims = DimensionScores {
            strategy: 20.0,
            data: 20.0,
            infrastructure: 20.0,
            talent: 20.0,
            governance: 20.0,
            culture: 20.0,
        };
        Score {
            global: 20.0,
            level: MaturityLevel::from_score(20.0),
            by_dimension: dims,
            gap_perception: 0.0,
            score_self: 20.0,
            score_external: 20.0,
            score_usecase: 20.0,
        }
    }

    /// Construit un Assessment portant les `answers` fournies (le reste est
    /// neutre). Le déclenchement des recommandations lit ces réponses via
    /// `from_answers`, plus le score mixé.
    fn assessment_avec_answers(answers: serde_json::Value) -> Assessment {
        Assessment {
            id: "test".to_string(),
            siren: "000000000".to_string(),
            company_name: "Test".to_string(),
            naf_code: None,
            size_bucket: None,
            answers,
            enrichment: serde_json::json!({}),
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    /// Réponses déclarées BASSES sur les 6 dimensions : sliders au niveau 1
    /// (score 0) et checkboxes vides (score 0). from_answers renvoie alors
    /// toutes les dimensions sous le seuil 50, donc toutes les actions de
    /// dimension se déclenchent.
    fn assessment_reponses_basses() -> Assessment {
        assessment_avec_answers(serde_json::json!({
            "q3_stage": 1,
            "q4_roadmap": 1,
            "q5_data": 1,
            "q7_talents": 1,
            "q9_culture": 1,
            "q10_budget": 1,
            // q6_stack et q8_governance absents : checkbox_score -> 0.
        }))
    }

    /// Réponses déclarées HAUTES sur les 6 dimensions : sliders au niveau 5
    /// (score 100) et checkboxes pleines (5 cases -> 100). Toutes les dimensions
    /// dépassent le seuil 50 : seule subsiste l'action POC a 90 jours.
    fn assessment_reponses_hautes() -> Assessment {
        assessment_avec_answers(serde_json::json!({
            "q3_stage": 5,
            "q4_roadmap": 5,
            "q5_data": 5,
            "q6_stack": ["cloud", "api", "pipelines", "ml_env", "monitoring"],
            "q7_talents": 5,
            "q8_governance": ["charte", "referent", "comite", "inventaire", "conformite"],
            "q9_culture": 5,
            "q10_budget": 5,
        }))
    }

    #[test]
    fn dimensions_faibles_remplissent_les_trois_horizons() {
        let recs = recommendations(&assessment_reponses_basses(), &low_score(), Locale::Fr);

        assert!(!recs.thirty_days.is_empty(), "30 jours vide");
        assert!(!recs.sixty_days.is_empty(), "60 jours vide");
        assert!(!recs.ninety_days.is_empty(), "90 jours vide");
    }

    #[test]
    fn chaque_action_est_complete() {
        let recs = recommendations(&assessment_reponses_basses(), &low_score(), Locale::Fr);
        let all = recs
            .thirty_days
            .iter()
            .chain(recs.sixty_days.iter())
            .chain(recs.ninety_days.iter());

        for item in all {
            assert!(!item.title.is_empty(), "titre vide");
            assert!(!item.description.is_empty(), "description vide");
            assert!(!item.mapping.is_empty(), "mapping vide");
        }
    }

    #[test]
    fn poc_toujours_present_a_90_jours() {
        // Reponses declarees hautes sur les 6 dimensions : seul le POC doit
        // subsister a 90 jours (le declenchement lit les reponses, pas le score
        // mixe).
        let recs = recommendations(&assessment_reponses_hautes(), &high_score(), Locale::Fr);

        assert!(recs.thirty_days.is_empty());
        assert!(recs.sixty_days.is_empty());
        assert_eq!(recs.ninety_days.len(), 1);
        assert_eq!(recs.ninety_days[0].title, "Livrer un POC mesurable");
    }

    #[test]
    fn aucun_em_dash_dans_les_textes() {
        let recs = recommendations(&assessment_reponses_basses(), &low_score(), Locale::Fr);
        let all = recs
            .thirty_days
            .iter()
            .chain(recs.sixty_days.iter())
            .chain(recs.ninety_days.iter());

        for item in all {
            assert!(!item.title.contains('\u{2014}'), "em dash dans titre");
            assert!(
                !item.description.contains('\u{2014}'),
                "em dash dans description"
            );
            assert!(!item.mapping.contains('\u{2014}'), "em dash dans mapping");
        }
    }

    /// Construit un Score dont toutes les dimensions sont fortes (>= 50),
    /// soit une entreprise mature qui ne déclenche aucune action corrective.
    fn high_score() -> Score {
        let dims = DimensionScores {
            strategy: 80.0,
            data: 80.0,
            infrastructure: 80.0,
            talent: 80.0,
            governance: 80.0,
            culture: 80.0,
        };
        Score {
            global: 80.0,
            level: MaturityLevel::from_score(80.0),
            by_dimension: dims,
            gap_perception: 0.0,
            score_self: 80.0,
            score_external: 80.0,
            score_usecase: 80.0,
        }
    }

    #[test]
    fn dimensions_fortes_ne_produisent_aucun_action_item_malforme() {
        // Une entreprise mature ne doit jamais planter le rendu : seul le POC
        // subsiste a 90 jours et reste complet (title/description/mapping
        // non vides, sans em dash).
        let recs = recommendations(&assessment_reponses_hautes(), &high_score(), Locale::Fr);

        assert!(recs.thirty_days.is_empty(), "30 jours devrait etre vide");
        assert!(recs.sixty_days.is_empty(), "60 jours devrait etre vide");
        assert_eq!(
            recs.ninety_days.len(),
            1,
            "seul le POC doit subsister a 90 jours"
        );

        let poc = &recs.ninety_days[0];
        assert!(!poc.title.is_empty(), "titre POC vide");
        assert!(!poc.description.is_empty(), "description POC vide");
        assert!(!poc.mapping.is_empty(), "mapping POC vide");
        assert!(!poc.title.contains('\u{2014}'), "em dash dans titre POC");
        assert!(
            !poc.description.contains('\u{2014}'),
            "em dash dans description POC"
        );
        assert!(
            !poc.mapping.contains('\u{2014}'),
            "em dash dans mapping POC"
        );
    }

    #[test]
    fn effort_label_for_resout_les_deux_locales() {
        assert_eq!(Effort::Faible.label_for(Locale::Fr), "faible");
        assert_eq!(Effort::Faible.label_for(Locale::En), "low");
        assert_eq!(Effort::Eleve.label_for(Locale::En), "high");
    }

    #[test]
    fn titres_en_different_du_fr_et_sans_mot_francais() {
        // La sortie EN doit etre une vraie traduction : titres distincts du FR
        // et sans mot francais evident comme "stratégie".
        let assessment = assessment_reponses_basses();
        let fr = recommendations(&assessment, &low_score(), Locale::Fr);
        let en = recommendations(&assessment, &low_score(), Locale::En);

        let fr_titles: Vec<&str> = fr
            .thirty_days
            .iter()
            .chain(fr.sixty_days.iter())
            .chain(fr.ninety_days.iter())
            .map(|i| i.title.as_str())
            .collect();
        let en_all = en
            .thirty_days
            .iter()
            .chain(en.sixty_days.iter())
            .chain(en.ninety_days.iter());

        for item in en_all {
            assert!(
                !fr_titles.contains(&item.title.as_str()),
                "titre EN identique a un titre FR : {}",
                item.title
            );
            let lower = item.title.to_lowercase();
            assert!(
                !lower.contains("stratégie") && !lower.contains("compétence"),
                "mot francais dans un titre EN : {}",
                item.title
            );
            // Les mapping sont des noms propres : ils restent inchanges.
            assert!(!item.mapping.is_empty(), "mapping vide en EN");
        }
    }

    #[test]
    fn action_item_se_serialise_avec_effort_en_libelle_francais() {
        // ReportData (T-01-07) sérialise ces types pour Typst : l'effort doit
        // sortir comme une chaine FR ("Moyen"), pas un objet ou un nombre.
        let item = ActionItem::new(
            "Titre de test",
            "Description de test. Deuxieme phrase.",
            Effort::Moyen,
            "Lunatech AI Strategy Sprint",
            Locale::Fr,
        );
        let value = serde_json::to_value(&item).expect("sérialisation ActionItem");

        assert_eq!(value["title"], "Titre de test");
        assert_eq!(value["mapping"], "Lunatech AI Strategy Sprint");
        assert_eq!(
            value["effort"], "Moyen",
            "l'effort doit etre sérialisé comme libellé FR"
        );
    }

    #[test]
    fn recommendations_se_serialise_en_json() {
        // Le rapport Typst sérialise la structure complete : on vérifie que
        // les trois horizons sont présents et que chaque effort est une chaine.
        let recs = recommendations(&assessment_reponses_basses(), &low_score(), Locale::Fr);
        let value = serde_json::to_value(&recs).expect("sérialisation Recommendations");

        for horizon in ["thirty_days", "sixty_days", "ninety_days"] {
            let arr = value[horizon]
                .as_array()
                .unwrap_or_else(|| panic!("{horizon} n'est pas un tableau"));
            for item in arr {
                assert!(
                    item["effort"].is_string(),
                    "effort non sérialisé en chaine dans {horizon}"
                );
            }
        }
    }

    #[test]
    fn chaque_description_compte_deux_a_trois_phrases() {
        // AC 8 : description en 2 a 3 phrases. Test souple : on compte les
        // ponctuations de fin de phrase plutot qu'un nombre exact de mots.
        let recs = recommendations(&assessment_reponses_basses(), &low_score(), Locale::Fr);
        let all = recs
            .thirty_days
            .iter()
            .chain(recs.sixty_days.iter())
            .chain(recs.ninety_days.iter());

        for item in all {
            let sentence_endings = item
                .description
                .chars()
                .filter(|c| matches!(c, '.' | '!' | '?'))
                .count();
            assert!(
                (2..=3).contains(&sentence_endings),
                "description \"{}\" : {} fins de phrase attendues entre 2 et 3",
                item.title,
                sentence_endings
            );
            // Garde-fou de longueur pour éviter une phrase fleuve non lisible.
            assert!(
                item.description.len() < 600,
                "description trop longue pour \"{}\"",
                item.title
            );
        }
    }
}
