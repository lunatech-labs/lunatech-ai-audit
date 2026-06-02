//! Modele de donnees du rapport etendu multi-repondants (spec 02, T-02-15).
//!
//! `ExtendedReportData` ENGLOBE le `ReportData` solo du commanditaire (couverture
//! `company` spec 10, provenance `data_sources` spec 06, score, dimensions, plan,
//! methodologie inchanges) et y ajoute un bloc `extended` : score de consensus,
//! carte de chaleur SVG, top 3 frictions, verbatims anonymises et plan d'action
//! ajuste. Le rapport etendu reprend ainsi le pipeline PDF de la spec 03 sans
//! dupliquer le moteur Typst : on serialise la struct en JSON et on l'injecte via
//! `sys.inputs`, exactement comme le solo. La heatmap SVG est portee par le JSON
//! (champ `heatmap_svg`), comme le radar et les barres du solo.
//!
//! Regle de ponderation du plan ajuste (documentee, voir `adjusted_action_plan`):
//! le plan 30-60-90 du solo est reordonne pour faire remonter EN TETE de chaque
//! horizon les actions des dimensions ou la friction inter-profils est forte. Une
//! action est priorisee si son horizon porte une dimension qui figure dans le
//! top 3 des frictions du consensus. On ne reecrit aucune action (meme logique de
//! paliers que `scoring::recommendations`), on ne fait que les trier : aligner les
//! perceptions divergentes conditionne la reussite des autres chantiers.
//!
//! Le rendu reste epingle FR (`render_locale`, decision d'alignement) : les
//! traductions EN du catalogue existent mais ne sont pas affichees en V1.

use serde::Serialize;

use crate::extended::consensus::{ConsensusScores, Friction};
use crate::extended::invitation::Role;
use crate::extended::questionnaire::Dimension;
use crate::extended::verbatim::Verbatim;
use crate::i18n::{Catalog, Locale};
use crate::report::ReportData;

/// Donnees completes du rapport etendu, injectees dans le template Typst.
///
/// Aplatit le `ReportData` solo a la racine (via `#[serde(flatten)]`) : le
/// template lit `data.company`, `data.score`, etc. comme pour le solo, plus le
/// noeud `data.extended` pour les sections additionnelles. Le payload final
/// greffe aussi `data.strings` (catalogue) comme le solo (voir
/// `report::pdf::extended_report_payload_json`).
#[derive(Debug, Clone, Serialize)]
pub struct ExtendedReportData {
    /// Rapport solo du commanditaire, aplati a la racine du JSON.
    #[serde(flatten)]
    pub base: ReportData,
    /// Bloc des sections etendues, lu cote Typst via `data.extended`.
    pub extended: ExtendedBlock,
}

/// Bloc des sections additionnelles du rapport etendu.
#[derive(Debug, Clone, Serialize)]
pub struct ExtendedBlock {
    /// Consensus par dimension couverte (moyenne + ecart-type).
    pub consensus: Vec<DimensionConsensusBlock>,
    /// Nombre total de repondants pris en compte.
    pub respondent_count: usize,
    /// Vrai si l'echantillon est trop faible pour un ecart-type robuste.
    pub low_sample_warning: bool,
    /// Carte de chaleur 6x4 (SVG plotters), injectee comme le radar du solo.
    pub heatmap_svg: String,
    /// Top 3 des zones de friction inter-profils.
    pub frictions: Vec<FrictionBlock>,
    /// Verbatims anonymises (texte + libelle de profil).
    pub verbatims: Vec<VerbatimBlock>,
    /// Plan d'action ajuste, repondere vers les dimensions de friction.
    pub adjusted_plan: crate::scoring::Recommendations,
}

/// Consensus d'une dimension, libelle et arrondi pour l'affichage Typst.
#[derive(Debug, Clone, Serialize)]
pub struct DimensionConsensusBlock {
    /// Libelle localise de la dimension (depuis le catalogue).
    pub label: String,
    /// Moyenne arrondie sur 100.
    pub mean: u8,
    /// Ecart-type arrondi (en points).
    pub ecart_type: u8,
}

/// Zone de friction prete a l'affichage : dimension, ecart et profils extremes.
#[derive(Debug, Clone, Serialize)]
pub struct FrictionBlock {
    /// Libelle localise de la dimension en friction.
    pub label: String,
    /// Ecart inter-profils arrondi (en points).
    pub gap: u8,
    /// Libelle du profil notant le plus haut.
    pub highest_role: String,
    /// Libelle du profil notant le plus bas.
    pub lowest_role: String,
}

/// Verbatim anonymise pour le template : texte et libelle de profil.
#[derive(Debug, Clone, Serialize)]
pub struct VerbatimBlock {
    /// Texte nettoye et anonyme.
    pub text: String,
    /// Libelle du profil declare, ou vide si inconnu.
    pub role: String,
}

impl ExtendedReportData {
    /// Assemble le rapport etendu a partir du rapport solo, du consensus, des
    /// verbatims et de la heatmap SVG deja rendue.
    ///
    /// `base` est le `ReportData` solo du commanditaire (rendu via
    /// `ReportData::build`, deja localise). `heatmap_svg` provient de
    /// `report::extended_charts::heatmap_svg`. Le plan ajuste reordonne le plan
    /// solo de `base.action_plan` selon les frictions (voir module doc).
    pub fn assemble(
        base: ReportData,
        consensus: &ConsensusScores,
        verbatims: &[Verbatim],
        heatmap_svg: String,
        locale: Locale,
    ) -> Self {
        let strings = Catalog::global().get(locale);
        let dims = &strings.report.dimensions;

        let consensus_blocks = consensus
            .par_dimension
            .iter()
            .map(|d| DimensionConsensusBlock {
                label: dimension_label(dims, d.dimension).to_string(),
                mean: round_u8(d.mean),
                ecart_type: round_u8(d.ecart_type),
            })
            .collect();

        let frictions = consensus
            .frictions
            .iter()
            .map(|f| FrictionBlock {
                label: dimension_label(dims, f.dimension).to_string(),
                gap: round_u8(f.gap),
                highest_role: role_label(strings, f.highest_role).to_string(),
                lowest_role: role_label(strings, f.lowest_role).to_string(),
            })
            .collect();

        let verbatim_blocks = verbatims
            .iter()
            .map(|v| VerbatimBlock {
                text: v.text.clone(),
                role: v
                    .role
                    .map(|r| role_label(strings, r).to_string())
                    .unwrap_or_default(),
            })
            .collect();

        let adjusted_plan = adjusted_action_plan(&base.action_plan, consensus);

        ExtendedReportData {
            extended: ExtendedBlock {
                consensus: consensus_blocks,
                respondent_count: consensus.sample_size,
                low_sample_warning: consensus.low_sample_warning,
                heatmap_svg,
                frictions,
                verbatims: verbatim_blocks,
                adjusted_plan,
            },
            base,
        }
    }
}

/// Arrondit un score flottant en u8 borne [0, 100].
fn round_u8(value: f32) -> u8 {
    value.round().clamp(0.0, 100.0) as u8
}

/// Libelle localise d'une dimension Cisco depuis la section `report.dimensions`.
fn dimension_label(dims: &crate::i18n::DimensionStrings, dim: Dimension) -> &str {
    match dim {
        Dimension::Strategy => &dims.strategy,
        Dimension::Data => &dims.data,
        Dimension::Infrastructure => &dims.infrastructure,
        Dimension::Talent => &dims.talent,
        Dimension::Governance => &dims.governance,
        Dimension::Culture => &dims.culture,
    }
}

/// Libelle localise d'un profil depuis la section `extended`.
fn role_label(strings: &crate::i18n::Strings, role: Role) -> &str {
    match role {
        Role::Decideur => &strings.extended.role_decideur,
        Role::Manager => &strings.extended.role_manager,
        Role::Technique => &strings.extended.role_technique,
        Role::Operationnel => &strings.extended.role_operationnel,
    }
}

/// Construit le plan d'action ajuste a partir du plan solo et des frictions.
///
/// REGLE DE PONDERATION (documentee) : on ne reecrit aucune action (la logique de
/// paliers de `scoring::recommendations` reste la source des actions du solo) ;
/// on REORDONNE chaque horizon pour faire remonter en tete les actions dont la
/// dimension est une zone de friction du consensus. Le rang de friction (0 = plus
/// forte) sert de cle de tri stable : une action sans friction garde son ordre
/// relatif d'origine, derriere les actions priorisees. Justification : quand les
/// profils divergent fortement sur une dimension, aligner les perceptions est le
/// prealable a tout autre chantier, donc l'action correspondante doit etre traitee
/// en premier.
fn adjusted_action_plan(
    base: &crate::scoring::Recommendations,
    consensus: &ConsensusScores,
) -> crate::scoring::Recommendations {
    crate::scoring::Recommendations {
        thirty_days: reorder_by_friction(&base.thirty_days, &consensus.frictions),
        sixty_days: reorder_by_friction(&base.sixty_days, &consensus.frictions),
        ninety_days: reorder_by_friction(&base.ninety_days, &consensus.frictions),
    }
}

/// Reordonne un horizon d'actions en faisant remonter celles des dimensions de
/// friction (par rang de friction croissant). Tri stable : a priorite egale,
/// l'ordre d'origine est preserve.
fn reorder_by_friction(
    items: &[crate::scoring::ActionItem],
    frictions: &[Friction],
) -> Vec<crate::scoring::ActionItem> {
    let mut out = items.to_vec();
    out.sort_by_key(|item| friction_rank(item, frictions));
    out
}

/// Rang de priorite d'une action selon les frictions : 0 pour la friction la plus
/// forte, puis 1, 2, et `usize::MAX` si l'action ne correspond a aucune friction.
///
/// L'appariement action -> dimension passe par le `mapping` de l'action (offre
/// Lunatech ou outil), qui est stable par dimension dans `recommendations.rs`
/// (Strategie -> "Lunatech AI Strategy Sprint", Talent et Culture -> "Lunatech AI
/// Foundations"). On reste donc fidele au plan solo sans coupler ce module aux
/// chaines de titre traduites.
fn friction_rank(item: &crate::scoring::ActionItem, frictions: &[Friction]) -> usize {
    frictions
        .iter()
        .position(|f| friction_touche_action(f.dimension, &item.mapping))
        .unwrap_or(usize::MAX)
}

/// Vrai si la dimension de friction est portee par le mapping de l'action.
///
/// Le questionnaire invite ne couvre que Strategie, Talent et Culture : seules ces
/// dimensions peuvent etre en friction. On les rattache au mapping connu des
/// actions correspondantes (`recommendations.rs`). Les autres dimensions ne
/// remontent jamais (elles ne sont pas notees par les invites).
fn friction_touche_action(dimension: Dimension, mapping: &str) -> bool {
    match dimension {
        Dimension::Strategy => mapping.contains("Strategy Sprint"),
        Dimension::Talent | Dimension::Culture => mapping.contains("AI Foundations"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::extended::consensus::compute_consensus;
    use crate::extended::response::ExtendedResponse;
    use crate::models::{Assessment, DimensionScores, MaturityLevel, Score};
    use crate::report::extended_charts::heatmap_svg;
    use crate::scoring::recommendations;
    use chrono::Utc;
    use serde_json::json;

    fn config() -> AppConfig {
        AppConfig::for_tests()
    }

    fn assessment() -> Assessment {
        Assessment {
            id: "a1".into(),
            siren: "123456789".into(),
            company_name: "Acme".into(),
            naf_code: Some("62.01Z".into()),
            size_bucket: Some("PE".into()),
            answers: json!({
                "q3_stage": 2,
                "q4_roadmap": 2,
                "q7_talents": 2,
                "q9_culture": 2,
            }),
            enrichment: json!({}),
            email: None,
            consent_recontact: false,
            created_at: Some(
                chrono::DateTime::parse_from_rfc3339("2026-05-30T12:00:00+00:00")
                    .expect("date de test valide")
                    .with_timezone(&chrono::Utc),
            ),
            completed_at: Some(
                chrono::DateTime::parse_from_rfc3339("2026-05-30T12:00:00+00:00")
                    .expect("date de test valide")
                    .with_timezone(&chrono::Utc),
            ),
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    fn score() -> Score {
        Score {
            global: 40.0,
            level: MaturityLevel::from_score(40.0),
            by_dimension: DimensionScores {
                strategy: 30.0,
                data: 40.0,
                infrastructure: 35.0,
                talent: 30.0,
                governance: 25.0,
                culture: 30.0,
            },
            gap_perception: 0.0,
            score_self: 40.0,
            score_external: 40.0,
            score_usecase: 50.0,
        }
    }

    fn reponse(role: Role, answers: serde_json::Value) -> ExtendedResponse {
        ExtendedResponse {
            id: "r".into(),
            campaign_id: "c".into(),
            role,
            answers,
            free_text: None,
            submitted_at: Utc::now(),
        }
    }

    /// Consensus avec une forte friction sur la Strategie (Decideur tres haut,
    /// terrain tres bas), pour exercer la ponderation du plan.
    fn consensus_friction_strategie() -> ConsensusScores {
        compute_consensus(&[
            reponse(
                Role::Decideur,
                json!({ "q3_stage": 5, "q7_talents": 3, "q9_culture": 3 }),
            ),
            reponse(
                Role::Manager,
                json!({ "q3_stage": 1, "q7_talents": 3, "q9_culture": 3 }),
            ),
            reponse(
                Role::Operationnel,
                json!({ "q3_stage": 1, "q7_talents": 3, "q9_culture": 3 }),
            ),
        ])
    }

    fn assemble_de_test() -> ExtendedReportData {
        let locale = Locale::Fr;
        let recs = recommendations(&assessment(), &score(), locale);
        let base = ReportData::build(&config(), &assessment(), &score(), &recs, None, locale)
            .expect("build base");
        let consensus = consensus_friction_strategie();
        let verbatims = vec![Verbatim {
            role: Some(Role::Decideur),
            text: "trop lent a decider".into(),
        }];
        let svg = heatmap_svg(
            &consensus,
            &crate::report::charts::ChartTheme::light_paper(),
            &crate::report::charts::DimensionLabels::from_catalog(
                &Catalog::global().get(locale).report.dimensions,
            ),
        )
        .expect("heatmap");
        ExtendedReportData::assemble(base, &consensus, &verbatims, svg, locale)
    }

    #[test]
    fn assemble_conserve_les_champs_solo() {
        let d = assemble_de_test();
        assert_eq!(d.base.meta.company_name, "Acme");
        assert!(!d.base.data_sources.is_empty(), "provenance conservee");
        assert!(!d.base.radar_svg.is_empty(), "radar solo conserve");
    }

    #[test]
    fn assemble_remplit_le_bloc_etendu() {
        let d = assemble_de_test();
        assert!(!d.extended.consensus.is_empty(), "consensus par dimension");
        assert!(!d.extended.frictions.is_empty(), "frictions presentes");
        assert_eq!(d.extended.respondent_count, 3);
        assert!(d.extended.low_sample_warning, "3 repondants -> warning");
        assert!(d.extended.heatmap_svg.trim_start().starts_with("<svg"));
        assert_eq!(d.extended.verbatims.len(), 1);
        assert_eq!(d.extended.verbatims[0].text, "trop lent a decider");
        assert_eq!(d.extended.verbatims[0].role, "Decideur");
    }

    #[test]
    fn plan_ajuste_remonte_la_dimension_en_friction() {
        // La friction la plus forte est sur la Strategie. L'action de Strategie
        // (mapping "Lunatech AI Strategy Sprint") doit donc passer en tete des
        // actions a 30 jours, devant l'action Donnees (mapping OpenMetadata) qui
        // n'est pas une dimension notee par les invites.
        let d = assemble_de_test();
        let thirty = &d.extended.adjusted_plan.thirty_days;
        assert!(thirty.len() >= 2, "deux actions a 30 jours attendues");
        assert!(
            thirty[0].mapping.contains("Strategy Sprint"),
            "l'action en friction (Strategie) doit etre en tete, obtenu : {}",
            thirty[0].mapping
        );
    }

    #[test]
    fn plan_ajuste_conserve_les_memes_actions_que_le_solo() {
        // La ponderation ne fait que reordonner : l'ensemble des actions est
        // identique au plan solo (aucune action ajoutee ni retiree).
        let locale = Locale::Fr;
        let recs = recommendations(&assessment(), &score(), locale);
        let base = ReportData::build(&config(), &assessment(), &score(), &recs, None, locale)
            .expect("build");
        let consensus = consensus_friction_strategie();
        let svg = String::new();
        let d = ExtendedReportData::assemble(base, &consensus, &[], svg, locale);

        let mut titres_solo: Vec<&str> =
            recs.thirty_days.iter().map(|a| a.title.as_str()).collect();
        let mut titres_ajustes: Vec<&str> = d
            .extended
            .adjusted_plan
            .thirty_days
            .iter()
            .map(|a| a.title.as_str())
            .collect();
        titres_solo.sort();
        titres_ajustes.sort();
        assert_eq!(
            titres_solo, titres_ajustes,
            "memes actions, ordre mis a part"
        );
    }

    #[test]
    fn serialisation_aplatit_le_solo_et_expose_extended() {
        let d = assemble_de_test();
        let v = serde_json::to_value(&d).expect("to_value");
        let obj = v.as_object().expect("racine objet");
        // Champs solo aplatis a la racine.
        for key in ["meta", "company", "data_sources", "score", "action_plan"] {
            assert!(
                obj.contains_key(key),
                "champ solo manquant a la racine : {key}"
            );
        }
        // Bloc etendu present.
        let ext = v["extended"].as_object().expect("extended objet");
        for key in [
            "consensus",
            "respondent_count",
            "low_sample_warning",
            "heatmap_svg",
            "frictions",
            "verbatims",
            "adjusted_plan",
        ] {
            assert!(ext.contains_key(key), "champ extended manquant : {key}");
        }
    }

    #[test]
    fn aucun_em_dash_dans_la_serialisation() {
        let d = assemble_de_test();
        let json = serde_json::to_string(&d).expect("json");
        assert!(!json.contains('\u{2014}'), "pas d'em dash");
        assert!(!json.contains('\u{2013}'), "pas d'en dash");
    }
}
