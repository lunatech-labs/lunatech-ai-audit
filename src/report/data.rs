//! Modèle de données du rapport PDF.
//!
//! `ReportData` est le point de convergence : il agrège le scoring, le plan
//! d'action, la médiane sectorielle et les deux graphiques SVG en une seule
//! struct sérialisable, injectée telle quelle dans le template Typst via
//! `sys.inputs` (voir specs/01-pdf-report/plan.md). Tout le calcul se fait ici,
//! cote Rust : le Typst ne fait que de la mise en page.

use serde::Serialize;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::i18n::{Catalog, Locale};
use crate::models::company_profile::{format_audit_date, naf_label, size_label};
use crate::models::{Assessment, CompanyProfile, DimensionScores, Score};
use crate::report::charts::{comparison_bars_svg, radar_svg, ChartTheme, DimensionLabels};
use crate::report::provenance::DataSource;
use crate::report::reference::audit_reference;
use crate::scoring::Recommendations;

/// Libellés FR des 6 dimensions du Cisco AI Readiness Index, dans l'ordre
/// canonique (Stratégie, Données, Infrastructure, Talents, Gouvernance,
/// Culture).
const DIMENSION_LABELS: [(&str, &str); 6] = [
    ("strategy", "Stratégie"),
    ("data", "Données"),
    ("infrastructure", "Infrastructure"),
    ("talent", "Talents"),
    ("governance", "Gouvernance"),
    ("culture", "Culture"),
];

/// Clés de réponses attendues pour considérer l'audit complet sur les 6
/// dimensions (questionnaire, voir QUESTIONNAIRE.md).
const DIMENSION_ANSWER_KEYS: [&str; 8] = [
    "q3_stage",
    "q4_roadmap",
    "q5_data",
    "q6_stack",
    "q7_talents",
    "q8_governance",
    "q9_culture",
    "q10_budget",
];

/// Clés de réponses du bloc cas d'usage (Q12 a Q15).
const USE_CASE_ANSWER_KEYS: [&str; 4] = ["q12_usecase", "q13_data", "q14_sponsor", "q15_horizon"];

/// Données complètes injectées dans le template Typst.
///
/// Sérialisée en JSON et passée via `sys.inputs`. Construite une fois par
/// [`ReportData::build`].
#[derive(Debug, Clone, Serialize)]
pub struct ReportData {
    /// Locale du rendu, propagee de bout en bout (spec 03). Selectionne les
    /// chaines du catalogue injectees dans le payload Typst (`strings`/`locale`)
    /// et les libellés des charts. Rendu epingle FR tant que la prose analytique
    /// n'est pas traduite (decision tasks.md).
    pub locale: Locale,
    /// Numero de reference d'audit `LUNA-YYYYMMDD-XXXXXX` (spec 03, AC 25).
    /// Serialise en chaine simple pour etre lu tel quel par le template Typst
    /// (`data.reference`).
    pub reference: String,
    /// Email de contact Lunatech affiche dans la section "Prochaines etapes"
    /// (spec 03, AC 28), peuple depuis `config.lunatech_contact_email`. Place au
    /// niveau racine (comme `reference`) plutot que dans `branding` : c'est une
    /// coordonnee de contact destinee au lecteur, pas un jeton de presentation de
    /// marque. Lu cote Typst via `data.contact_email`. N'est jamais l'email du
    /// client : l'invariant AC 27 (aucun email client dans le payload) tient.
    pub contact_email: String,
    /// Entreprise, SIREN, NAF, effectif, date de l'audit.
    pub meta: ReportMeta,
    /// Faits entreprise consolides (colonnes puis repli enrichment) : secteur,
    /// effectif, annee de creation, anciennete et adresse du siege. Bloc lu par
    /// la couverture Typst, distinct de `meta` qui reste l'en-tete historique.
    pub company: CompanyProfile,
    /// Provenance des donnees publiques : une entree par source interrogee,
    /// avec son etat de restitution (voir specs/06-rapport-provenance-donnees).
    pub data_sources: Vec<DataSource>,
    /// Vrai si l'audit est incomplet (bandeau "Audit partiel").
    pub partial: bool,
    /// 3 messages clés du résumé exécutif (force, écart, action).
    pub summary: ExecutiveSummary,
    /// Score global, niveau AI-CAM et zone de gap.
    pub score: ScoreBlock,
    /// Section "Gap de perception" : intro, methode, interpretation de la zone
    /// effective et sources academiques (spec 03, AC 22 a 24).
    pub perception: crate::report::perception::PerceptionBlock,
    /// Les 6 dimensions : score, médiane sectorielle, paragraphe.
    pub dimensions: Vec<DimensionBlock>,
    /// Radar des 6 dimensions (SVG plotters).
    pub radar_svg: String,
    /// Barres comparatives client vs médiane (SVG plotters).
    pub comparison_svg: String,
    /// Bloc cas d'usage, `None` si non renseigné par le client.
    pub use_case: Option<UseCaseBlock>,
    /// Plan d'action 30-60-90 jours (type partagé avec le scoring).
    pub action_plan: Recommendations,
    /// Méthodologie et sources académiques.
    pub methodology: Vec<SourceRef>,
    /// Couleurs, nom de société et mention de pied de page.
    pub branding: Branding,
}

/// Métadonnées d'en-tête du rapport.
#[derive(Debug, Clone, Serialize)]
pub struct ReportMeta {
    pub company_name: String,
    pub siren: String,
    /// Libellé lisible du secteur NAF, `None` si code absent.
    pub naf_label: Option<String>,
    /// Libellé lisible de la tranche d'effectif, `None` si absent.
    pub size_label: Option<String>,
    /// Date d'audit au format "JJ mois AAAA", localisee (ex "30 mai 2026" en FR,
    /// "30 May 2026" en EN), jour d'abord dans les deux locales.
    pub audit_date: String,
}

/// Résumé exécutif : 3 messages clés (AC 4 de la spec).
#[derive(Debug, Clone, Serialize)]
pub struct ExecutiveSummary {
    /// Point fort : meilleure dimension.
    pub force: String,
    /// Point faible : dimension la plus en retard (vs médiane si disponible).
    pub ecart: String,
    /// Action prioritaire : première reco a 30 jours.
    pub action: String,
}

/// Zone de cohérence entre auto-évaluation et signaux objectifs.
///
/// Seuils issus de SCORING.md : gap > +15 surévaluation, gap dans [-15, +15]
/// cohérence, gap < -15 sous-évaluation.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum GapZone {
    Surevaluation,
    Coherent,
    SousEvaluation,
}

impl GapZone {
    /// Détermine la zone a partir du gap de perception (SCORING.md).
    ///
    /// Le seuil +/- 15 n'est PAS duplique ici : il provient de
    /// [`crate::report::perception::PERCEPTION_THRESHOLD`], source de verite
    /// unique, compare en f32 sur le gap interne.
    pub fn from_gap(gap: f32) -> Self {
        let threshold = crate::report::perception::PERCEPTION_THRESHOLD as f32;
        if gap > threshold {
            Self::Surevaluation
        } else if gap < -threshold {
            Self::SousEvaluation
        } else {
            Self::Coherent
        }
    }

    /// Libellé FR de la zone, affiché dans la section score.
    fn label(&self) -> &'static str {
        match self {
            Self::Surevaluation => "Surévaluation probable",
            Self::Coherent => "Cohérence raisonnable",
            Self::SousEvaluation => "Potentiel sous-exploité",
        }
    }
}

/// Bloc score : global, niveau de maturité et gap de perception.
#[derive(Debug, Clone, Serialize)]
pub struct ScoreBlock {
    pub global: u8,
    /// Ex "Niveau 2 - Reproductible".
    pub level_label: String,
    /// Phrase descriptive du niveau (AI-CAM, Bruton et al. 2023).
    pub level_description: String,
    pub gap_perception: i8,
    pub gap_zone: GapZone,
    /// Libellé FR de la zone de gap.
    pub gap_zone_label: String,
}

/// Bloc d'une dimension : score, médiane et paragraphe explicatif.
#[derive(Debug, Clone, Serialize)]
pub struct DimensionBlock {
    pub key: &'static str,
    /// Libelle FR canonique de la dimension, verrouille par les tests et
    /// conserve pour la stabilite du contrat. N'est plus rendu par le template
    /// (qui lit `label`), pour eviter un libelle FR dans un PDF EN.
    pub label_fr: String,
    /// Libelle localise dans la locale du rendu, lu par le template Typst.
    pub label: String,
    pub score: u8,
    /// Médiane sectorielle p50, `None` si pas de benchmark.
    pub median: Option<u8>,
    pub paragraph: String,
}

/// Bloc cas d'usage prioritaire (AC 7 de la spec).
#[derive(Debug, Clone, Serialize)]
pub struct UseCaseBlock {
    pub description: String,
    /// Score de faisabilité sur 100 (arrondi).
    pub feasibility: u8,
    /// 3 conditions a lever pour rendre le cas d'usage livrable.
    pub conditions: Vec<String>,
}

/// Référence de la section méthodologie (RESEARCH_BASE.md).
#[derive(Debug, Clone, Serialize)]
pub struct SourceRef {
    pub author_year: String,
    pub title: String,
    pub url: String,
}

/// Marque Lunatech : couleurs et mention de pied de page.
#[derive(Debug, Clone, Serialize)]
pub struct Branding {
    pub company_name: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub footer: String,
}

impl ReportData {
    /// Construit les données complètes du rapport a partir du scoring, des
    /// recommandations et de la mediane sectorielle. Genere les deux SVG en
    /// interne (radar + barres) via charts. Aucun calcul cote Typst.
    pub fn build(
        config: &AppConfig,
        assessment: &Assessment,
        score: &Score,
        recs: &Recommendations,
        medians: Option<&DimensionScores>,
        locale: Locale,
    ) -> Result<Self, AppError> {
        // Chaines du catalogue pour la locale du rendu. Le rendu reste epingle FR
        // au site d'appel de production tant que la prose analytique n'est pas
        // traduite (decision tasks.md).
        let strings = Catalog::global().get(locale);

        // SVG générés en interne : le radar n'utilise que les scores client, les
        // barres comparent a la médiane (None géré par charts en dégradation).
        // Theme ivoire et bordeaux (spec 08) : palette claire du design system
        // (fond papier, profil bordeaux, encre) pour s'accorder au fond papier de
        // la page PDF. Libellés d'axe issus du catalogue de la locale (FR par
        // defaut), construits une fois avant le dessin.
        let theme = ChartTheme::light_paper();
        let labels = DimensionLabels::from_catalog(&strings.report.dimensions);
        let radar = radar_svg(&score.by_dimension, &theme, &labels)?;
        let comparison = comparison_bars_svg(&score.by_dimension, medians, &theme, &labels)?;

        let dimensions = build_dimensions(&score.by_dimension, medians, locale);
        let score_block = build_score_block(score, locale);

        // Bloc gap de perception (spec 03, AC 22 a 24), lu dans la locale propagee.
        let perception = crate::report::perception::build_perception_block(score, strings);
        let summary = build_summary(&dimensions, medians, recs, locale);
        let use_case = build_use_case(assessment, score, locale);
        let partial = is_partial(assessment);

        // Date d'audit stable (spec 03, AC 25/26) : finalisation si connue, sinon
        // creation, sinon l'instant courant. Cette MEME date alimente la portion
        // YYYYMMDD de la reference LUNA et le libelle `meta.audit_date`, pour que
        // la reference imprimee dans l'email (a la finalisation) et celle d'un
        // telechargement ulterieur soient identiques.
        let audit_instant = resolve_audit_instant(assessment);

        let meta = ReportMeta {
            company_name: assessment.company_name.clone(),
            siren: assessment.siren.clone(),
            naf_label: assessment.naf_code.as_deref().map(|c| naf_label(c, locale)),
            size_label: assessment
                .size_bucket
                .as_deref()
                .map(|b| size_label(b, locale)),
            audit_date: format_audit_date(audit_instant, locale),
        };

        // Numero de reference LUNA (spec 03, AC 25). La portion date est derivee
        // de `audit_instant` ; la partie XXXXXX reste deterministe sur
        // assessment.id.
        let reference = audit_reference(&assessment.id, audit_instant)
            .as_str()
            .to_string();

        // Annee courante derivee comme today_fr : year() renvoie un i32, borne en
        // u16 pour le calcul d'age (derive traite proprement l'annee aberrante).
        let current_year = {
            use chrono::Datelike;
            chrono::Utc::now().year().clamp(0, u16::MAX as i32) as u16
        };
        let company = crate::models::company_profile::derive(assessment, current_year, locale);

        // Provenance des donnees publiques : projection restitutive du blob
        // enrichment, infaillible (toujours 5 sources). Cf. spec 06.
        let data_sources =
            crate::report::provenance::derive(config, &assessment.enrichment, locale);

        let branding = Branding {
            company_name: config.company_name.clone(),
            primary_color: config.company_primary_color.clone(),
            secondary_color: config.company_secondary_color.clone(),
            footer: format!(
                "{}{}",
                config.company_name, strings.report.branding.footer_suffix
            ),
        };

        Ok(ReportData {
            locale,
            reference,
            contact_email: config.lunatech_contact_email.clone(),
            meta,
            company,
            data_sources,
            partial,
            summary,
            score: score_block,
            perception,
            dimensions,
            radar_svg: radar,
            comparison_svg: comparison,
            use_case,
            action_plan: recs.clone(),
            methodology: methodology(),
            branding,
        })
    }
}

/// Arrondit et borne un score flottant en u8 [0, 100].
fn to_u8(value: f32) -> u8 {
    value.round().clamp(0.0, 100.0) as u8
}

/// Interpole un placeholder `{name}` du catalogue par sa valeur. Le motif est
/// remplace tel quel ; absent du gabarit, le remplacement est sans effet.
fn interp(template: &str, name: &str, value: &str) -> String {
    template.replace(&format!("{{{name}}}"), value)
}

/// Construit les 6 blocs de dimension dans l'ordre canonique.
fn build_dimensions(
    scores: &DimensionScores,
    medians: Option<&DimensionScores>,
    locale: Locale,
) -> Vec<DimensionBlock> {
    let client = ordered(scores);
    let median = medians.map(ordered);
    let dim_strings = &Catalog::global().get(locale).report.dimensions;

    DIMENSION_LABELS
        .iter()
        .enumerate()
        .map(|(i, (key, label))| {
            let value = to_u8(client[i]);
            let median_value = median.map(|m| to_u8(m[i]));
            // `label_fr` reste le libelle FR canonique (consomme tel quel par le
            // template et verrouille par les tests). Le nom interpole dans la
            // prose suit la locale du rendu.
            let localized_label = localized_dimension_label(dim_strings, key);
            DimensionBlock {
                key,
                label_fr: (*label).to_string(),
                label: localized_label.to_string(),
                score: value,
                median: median_value,
                paragraph: dimension_paragraph(localized_label, value, median_value, locale),
            }
        })
        .collect()
}

/// Retourne les 6 scores dans l'ordre canonique des dimensions.
fn ordered(scores: &DimensionScores) -> [f32; 6] {
    [
        scores.strategy,
        scores.data,
        scores.infrastructure,
        scores.talent,
        scores.governance,
        scores.culture,
    ]
}

/// Renvoie le libelle d'une dimension dans la locale du catalogue, par clé
/// canonique. La clé provient de [`DIMENSION_LABELS`], donc le `_` est inatteignable.
fn localized_dimension_label<'a>(dims: &'a crate::i18n::DimensionStrings, key: &str) -> &'a str {
    match key {
        "strategy" => &dims.strategy,
        "data" => &dims.data,
        "infrastructure" => &dims.infrastructure,
        "talent" => &dims.talent,
        "governance" => &dims.governance,
        _ => &dims.culture,
    }
}

/// Paragraphe expliquant le score d'une dimension, par paliers (faible < 40,
/// moyen 40-69, fort >= 70), dans la locale donnée. Chaines tirees du catalogue.
/// Sans em dash.
fn dimension_paragraph(label: &str, score: u8, median: Option<u8>, locale: Locale) -> String {
    let p = &Catalog::global().get(locale).report.dimension_paragraph;
    let template = if score < 40 {
        &p.low
    } else if score < 70 {
        &p.medium
    } else {
        &p.high
    };
    let base = interp(template, "label", label);

    let suffix = match median {
        Some(m) if score > m => Some(interp(&p.median_above, "median", &m.to_string())),
        Some(m) if score < m => Some(interp(&p.median_below, "median", &m.to_string())),
        Some(m) => Some(interp(&p.median_in, "median", &m.to_string())),
        None => None,
    };

    match suffix {
        Some(s) => format!("{base} {s}"),
        None => base,
    }
}

/// Construit le bloc score (niveau AI-CAM + zone de gap), dans la locale donnée.
fn build_score_block(score: &Score, locale: crate::i18n::Locale) -> ScoreBlock {
    let gap_zone = GapZone::from_gap(score.gap_perception);
    ScoreBlock {
        global: to_u8(score.global),
        level_label: score.level.label(locale),
        level_description: score.level.description(locale).to_string(),
        gap_perception: score.gap_perception.round().clamp(-100.0, 100.0) as i8,
        gap_zone,
        gap_zone_label: gap_zone.label().to_string(),
    }
}

/// Dérive le résumé exécutif : force = meilleure dimension, écart = dimension la
/// plus en retard (la plus en dessous de la médiane si disponible, sinon la plus
/// basse), action = première reco a 30 jours.
fn build_summary(
    dimensions: &[DimensionBlock],
    medians: Option<&DimensionScores>,
    recs: &Recommendations,
    locale: Locale,
) -> ExecutiveSummary {
    let strings = Catalog::global().get(locale);
    let s = &strings.report.summary;
    let dims = &strings.report.dimensions;

    let force = dimensions
        .iter()
        .max_by_key(|d| d.score)
        .map(|d| {
            let label = localized_dimension_label(dims, d.key);
            interp(
                &interp(&s.strength, "label", label),
                "score",
                &d.score.to_string(),
            )
        })
        .unwrap_or_else(|| s.strength_pending.clone());

    // Écart : si une médiane est disponible, on prend la dimension dont l'écart a
    // la médiane est le plus négatif ; sinon la dimension la plus basse.
    let weakest = if medians.is_some() {
        dimensions
            .iter()
            .filter_map(|d| d.median.map(|m| (d, d.score as i16 - m as i16)))
            .min_by_key(|(_, delta)| *delta)
            .map(|(d, _)| d)
    } else {
        dimensions.iter().min_by_key(|d| d.score)
    }
    .or_else(|| dimensions.iter().min_by_key(|d| d.score));

    let ecart = weakest
        .map(|d| {
            let label = localized_dimension_label(dims, d.key);
            interp(
                &interp(&s.gap, "label", label),
                "score",
                &d.score.to_string(),
            )
        })
        .unwrap_or_else(|| s.gap_pending.clone());

    let action = recs
        .thirty_days
        .first()
        .map(|a| interp(&s.action, "action", &a.title))
        .unwrap_or_else(|| s.action_pending.clone());

    ExecutiveSummary {
        force,
        ecart,
        action,
    }
}

/// Construit le bloc cas d'usage, `None` si les réponses Q12 a Q15 sont
/// absentes. Les 3 conditions sont dérivées du score de faisabilité.
fn build_use_case(assessment: &Assessment, score: &Score, locale: Locale) -> Option<UseCaseBlock> {
    let answered = USE_CASE_ANSWER_KEYS
        .iter()
        .any(|k| has_answer(&assessment.answers, k));
    if !answered {
        return None;
    }

    let uc = &Catalog::global().get(locale).report.use_case;
    let description = assessment
        .answers
        .get("q12_usecase")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| uc.default_description.clone());

    Some(UseCaseBlock {
        description,
        feasibility: to_u8(score.score_usecase),
        conditions: use_case_conditions(locale),
    })
}

/// Trois conditions génériques mais pertinentes pour rendre un cas d'usage
/// livrable, dans la locale donnée. Sans em dash.
fn use_case_conditions(locale: Locale) -> Vec<String> {
    let d = &Catalog::global().get(locale).report.defaults;
    vec![d.action1.clone(), d.action2.clone(), d.action3.clone()]
}

/// Vrai si une clé de réponse est présente et non nulle.
fn has_answer(answers: &serde_json::Value, key: &str) -> bool {
    answers.get(key).map(|v| !v.is_null()).unwrap_or(false)
}

/// Heuristique de complétude : l'audit est partiel si la majorité (plus de la
/// moitié) des réponses clés des 6 dimensions est absente.
fn is_partial(assessment: &Assessment) -> bool {
    let present = DIMENSION_ANSWER_KEYS
        .iter()
        .filter(|k| has_answer(&assessment.answers, k))
        .count();
    present * 2 < DIMENSION_ANSWER_KEYS.len()
}

/// Resout l'instant d'audit servant a la fois a la portion date de la reference
/// LUNA et au libelle `meta.audit_date` (spec 03, AC 25/26).
///
/// Cascade : `completed_at` (finalisation) si parsable, sinon `created_at`, sinon
/// l'instant courant. Le parsing ISO est tolerant : un champ illisible retombe
/// sur la source suivante sans paniquer (pas d'`unwrap`).
fn resolve_audit_instant(assessment: &Assessment) -> chrono::DateTime<chrono::Utc> {
    assessment
        .completed_at
        .as_deref()
        .and_then(parse_iso)
        .or_else(|| assessment.created_at.as_deref().and_then(parse_iso))
        .unwrap_or_else(chrono::Utc::now)
}

/// Parse une date ISO 8601 (RFC 3339) stockee en TEXT vers `DateTime<Utc>`.
///
/// Tolerante : renvoie `None` (jamais de panic) si la chaine n'est pas une date
/// RFC 3339 valide, ce qui permet le repli sur la source suivante.
fn parse_iso(raw: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|d| d.with_timezone(&chrono::Utc))
        .ok()
}

/// Sources de la section méthodologie, codées depuis RESEARCH_BASE.md.
fn methodology() -> Vec<SourceRef> {
    let s = |author_year: &str, title: &str, url: &str| SourceRef {
        author_year: author_year.to_string(),
        title: title.to_string(),
        url: url.to_string(),
    };
    vec![
        s(
            "Cisco 2025",
            "AI Readiness Index",
            "https://www.cisco.com/c/m/en_us/solutions/ai/readiness-index/methodology.html",
        ),
        s(
            "NIST 2023",
            "AI Risk Management Framework",
            "https://www.nist.gov/itl/ai-risk-management-framework",
        ),
        s(
            "Sadiq et al. 2021",
            "An Artificial Intelligence Maturity Model",
            "https://peerj.com/articles/cs-661/",
        ),
        s(
            "Bruton et al. 2023",
            "AI Capability Assessment Model (AI-CAM)",
            "https://arxiv.org/abs/2305.15922",
        ),
        s(
            "Schaefer et al. 2024",
            "Organizational AI Readiness",
            "https://link.springer.com/article/10.1007/s10796-024-10528-4",
        ),
        s(
            "Hradecky et al. 2023",
            "Organizational readiness for AI adoption",
            "https://www.sciencedirect.com/science/article/pii/S266709682300040X",
        ),
        s(
            "AlSheibani et al. 2024",
            "AI readiness factors",
            "https://www.sciencedirect.com/science/article/pii/S2666764924000511",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MaturityLevel;
    use crate::scoring::{ActionItem, Effort};

    fn config() -> AppConfig {
        AppConfig::for_tests()
    }

    fn dims() -> DimensionScores {
        DimensionScores {
            strategy: 40.0,
            data: 65.0,
            infrastructure: 30.0,
            talent: 55.0,
            governance: 20.0,
            culture: 70.0,
        }
    }

    fn score_with(gap: f32) -> Score {
        let by_dimension = dims();
        Score {
            global: 48.0,
            level: MaturityLevel::from_score(48.0),
            by_dimension,
            gap_perception: gap,
            score_self: 50.0,
            score_external: 50.0 - gap,
            score_usecase: 62.0,
        }
    }

    fn recs() -> Recommendations {
        Recommendations {
            thirty_days: vec![ActionItem {
                title: "Cadrer la stratégie AI".into(),
                description: "Réunissez un comité de pilotage AI.".into(),
                effort: Effort::Moyen,
                effort_label: "moyen".into(),
                mapping: "Lunatech AI Strategy Sprint".into(),
            }],
            sixty_days: vec![],
            ninety_days: vec![],
        }
    }

    fn complete_assessment() -> Assessment {
        Assessment {
            id: "a1".into(),
            siren: "123456789".into(),
            company_name: "Acme".into(),
            naf_code: Some("62.01Z".into()),
            size_bucket: Some("PE".into()),
            answers: serde_json::json!({
                "q3_stage": "pilote",
                "q4_roadmap": "oui",
                "q5_data": "partielles",
                "q6_stack": "cloud",
                "q7_talents": "interne",
                "q8_governance": "charte",
                "q9_culture": "ouverte",
                "q10_budget": "alloue",
                "q12_usecase": "Automatiser le support client.",
                "q13_data": "a_nettoyer",
                "q14_sponsor": "comex",
                "q15_horizon": "3_6"
            }),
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

    fn empty_assessment() -> Assessment {
        Assessment {
            id: "a2".into(),
            siren: "987654321".into(),
            company_name: "Vide".into(),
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
    fn reference_et_date_derivent_de_completed_at() {
        // completed_at fixe -> portion date LUNA et libelle audit_date stables et
        // identiques d'un build a l'autre (AC 25/26 : reference reproductible).
        let mut a = complete_assessment();
        a.completed_at = Some("2026-05-30T12:00:00+00:00".to_string());
        a.created_at = Some("2026-01-01T00:00:00+00:00".to_string());

        let d1 = ReportData::build(&config(), &a, &score_with(0.0), &recs(), None, Locale::Fr)
            .expect("build 1");
        let d2 = ReportData::build(&config(), &a, &score_with(0.0), &recs(), None, Locale::Fr)
            .expect("build 2");

        // completed_at prime sur created_at : portion date du 30 mai 2026.
        assert!(
            d1.reference.starts_with("LUNA-20260530-"),
            "reference attendue sur le 30 mai 2026, obtenu {}",
            d1.reference
        );
        assert_eq!(d1.meta.audit_date, "30 mai 2026");
        // Determinisme : deux builds donnent exactement la meme reference.
        assert_eq!(d1.reference, d2.reference);
    }

    #[test]
    fn contact_email_est_peuple_depuis_la_config() {
        // L'email de contact de la section "Prochaines etapes" (spec 03, AC 28)
        // est repris tel quel de config.lunatech_contact_email, jamais de l'email
        // du client.
        let data = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            Locale::Fr,
        )
        .expect("build avec contact_email");
        assert_eq!(data.contact_email, config().lunatech_contact_email);
        assert_eq!(data.contact_email, "ai-audit@lunatech.com");
    }

    #[test]
    fn date_repli_sur_created_at_puis_now() {
        // completed_at absent : on retombe sur created_at.
        let mut a = complete_assessment();
        a.completed_at = None;
        a.created_at = Some("2026-01-15T00:00:00+00:00".to_string());
        let d = ReportData::build(&config(), &a, &score_with(0.0), &recs(), None, Locale::Fr)
            .expect("build repli created_at");
        assert!(d.reference.starts_with("LUNA-20260115-"));
        assert_eq!(d.meta.audit_date, "15 janvier 2026");

        // Les deux absents : la fonction reste construisible (repli sur now), sans
        // assertion de valeur (now n'est pas deterministe).
        let mut b = complete_assessment();
        b.completed_at = None;
        b.created_at = None;
        let _ = ReportData::build(&config(), &b, &score_with(0.0), &recs(), None, Locale::Fr)
            .expect("build repli now");
    }

    #[test]
    fn build_assessment_complet() {
        let data = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build complet");

        assert_eq!(data.dimensions.len(), 6);
        assert!(!data.partial);
        assert!(data.use_case.is_some());
        assert!(!data.radar_svg.is_empty());
        assert!(!data.comparison_svg.is_empty());
    }

    #[test]
    fn gap_zone_aux_seuils() {
        // gap = +16 -> Surevaluation
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(16.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert_eq!(d.score.gap_zone, GapZone::Surevaluation);

        // gap = 0 -> Coherent
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert_eq!(d.score.gap_zone, GapZone::Coherent);

        // gap = -16 -> SousEvaluation
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(-16.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert_eq!(d.score.gap_zone, GapZone::SousEvaluation);
    }

    #[test]
    fn niveau_ai_cam_correct() {
        // global = 48 -> Reproductible (40-59).
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert_eq!(d.score.level_label, "Niveau 2 - Reproductible");
        assert_eq!(
            d.score.level_description,
            "Premiers projets en production, processus émergents."
        );
    }

    #[test]
    fn assessment_incomplet_partial_et_use_case_none() {
        let d = ReportData::build(
            &config(),
            &empty_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build incomplet");
        assert!(d.partial);
        assert!(d.use_case.is_none());
    }

    #[test]
    fn dimension_answer_keys_reste_a_huit_sans_les_nouvelles_questions() {
        // Spec 11, decision du plan : les nouvelles questions q5b/q7b/q9b sont
        // explicitement tolerees a l'absence (critere 7), donc elles ne doivent
        // PAS entrer dans le seuil de completude. Les ajouter ferait basculer
        // tous les audits legacy et le seed en "partiel". Le tableau reste a 8
        // cles historiques. Ce test verrouille cette decision a la source.
        assert_eq!(
            DIMENSION_ANSWER_KEYS.len(),
            8,
            "le seuil de completude doit rester a 8 cles historiques"
        );
        for nouvelle in ["q5b_data_gov", "q7b_talent_training", "q9b_culture_exec"] {
            assert!(
                !DIMENSION_ANSWER_KEYS.contains(&nouvelle),
                "{nouvelle} ne doit PAS figurer dans le seuil de completude"
            );
        }
    }

    #[test]
    fn audit_avec_huit_cles_historiques_sans_nouvelles_non_marque_partiel() {
        // Comportemental : un audit qui porte les 8 reponses historiques mais
        // AUCUNE des nouvelles (q5b/q7b/q9b) reste un audit complet. C'est
        // exactement le cas du seed et des audits legacy : la tolerance a
        // l'absence des nouvelles questions ne doit pas degrader l'affichage.
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build complet sans nouvelles questions");
        assert!(
            !d.partial,
            "un audit aux 8 cles historiques, sans q5b/q7b/q9b, ne doit pas etre partiel"
        );
    }

    #[test]
    fn serialisation_json_reussit() {
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        let json = serde_json::to_string(&d).expect("sérialisation JSON");
        assert!(json.contains("\"company_name\""));
        assert!(json.contains("\"methodology\""));
    }

    #[test]
    fn libelles_fr_des_dimensions() {
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        let labels: Vec<&str> = d.dimensions.iter().map(|x| x.label_fr.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "Stratégie",
                "Données",
                "Infrastructure",
                "Talents",
                "Gouvernance",
                "Culture"
            ]
        );
    }

    #[test]
    fn methodologie_au_moins_sept_sources() {
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert!(d.methodology.len() >= 7);
        assert!(d
            .methodology
            .iter()
            .any(|s| s.author_year.contains("Cisco")));
        assert!(d
            .methodology
            .iter()
            .any(|s| s.author_year.contains("Bruton")));
    }

    #[test]
    fn mediane_renseignee_quand_disponible() {
        let medians = DimensionScores {
            strategy: 50.0,
            data: 50.0,
            infrastructure: 45.0,
            talent: 48.0,
            governance: 40.0,
            culture: 52.0,
        };
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            Some(&medians),
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert!(d.dimensions.iter().all(|x| x.median.is_some()));

        let d_sans = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert!(d_sans.dimensions.iter().all(|x| x.median.is_none()));
    }

    #[test]
    fn aucun_texte_avec_em_dash() {
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        let json = serde_json::to_string(&d).expect("json");
        assert!(!json.contains('\u{2014}'), "pas d'em dash dans les textes");
    }

    /// Parcourt récursivement une valeur JSON et applique `f` a chaque chaine.
    fn for_each_string(value: &serde_json::Value, f: &mut impl FnMut(&str)) {
        match value {
            serde_json::Value::String(s) => f(s),
            serde_json::Value::Array(arr) => {
                for v in arr {
                    for_each_string(v, f);
                }
            }
            serde_json::Value::Object(map) => {
                for (k, v) in map {
                    f(k);
                    for_each_string(v, f);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn gap_zone_aux_bornes_quinze() {
        // Contrat SCORING.md : -15 <= gap <= +15 reste cohérent. On verrouille
        // les bornes exactes (les tests existants couvrent +16 / 0 / -16).
        let plus_quinze = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(15.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert_eq!(
            plus_quinze.score.gap_zone,
            GapZone::Coherent,
            "gap = +15 doit rester cohérent (borne inclusive)"
        );

        let moins_quinze = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(-15.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert_eq!(
            moins_quinze.score.gap_zone,
            GapZone::Coherent,
            "gap = -15 doit rester cohérent (borne inclusive)"
        );
    }

    #[test]
    fn serialisation_typst_champs_stables() {
        // Contrat avec T-01-10 (template Typst lit ces clés via json.decode).
        // On verrouille les noms de champs racine et le format des SVG injectés.
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        let v = serde_json::to_value(&d).expect("to_value");
        let obj = v.as_object().expect("racine objet");

        for key in [
            "meta",
            "company",
            "data_sources",
            "partial",
            "summary",
            "score",
            "dimensions",
            "radar_svg",
            "comparison_svg",
            "use_case",
            "action_plan",
            "methodology",
            "branding",
        ] {
            assert!(obj.contains_key(key), "champ racine manquant : {key}");
        }

        // Les SVG sont réellement injectés (pas des chaines vides ou un placeholder).
        let radar = v["radar_svg"].as_str().expect("radar_svg chaine");
        let comparison = v["comparison_svg"].as_str().expect("comparison_svg chaine");
        assert!(
            radar.trim_start().starts_with("<svg"),
            "radar_svg doit etre un vrai SVG, début : {:?}",
            &radar[..radar.len().min(40)]
        );
        assert!(
            comparison.trim_start().starts_with("<svg"),
            "comparison_svg doit etre un vrai SVG"
        );

        // Sous-objets stables consommés par le template.
        assert!(v["summary"]["force"].is_string());
        assert!(v["summary"]["ecart"].is_string());
        assert!(v["summary"]["action"].is_string());
        assert!(v["score"]["global"].is_u64());
        assert!(
            v["score"]["gap_zone"].is_string(),
            "gap_zone sérialisé en variante"
        );
        assert!(v["meta"]["company_name"].is_string());

        // Bloc company (spec 10) : champs obligatoires en chaine, optionnels
        // presents comme cles (string ou null), contrat avec la couverture Typst.
        let company = v["company"].as_object().expect("company objet");
        assert!(v["company"]["company_name"].is_string());
        assert!(v["company"]["siren"].is_string());
        for key in [
            "naf_label",
            "size_label",
            "created_year",
            "age_years",
            "age_context",
            "address",
        ] {
            assert!(
                company.contains_key(key),
                "champ company optionnel manquant : {key}"
            );
        }

        // Bloc data_sources (spec 06) : tableau dont chaque entree expose les
        // champs consommes par la section provenance du template Typst.
        let sources = v["data_sources"].as_array().expect("data_sources tableau");
        assert!(!sources.is_empty(), "data_sources ne doit pas etre vide");
        for src in sources {
            for key in ["label", "contribution", "state", "state_label"] {
                assert!(src.get(key).is_some(), "champ data_source manquant : {key}");
            }
        }
    }

    #[test]
    fn company_beneficie_du_repli_enrichment_la_ou_meta_omettait() {
        // Colonnes naf_code / size_bucket a None, mais enrichment.sirene riche :
        // le bloc company doit remplir naf_label et size_label par repli, la ou
        // ReportMeta (qui ne lit que les colonnes) les laisse a None.
        let mut assessment = empty_assessment();
        assessment.enrichment = serde_json::json!({
            "sirene": { "naf_code": "62.01Z", "size_bucket": "PE" }
        });

        let d = ReportData::build(
            &config(),
            &assessment,
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build avec repli enrichment");

        // ReportMeta ne lit que les colonnes : reste vide.
        assert!(d.meta.naf_label.is_none());
        assert!(d.meta.size_label.is_none());

        // Le bloc company beneficie du repli enrichment.
        assert_eq!(
            d.company.naf_label.as_deref(),
            Some("Information et communication")
        );
        assert_eq!(d.company.size_label.as_deref(), Some("Petite entreprise"));
    }

    #[test]
    fn serialisation_action_plan_trois_horizons() {
        // Le template attend les 3 horizons sous leurs noms de champ exacts.
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        let v = serde_json::to_value(&d.action_plan).expect("to_value action_plan");

        for horizon in ["thirty_days", "sixty_days", "ninety_days"] {
            assert!(
                v[horizon].is_array(),
                "horizon {horizon} absent ou non tableau"
            );
        }
        // Le plan injecté est bien celui passé en argument (1 action a 30 jours).
        assert_eq!(v["thirty_days"].as_array().expect("tableau").len(), 1);
        assert_eq!(v["thirty_days"][0]["title"], "Cadrer la stratégie AI");
    }

    #[test]
    fn serialisation_methodology_objets_complets() {
        // Chaque source doit exposer author_year, title et url non vides, avec
        // une URL http(s) (la section méthodologie cite les sources cliquables).
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        let v = serde_json::to_value(&d.methodology).expect("to_value methodology");
        let arr = v.as_array().expect("methodology tableau");
        assert!(arr.len() >= 7, "au moins 7 sources attendues");

        for src in arr {
            let author = src["author_year"].as_str().expect("author_year chaine");
            let title = src["title"].as_str().expect("title chaine");
            let url = src["url"].as_str().expect("url chaine");
            assert!(!author.trim().is_empty(), "author_year vide");
            assert!(!title.trim().is_empty(), "title vide");
            assert!(
                url.starts_with("http://") || url.starts_with("https://"),
                "url non absolue : {url}"
            );
        }
    }

    #[test]
    fn prose_en_traduite_sans_fr_residuelle() {
        // En locale En, la prose analytique (dimensions, resume, cas d'usage,
        // footer) doit etre traduite : aucune phrase FR caracteristique ne doit
        // subsister, et les marqueurs EN attendus doivent apparaitre.
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            Locale::En,
        )
        .expect("build En");

        let para = d
            .dimensions
            .iter()
            .map(|x| x.paragraph.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            !para.contains("La dimension"),
            "prose de dimension non traduite en En : {para}"
        );
        assert!(
            para.contains("dimension is"),
            "marqueur EN attendu dans la prose de dimension : {para}"
        );

        assert!(!d.summary.force.contains("point fort"));
        assert!(d.summary.force.contains("Your strength"));
        assert!(!d.summary.ecart.contains("écart"));
        assert!(d.summary.action.contains("Priority action"));

        let uc = d.use_case.expect("use case present");
        assert!(uc.conditions.iter().all(|c| !c.contains("Sécuriser")));
        assert!(uc
            .conditions
            .iter()
            .any(|c| c.contains("executive sponsor")));

        assert!(
            d.branding
                .footer
                .contains("AI-Readiness Audit. Confidential"),
            "footer EN attendu : {}",
            d.branding.footer
        );
    }

    #[test]
    fn summary_force_max_et_ecart_min_sans_mediane() {
        // Sans médiane : force = dimension au score max (culture 70),
        // écart = dimension au score min (governance 20). Cf. dims().
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert!(
            d.summary.force.contains("Culture"),
            "force attendue sur Culture, obtenu : {}",
            d.summary.force
        );
        assert!(
            d.summary.ecart.contains("Gouvernance"),
            "écart attendu sur Gouvernance, obtenu : {}",
            d.summary.ecart
        );
        // L'action reprend la première reco a 30 jours.
        assert!(d.summary.action.contains("Cadrer la stratégie AI"));
    }

    #[test]
    fn mediane_change_le_choix_de_l_ecart() {
        // dims() : strategy 40, governance 20 (min absolu).
        // Médiane choisie pour que l'écart relatif le plus négatif soit sur
        // Stratégie (40 - 90 = -50) et non sur Gouvernance (20 - 25 = -5).
        // Cela prouve que la médiane change réellement le choix de l'écart.
        let medians = DimensionScores {
            strategy: 90.0,
            data: 60.0,
            infrastructure: 30.0,
            talent: 55.0,
            governance: 25.0,
            culture: 60.0,
        };
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            Some(&medians),
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert!(
            d.summary.ecart.contains("Stratégie"),
            "avec médiane, l'écart doit basculer sur Stratégie, obtenu : {}",
            d.summary.ecart
        );

        // Contrôle négatif : sans médiane, le même score donnait Gouvernance.
        let sans = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        assert!(
            sans.summary.ecart.contains("Gouvernance"),
            "sans médiane, l'écart reste sur le min absolu (Gouvernance)"
        );
    }

    #[test]
    fn medianes_p50_arrondies_et_coherentes() {
        // Chaque DimensionBlock.median doit valoir le p50 arrondi en u8, dans
        // l'ordre canonique. On vérifie l'arrondi (45.6 -> 46) et l'ordre.
        let medians = DimensionScores {
            strategy: 50.0,
            data: 49.4,
            infrastructure: 45.6,
            talent: 48.0,
            governance: 40.0,
            culture: 52.0,
        };
        let d = ReportData::build(
            &config(),
            &complete_assessment(),
            &score_with(0.0),
            &recs(),
            Some(&medians),
            crate::i18n::Locale::Fr,
        )
        .expect("build");
        let by_key: std::collections::HashMap<&str, Option<u8>> =
            d.dimensions.iter().map(|x| (x.key, x.median)).collect();
        assert_eq!(by_key["strategy"], Some(50));
        assert_eq!(by_key["data"], Some(49), "49.4 doit s'arrondir a 49");
        assert_eq!(
            by_key["infrastructure"],
            Some(46),
            "45.6 doit s'arrondir a 46"
        );
        assert_eq!(by_key["governance"], Some(40));
    }

    #[test]
    fn build_robuste_meta_degradee_et_recs_vides() {
        // meta dégradée (naf/size None) + plan d'action vide : aucun panic,
        // les libellés tombent en None, summary.action prend son fallback.
        let recs_vides = Recommendations {
            thirty_days: vec![],
            sixty_days: vec![],
            ninety_days: vec![],
        };
        let d = ReportData::build(
            &config(),
            &empty_assessment(),
            &score_with(0.0),
            &recs_vides,
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build ne doit pas paniquer en mode dégradé");

        assert!(d.meta.naf_label.is_none());
        assert!(d.meta.size_label.is_none());
        assert!(
            d.summary.action.contains("complétez votre audit"),
            "action de fallback attendue, obtenu : {}",
            d.summary.action
        );
        // La sérialisation reste valide et sans em dash en mode dégradé.
        let v = serde_json::to_value(&d).expect("to_value dégradé");
        let mut had_em_dash = false;
        for_each_string(&v, &mut |s| {
            if s.contains('\u{2014}') {
                had_em_dash = true;
            }
        });
        assert!(!had_em_dash, "em dash détecté en mode dégradé");
    }

    // AC 27 (property-based deterministe) : quel que soit l'email renseigne sur
    // l'assessment, il ne doit JAMAIS fuir dans la serialisation JSON du
    // ReportData (le payload injecte tel quel dans le template Typst). On balaie
    // 50 emails fictifs varies (formes simples, points, plus, tirets, sous-
    // domaines) plutot qu'un seul, pour couvrir les variantes de formatage sans
    // dependance a proptest. Boucle deterministe : reproductible a l'identique.
    #[test]
    fn ac27_email_ne_fuit_jamais_dans_la_serialisation_json() {
        // Genere 50 emails varies et deterministes.
        let mut emails: Vec<String> = (0..40).map(|i| format!("user{i}@domain{i}.test")).collect();
        // Quelques formes particulieres : point, plus, tiret, sous-domaine, casse.
        emails.extend(
            [
                "prenom.nom@example.test",
                "prenom+tag@example.test",
                "prenom-nom@sub.example.test",
                "p.r.e.n.o.m@example.test",
                "MAJUSCULES@Example.Test",
                "chiffre123@domaine-456.test",
                "a@b.test",
                "tres.long.identifiant.client@service.interne.example.test",
                "nom+audit+2026@example.test",
                "client_underscore@example.test",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        assert_eq!(emails.len(), 50, "on doit balayer exactement 50 emails");

        for email in &emails {
            let mut assessment = complete_assessment();
            assessment.email = Some(email.clone());

            let data = ReportData::build(
                &config(),
                &assessment,
                &score_with(0.0),
                &recs(),
                None,
                crate::i18n::Locale::Fr,
            )
            .expect("build ReportData avec email");

            let json = serde_json::to_string(&data).expect("serialisation JSON du ReportData");
            assert!(
                !json.contains(email.as_str()),
                "l'email {email} ne doit pas apparaitre dans la serialisation JSON du ReportData (AC 27)"
            );
        }
    }
}
