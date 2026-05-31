//! Section "Gap de perception" du rapport PDF (spec 03, AC 22 a 24).
//!
//! Le gap de perception compare l'auto-evaluation declarative aux signaux
//! objectifs collectes sur les sources publiques. Ce module construit le bloc
//! pedagogique injecte dans le template Typst : intro, methode de calcul,
//! interpretation de la zone effective de l'audit et sources academiques.
//!
//! Le seuil de tolerance +/- 15 points est la source de verite unique du gap
//! (voir [`PERCEPTION_THRESHOLD`]) : il est consomme aussi bien par
//! [`crate::report::data::GapZone::from_gap`] que par le texte de la section.

use serde::Serialize;

use crate::i18n::Strings;
use crate::models::Score;
use crate::report::data::GapZone;

/// Seuil de tolerance du gap de perception, en points sur 100.
///
/// Au dela de +15 l'auto-evaluation est consideree comme une surevaluation
/// probable, en deca de -15 comme une sous-evaluation (potentiel sous-exploite),
/// et dans l'intervalle ferme [-15, +15] comme une coherence raisonnable.
/// Source : `specs/00-foundations/SCORING.md` (lignes 70 a 72).
pub const PERCEPTION_THRESHOLD: i16 = 15;

/// Source academique citee dans la section gap de perception.
///
/// Serialisee telle quelle pour le template Typst (label cliquable + url).
#[derive(Debug, Clone, Serialize)]
pub struct PerceptionSource {
    pub label: &'static str,
    pub url: &'static str,
}

/// Bloc complet de la section "Gap de perception" injecte dans `ReportData`.
///
/// `interpretation` porte le texte de la zone EFFECTIVE de l'audit (surevaluation,
/// coherence ou sous-evaluation), choisi selon [`GapZone::from_gap`].
#[derive(Debug, Clone, Serialize)]
pub struct PerceptionBlock {
    /// Gap signe arrondi en entier (points sur 100).
    pub gap: i8,
    /// Libelle FR de la zone effective.
    pub zone_label: String,
    /// Paragraphe d'introduction (definition du gap).
    pub intro: String,
    /// Methode de calcul du gap, rappelant les bornes +/- 15.
    pub method: String,
    /// Interpretation de la zone effective de l'audit.
    pub interpretation: String,
    /// Sources academiques de la section.
    pub sources: Vec<PerceptionSource>,
}

/// Sources academiques etayant l'existence d'un ecart de perception sur l'usage
/// et la productivite de l'IA. Au moins deux sources, ici les trois retenues.
///
/// - Sopra Steria 2025 : ecart entre perception et adoption reelle de l'IA.
/// - METR RCT 2025 : essai randomise mesurant l'ecart entre productivite percue
///   et productivite mesuree des developpeurs (arXiv 2507.09089).
/// - arXiv 2502.15870 : biais d'auto-evaluation des competences face a l'IA.
pub fn perception_sources() -> Vec<PerceptionSource> {
    vec![
        PerceptionSource {
            label: "Sopra Steria 2025",
            url: "https://www.soprasteria.com/insights/digital-banking-experience-report",
        },
        PerceptionSource {
            label: "METR RCT 2025",
            url: "https://arxiv.org/abs/2507.09089",
        },
        PerceptionSource {
            label: "arXiv 2502.15870",
            url: "https://arxiv.org/abs/2502.15870",
        },
    ]
}

/// Construit le bloc gap de perception (fonction pure).
///
/// Selectionne l'interpretation parmi les trois chaines pedagogiques de
/// `strings.report.perception` selon la zone effective de `score.gap_perception`
/// ([`GapZone::from_gap`]). Le gap est arrondi puis borne en entier signe.
pub fn build_perception_block(score: &Score, strings: &Strings) -> PerceptionBlock {
    let perception = &strings.report.perception;
    let zone = GapZone::from_gap(score.gap_perception);

    let (zone_label, interpretation) = match zone {
        GapZone::Surevaluation => (
            perception.zone_overrating.clone(),
            perception.interpret_overrating.clone(),
        ),
        GapZone::Coherent => (
            perception.zone_coherence.clone(),
            perception.interpret_coherence.clone(),
        ),
        GapZone::SousEvaluation => (
            perception.zone_underrating.clone(),
            perception.interpret_underrating.clone(),
        ),
    };

    PerceptionBlock {
        gap: score.gap_perception.round().clamp(-100.0, 100.0) as i8,
        zone_label,
        intro: perception.intro.clone(),
        method: perception.method.clone(),
        interpretation,
        sources: perception_sources(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Catalog, Locale};
    use crate::models::{DimensionScores, MaturityLevel};

    fn score_with(gap: f32) -> Score {
        Score {
            global: 50.0,
            level: MaturityLevel::from_score(50.0),
            by_dimension: DimensionScores::default(),
            gap_perception: gap,
            score_self: 50.0,
            score_external: 50.0 - gap,
            score_usecase: 60.0,
        }
    }

    fn strings_fr() -> &'static Strings {
        Catalog::global().get(Locale::Fr)
    }

    #[test]
    fn zone_aux_bornes() {
        // Table couvrant GapZone aux bornes +/- 15 (SCORING.md lignes 70 a 72).
        let cases: &[(f32, GapZone)] = &[
            (16.0, GapZone::Surevaluation),
            (15.0, GapZone::Coherent),
            (0.0, GapZone::Coherent),
            (-15.0, GapZone::Coherent),
            (-16.0, GapZone::SousEvaluation),
            (100.0, GapZone::Surevaluation),
            (-100.0, GapZone::SousEvaluation),
        ];
        for (gap, expected) in cases {
            assert_eq!(
                GapZone::from_gap(*gap),
                *expected,
                "gap {gap} doit donner {expected:?}"
            );
        }
    }

    #[test]
    fn threshold_vaut_quinze() {
        assert_eq!(PERCEPTION_THRESHOLD, 15);
    }

    #[test]
    fn interpretation_suit_la_zone_effective() {
        let strings = strings_fr();
        let p = &strings.report.perception;

        let sur = build_perception_block(&score_with(40.0), strings);
        assert_eq!(sur.interpretation, p.interpret_overrating);
        assert_eq!(sur.zone_label, p.zone_overrating);

        let coh = build_perception_block(&score_with(5.0), strings);
        assert_eq!(coh.interpretation, p.interpret_coherence);
        assert_eq!(coh.zone_label, p.zone_coherence);

        let sous = build_perception_block(&score_with(-40.0), strings);
        assert_eq!(sous.interpretation, p.interpret_underrating);
        assert_eq!(sous.zone_label, p.zone_underrating);
    }

    #[test]
    fn gap_arrondi_et_borne() {
        assert_eq!(
            build_perception_block(&score_with(12.6), strings_fr()).gap,
            13
        );
        assert_eq!(
            build_perception_block(&score_with(-12.4), strings_fr()).gap,
            -12
        );
        assert_eq!(
            build_perception_block(&score_with(250.0), strings_fr()).gap,
            100
        );
        assert_eq!(
            build_perception_block(&score_with(-250.0), strings_fr()).gap,
            -100
        );
    }

    #[test]
    fn paragraphe_pedagogique_fr_conforme() {
        // AC 23 / AC 24 : ton neutre, mention du calcul et des bornes +/- 15, pas
        // de termes culpabilisants ni de caracteres interdits.
        let block = build_perception_block(&score_with(0.0), strings_fr());
        let texte = format!("{} {} {}", block.intro, block.method, block.interpretation);

        assert!(!texte.trim().is_empty(), "paragraphe pedagogique vide");
        assert!(
            texte.contains("calcul"),
            "le paragraphe doit mentionner le calcul"
        );
        assert!(
            texte.contains("+15"),
            "le paragraphe doit mentionner la borne +15"
        );
        assert!(
            texte.contains("-15"),
            "le paragraphe doit mentionner la borne -15"
        );

        assert!(!texte.contains('\u{2014}'), "pas d'em dash (U+2014)");
        assert!(!texte.contains('\u{2013}'), "pas d'en dash (U+2013)");
        assert!(
            !texte.chars().any(|c| c as u32 >= 0x1F000),
            "pas d'emoji dans le paragraphe pedagogique"
        );

        let bas = texte.to_lowercase();
        for interdit in ["erreur", "faux", "biais"] {
            assert!(
                !bas.contains(interdit),
                "terme culpabilisant interdit dans le paragraphe : {interdit}"
            );
        }
    }

    #[test]
    fn sources_contiennent_au_moins_deux_attendues() {
        let sources = perception_sources();
        assert!(sources.iter().all(|s| !s.url.trim().is_empty()), "url vide");

        let attendues = ["Sopra Steria 2025", "METR RCT 2025", "arXiv 2502.15870"];
        let presentes = attendues
            .iter()
            .filter(|a| sources.iter().any(|s| s.label == **a))
            .count();
        assert!(
            presentes >= 2,
            "au moins deux des trois sources attendues, trouve {presentes}"
        );

        // La source METR pointe bien vers l'URL arXiv imposee par la spec.
        let metr = sources
            .iter()
            .find(|s| s.label == "METR RCT 2025")
            .expect("source METR RCT 2025 presente");
        assert_eq!(metr.url, "https://arxiv.org/abs/2507.09089");
    }
}
