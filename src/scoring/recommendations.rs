//! Construction du plan d'action 30-60-90 jours.
//!
//! Chaque action est un `ActionItem` structuré (titre, description, effort,
//! mapping vers une offre Lunatech ou un outil open source), conformément a
//! l'AC 8 de la spec 01-pdf-report. Les actions sont déclenchées par les
//! dimensions faibles du score (seuil < 50, voir SCORING.md), avec un POC
//! toujours présent a 90 jours.

use serde::Serialize;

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
    /// Libellé français de l'effort, utilisé dans la page web et le PDF.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Faible => "Faible",
            Self::Moyen => "Moyen",
            Self::Eleve => "Eleve",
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
    pub mapping: String,
}

impl ActionItem {
    /// Raccourci de construction interne (chaines littérales en français).
    fn new(title: &str, description: &str, effort: Effort, mapping: &str) -> Self {
        Self {
            title: title.to_string(),
            description: description.to_string(),
            effort,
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

/// Construit le plan d'action a partir du score.
///
/// Stub V1 : les actions sont déclenchées par les dimensions faibles
/// (seuil < 50, voir SCORING.md). V1.1 chargera `data/recommendations.json`
/// pour un catalogue plus riche.
pub fn recommendations(_assessment: &Assessment, score: &Score) -> Recommendations {
    let mut thirty = Vec::new();
    let mut sixty = Vec::new();
    let mut ninety = Vec::new();

    if score.by_dimension.strategy < 50.0 {
        thirty.push(ActionItem::new(
            "Cadrer la stratégie AI",
            "Réunissez un comité de pilotage AI avec un sponsor au COMEX. Rédigez une roadmap a 12 mois qui priorise un a deux cas d'usage. Fixez des objectifs business mesurables des le départ.",
            Effort::Moyen,
            "Lunatech AI Strategy Sprint",
        ));
    }
    if score.by_dimension.data < 50.0 {
        thirty.push(ActionItem::new(
            "Cartographier les données critiques",
            "Identifiez les trois jeux de données indispensables a votre premier cas d'usage. Documentez leur qualité, leur fraicheur et leur accessibilité. Repérez les manques a combler avant tout projet.",
            Effort::Faible,
            "OpenMetadata",
        ));
    }
    if score.by_dimension.talent < 50.0 {
        sixty.push(ActionItem::new(
            "Monter en compétence AI",
            "Recrutez ou formez un référent AI interne. Une formation courte de cinq jours pose les bases techniques et méthodologiques. Ce référent devient le relais entre les métiers et la technique.",
            Effort::Moyen,
            "Lunatech AI Foundations",
        ));
    }
    if score.by_dimension.governance < 50.0 {
        sixty.push(ActionItem::new(
            "Poser une gouvernance AI",
            "Adoptez une charte d'usage AI alignée sur le NIST AI RMF. Démarrez la mise en conformité avec l'AI Act européen. Désignez un responsable de la gouvernance des modèles et des données.",
            Effort::Moyen,
            "NIST AI RMF",
        ));
    }
    if score.by_dimension.infrastructure < 50.0 {
        ninety.push(ActionItem::new(
            "Déployer un socle MLOps",
            "Mettez en place un environnement MLOps minimal pour industrialiser vos premiers modèles. Le couple Hugging Face et MLflow couvre l'expérimentation et le suivi. GitHub Actions automatise les déploiements.",
            Effort::Eleve,
            "Hugging Face, MLflow, GitHub Actions",
        ));
    }
    ninety.push(ActionItem::new(
        "Livrer un POC mesurable",
        "Réalisez un POC du cas d'usage prioritaire avec une métrique de succès business définie. Limitez le périmètre pour livrer vite et apprendre. Décidez ensuite d'industrialiser ou d'arrêter sur des faits.",
        Effort::Eleve,
        "Lunatech AI Strategy Sprint",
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

    fn dummy_assessment() -> Assessment {
        Assessment {
            id: "test".to_string(),
            siren: "000000000".to_string(),
            company_name: "Test".to_string(),
            naf_code: None,
            size_bucket: None,
            answers: serde_json::json!({}),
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

    #[test]
    fn dimensions_faibles_remplissent_les_trois_horizons() {
        let recs = recommendations(&dummy_assessment(), &low_score());

        assert!(!recs.thirty_days.is_empty(), "30 jours vide");
        assert!(!recs.sixty_days.is_empty(), "60 jours vide");
        assert!(!recs.ninety_days.is_empty(), "90 jours vide");
    }

    #[test]
    fn chaque_action_est_complete() {
        let recs = recommendations(&dummy_assessment(), &low_score());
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
        // Toutes dimensions hautes : seul le POC doit subsister a 90 jours.
        let mut score = low_score();
        score.by_dimension = DimensionScores {
            strategy: 80.0,
            data: 80.0,
            infrastructure: 80.0,
            talent: 80.0,
            governance: 80.0,
            culture: 80.0,
        };
        let recs = recommendations(&dummy_assessment(), &score);

        assert!(recs.thirty_days.is_empty());
        assert!(recs.sixty_days.is_empty());
        assert_eq!(recs.ninety_days.len(), 1);
        assert_eq!(recs.ninety_days[0].title, "Livrer un POC mesurable");
    }

    #[test]
    fn aucun_em_dash_dans_les_textes() {
        let recs = recommendations(&dummy_assessment(), &low_score());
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
        let recs = recommendations(&dummy_assessment(), &high_score());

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
    fn effort_label_renvoie_le_libelle_francais() {
        assert_eq!(Effort::Faible.label(), "Faible");
        assert_eq!(Effort::Moyen.label(), "Moyen");
        assert_eq!(Effort::Eleve.label(), "Eleve");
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
        let recs = recommendations(&dummy_assessment(), &low_score());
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
        let recs = recommendations(&dummy_assessment(), &low_score());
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
