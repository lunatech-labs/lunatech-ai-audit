//! Catalogue de chaines bilingues, charge depuis les fichiers TOML statiques.
//!
//! Les structs ci-dessous sont le miroir typer des sections des fichiers
//! `locales/fr.toml` et `locales/en.toml`. Comme les deux locales partagent les
//! memes structs, la parite structurelle des cles est garantie a la compilation.
//! `#[serde(deny_unknown_fields)]` detecte toute cle orpheline dans les TOML.
//!
//! La derive `Serialize` sert a injecter le catalogue dans le payload JSON Typst.

use std::sync::OnceLock;

use super::Locale;

/// Ensemble complet des chaines pour une locale.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strings {
    pub report: ReportStrings,
    pub email: EmailStrings,
    pub results_page: ResultsPageStrings,
    pub cta: CtaStrings,
    pub errors: ErrorStrings,
    pub recommendations: RecommendationStrings,
    pub naf: NafStrings,
    pub size: SizeStrings,
    pub date: DateStrings,
    pub company: CompanyStrings,
    pub extended: ExtendedStrings,
    pub disambiguation: DisambiguationStrings,
}

/// Chaines des pages de desambiguisation d'entreprise (spec 12) : selection
/// d'entite et selection d'etablissement a la recherche par nom.
///
/// Ces chaines alimentent des PAGES WEB (HTML), elles sont donc redigees en
/// francais avec les accents corrects, contrairement aux sections du PDF. Le
/// rendu reste epingle FR (coherent specs 02/03). `establishments_suffix`
/// s'affiche apres le nombre d'etablissements ouverts. Sans em dash ni emoji.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisambiguationStrings {
    pub entity_title: String,
    pub entity_intro: String,
    pub entity_truncated: String,
    pub no_result_title: String,
    pub no_result_body: String,
    pub label_siren: String,
    pub label_siret: String,
    pub label_activity: String,
    pub establishments_suffix: String,
    pub establishment_title: String,
    pub establishment_intro: String,
    pub establishment_siege_label: String,
    pub establishment_degraded: String,
    pub submit_button: String,
    /// Libelle du lien de retour propose sur la page d'absence de resultat.
    pub back_home: String,
}

/// Chaines de l'audit etendu multi-repondants (spec 02) : titres et intros des
/// sections du rapport etendu, libelles de profil, avertissement d'echantillon
/// faible, et contenu de l'email d'invitation.
///
/// `low_sample_warning` interpole `{count}` ; `friction_line` interpole `{gap}`,
/// `{highest}` et `{lowest}` ; `invitation_deadline` interpole `{date}`. Tous
/// les autres champs sont des libelles fixes. Sans em dash ni emoji.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtendedStrings {
    pub consensus_title: String,
    pub consensus_intro: String,
    pub consensus_mean_label: String,
    pub consensus_stddev_label: String,
    pub consensus_sample_label: String,
    pub low_sample_warning: String,
    pub heatmap_title: String,
    pub heatmap_intro: String,
    pub heatmap_alt: String,
    pub frictions_title: String,
    pub frictions_intro: String,
    pub friction_line: String,
    pub verbatims_title: String,
    pub verbatims_intro: String,
    pub plan_title: String,
    pub plan_intro: String,
    pub role_decideur: String,
    pub role_manager: String,
    pub role_technique: String,
    pub role_operationnel: String,
    pub invitation_subject: String,
    pub invitation_greeting: String,
    pub invitation_intro: String,
    pub invitation_cta: String,
    pub invitation_anonymity: String,
    pub invitation_deadline: String,
    pub invitation_signature: String,
}

/// Libelles des 21 sections NAF rev. 2 (lettres A a U), via leur correspondance
/// avec les sections NACE rev. 2 (libelles EN officiels Eurostat). La cle est la
/// lettre de section en minuscule. Le repli sur le code brut, quand la section
/// est inconnue, reste cote Rust (graceful degradation).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NafStrings {
    pub a: String,
    pub b: String,
    pub c: String,
    pub d: String,
    pub e: String,
    pub f: String,
    pub g: String,
    pub h: String,
    pub i: String,
    pub j: String,
    pub k: String,
    pub l: String,
    pub m: String,
    pub n: String,
    pub o: String,
    pub p: String,
    pub q: String,
    pub r: String,
    pub s: String,
    pub t: String,
    pub u: String,
}

/// Libelles lisibles des 5 tranches d'effectif (codes INSEE simplifies). Le repli
/// sur le code brut, quand la tranche est inconnue, reste cote Rust.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeStrings {
    pub tpe: String,
    pub pe: String,
    pub me: String,
    pub eti: String,
    pub ge: String,
}

/// Noms des 12 mois pour le formatage localise de la date d'audit. L'ordre de
/// format reste "JJ mois AAAA" dans les deux locales (jour d'abord), seule la
/// liste de noms change. La sortie FR reproduit a l'identique l'ancien `today_fr`.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DateStrings {
    pub months: Vec<String>,
}

/// Libelles de prose du profil entreprise affiche en couverture (voir
/// `src/models/company_profile.rs`). `age_zero` ne porte pas de placeholder ;
/// `age_one`/`age_many` interpolent `{years}` (annee unique ou pluriel).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanyStrings {
    pub age_zero: String,
    pub age_one: String,
    pub age_many: String,
}

/// Libelles du bloc d'identification de la couverture (template
/// `sections/cover.typ`) : intitule de chaque champ du dossier entreprise.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverStrings {
    pub field_siren: String,
    pub field_sector: String,
    pub field_workforce: String,
    pub field_seniority: String,
    pub field_hq: String,
    pub field_date: String,
    /// Suffixe d'anciennete "{years} ans", `created` interpole l'annee de
    /// creation. `seniority_with_year` compose les deux. Sans em dash.
    pub seniority_years: String,
    pub seniority_with_year: String,
}

/// Libelles du bandeau d'audit partiel (template `components.typ`). `title` est
/// l'amorce en gras, `body` l'invitation a completer le questionnaire.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartialStrings {
    pub title: String,
    pub body: String,
}

/// Libelles de la section dimensions (template `sections/dimensions.typ`) :
/// phrase d'intro, sous-titres et alt-text des deux graphiques, sous-titre de la
/// lecture detaillee et fragment "(mediane {median} sur 100)" inline.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadarStrings {
    pub intro: String,
    pub radar_subtitle: String,
    pub radar_alt: String,
    pub comparison_subtitle: String,
    pub comparison_alt: String,
    pub detail_subtitle: String,
    pub median_inline: String,
}

/// Libelles de la section plan d'action (template `sections/action_plan.typ`) :
/// trois sous-titres d'horizon, prefixes d'effort et d'accompagnement, encart
/// d'horizon vide.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanStrings {
    pub horizon_30: String,
    pub horizon_60: String,
    pub horizon_90: String,
    pub effort_prefix: String,
    pub support_prefix: String,
    pub empty: String,
}

/// Libelles de la section cas d'usage (template `sections/usecase.typ`) : titre
/// de section, encart d'absence et sous-titres internes.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsecaseSectionStrings {
    pub section_title: String,
    pub absent_title: String,
    pub absent_body: String,
    pub subtitle_description: String,
    pub subtitle_feasibility: String,
    pub subtitle_conditions: String,
}

/// Chaines de la section `[report]` et de ses sous-sections.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportStrings {
    pub title: String,
    pub cover_subtitle: String,
    pub section_summary: String,
    pub section_score: String,
    pub section_score_subtitle: String,
    pub section_radar: String,
    pub section_benchmark: String,
    pub section_perception: String,
    pub section_strengths: String,
    pub section_gaps: String,
    pub section_plan: String,
    pub section_cta: String,
    pub section_methodology: String,
    pub section_methodology_intro: String,
    pub section_methodology_references: String,
    pub footer_reference: String,
    pub footer_page: String,
    pub filename_prefix: String,
    pub cover: CoverStrings,
    pub partial: PartialStrings,
    pub radar: RadarStrings,
    pub plan: PlanStrings,
    pub usecase: UsecaseSectionStrings,
    pub dimensions: DimensionStrings,
    pub aicam: AicamStrings,
    pub effort: EffortStrings,
    pub perception: PerceptionStrings,
    pub dimension_paragraph: DimensionParagraphStrings,
    pub summary: SummaryStrings,
    pub use_case: UseCaseStrings,
    pub defaults: DefaultsStrings,
    pub branding: BrandingStrings,
    pub provenance: ProvenanceStrings,
}

/// Chaines de la section provenance des donnees (spec 06, voir
/// `src/report/provenance.rs` et `templates/report/sections/data_provenance.typ`).
///
/// `title`/`intro` sont rendus par le template ; les libelles de statut
/// (`status_*`), les contributions (`desc_*`) et les fragments de resume
/// (`summary_*`) sont interpoles cote Rust. Les noms propres de sources (INSEE
/// Sirene, France Travail, GitHub, BODACC) ne sont jamais traduits et restent
/// dans le code. Les placeholders entre accolades sont interpoles cote Rust :
/// `{matched}`/`{ai}`/`{data}` pour France Travail, `{repos}`/`{ai_repos}` pour
/// GitHub, `{recent}` pour BODACC, `{constats}` pour le site web, `{techs}` pour
/// la liste de technos.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProvenanceStrings {
    pub title: String,
    pub intro: String,
    pub label_website: String,
    pub status_exploited: String,
    pub status_no_result: String,
    pub status_not_queried: String,
    pub desc_insee: String,
    pub desc_france_travail: String,
    pub desc_github: String,
    pub desc_bodacc: String,
    pub desc_website: String,
    pub summary_insee: String,
    pub summary_france_travail: String,
    pub summary_github: String,
    pub summary_bodacc: String,
    pub summary_bodacc_procedure: String,
    pub summary_bodacc_capital: String,
    pub summary_website: String,
    pub website_mentions_ai: String,
    pub website_tech_blog: String,
    pub website_careers: String,
    pub website_techs: String,
}

/// Phrases du paragraphe explicatif d'une dimension (voir `data.rs`).
///
/// `low`/`medium`/`high` sont les trois bandes de score (interpolent `{label}`).
/// `median_above`/`median_below`/`median_in` sont les suffixes de positionnement
/// face a la mediane sectorielle (interpolent `{median}`), `median_none`
/// n'ajoute rien.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DimensionParagraphStrings {
    pub low: String,
    pub medium: String,
    pub high: String,
    pub median_above: String,
    pub median_below: String,
    pub median_in: String,
}

/// Phrases du resume executif (force, ecart, action) et leurs replis.
///
/// `strength`/`gap` interpolent `{label}` et `{score}`, `action` interpole
/// `{action}` ; les variantes `*_pending` sont les replis sans donnee.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummaryStrings {
    pub strength: String,
    pub strength_pending: String,
    pub gap: String,
    pub gap_pending: String,
    pub action: String,
    pub action_pending: String,
    /// Libelles d'accent des trois encarts de message (template `summary.typ`).
    pub label_strength: String,
    pub label_gap: String,
    pub label_action: String,
}

/// Libelle du bloc cas d'usage : description par defaut quand la reponse Q12 est
/// vide. Les 3 conditions generiques vivent dans [`DefaultsStrings`].
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseCaseStrings {
    pub default_description: String,
}

/// Actions par defaut : les 3 conditions generiques d'un cas d'usage livrable.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefaultsStrings {
    pub action1: String,
    pub action2: String,
    pub action3: String,
}

/// Chaines de marque non couvertes par la config : suffixe de pied de page,
/// concatene apres le nom de societe (qui reste tel quel).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrandingStrings {
    pub footer_suffix: String,
}

/// Libelles des 6 dimensions Cisco AI Readiness Index.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DimensionStrings {
    pub strategy: String,
    pub data: String,
    pub infrastructure: String,
    pub talent: String,
    pub governance: String,
    pub culture: String,
}

/// Libelles des 5 niveaux de maturite AI-CAM (Bruton et al. 2023).
///
/// `level_word` est le mot composant le libelle complet ("Niveau"/"Level"),
/// `level_0..level_4` les noms courts, `desc_0..desc_4` les descriptions de
/// phrase. Le libelle complet se compose `"{level_word} {n} - {level_name}"`.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AicamStrings {
    pub level_word: String,
    pub level_0: String,
    pub level_1: String,
    pub level_2: String,
    pub level_3: String,
    pub level_4: String,
    pub desc_0: String,
    pub desc_1: String,
    pub desc_2: String,
    pub desc_3: String,
    pub desc_4: String,
}

/// Libelles des niveaux d'effort des actions du plan.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffortStrings {
    pub low: String,
    pub medium: String,
    pub high: String,
}

/// Chaines de la section Gap de perception (libelles de zone et paragraphe
/// pedagogique). Le ton est neutre et non culpabilisant. Le seuil +/- 15 est
/// rappele dans le texte (voir `specs/00-foundations/SCORING.md`).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerceptionStrings {
    pub zone_overrating: String,
    pub zone_coherence: String,
    pub zone_underrating: String,
    pub intro: String,
    pub method: String,
    pub interpret_overrating: String,
    pub interpret_coherence: String,
    pub interpret_underrating: String,
    /// Phrase d'en-tete a cote du pill de zone. `{sign}` = "+"/"" , `{gap}` =
    /// valeur signee de l'ecart en points. Interpole cote template.
    pub gap_line: String,
    /// Sous-titre de la liste des sources academiques.
    pub sources_subtitle: String,
}

/// Chaines de l'email de fin d'audit. `subject` interpole `{reference}`,
/// `expires` interpole `{date}`.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmailStrings {
    pub subject: String,
    pub greeting: String,
    pub intro: String,
    pub cta: String,
    pub expires: String,
    pub signature: String,
}

/// Chaines de la page de resultats HTML et de son selecteur de langue.
///
/// `title` sert au `<title>` de l'onglet ; `score_heading` est le titre H1 de
/// l'en-tete. `gap_label`/`gap_suffix` encadrent la valeur signee de l'ecart de
/// perception. `dimensions_heading` et `plan_heading` sont les deux titres de
/// section. `horizon_30`/`horizon_60`/`horizon_90` sont les sous-titres du plan
/// tels qu'affiches dans la page (forme courte, distincte des sous-titres du
/// PDF). `effort_prefix` prefixe le libelle d'effort de chaque action.
/// `download_button` est le libelle du bouton de telechargement du PDF.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultsPageStrings {
    pub title: String,
    pub score_heading: String,
    pub gap_label: String,
    pub gap_suffix: String,
    pub dimensions_heading: String,
    pub plan_heading: String,
    pub horizon_30: String,
    pub horizon_60: String,
    pub horizon_90: String,
    pub effort_prefix: String,
    pub language_selector_label: String,
    pub language_option_fr: String,
    pub language_option_en: String,
    pub download_button: String,
}

/// Chaines de la section "Prochaines etapes avec Lunatech".
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CtaStrings {
    pub title: String,
    pub intro: String,
    pub modality1_label: String,
    pub modality1_desc: String,
    pub modality2_label: String,
    pub modality2_desc: String,
    pub modality3_label: String,
    pub modality3_desc: String,
    pub contact_line: String,
    pub reference_line: String,
    pub legal_note: String,
}

/// Messages d'erreur destines a l'utilisateur final.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorStrings {
    pub audit_incomplete: String,
    pub token_expired: String,
    pub token_not_found: String,
}

/// Titres et descriptions des actions du plan 30-60-90 jours.
///
/// Bibliotheque fixe a trois paliers par dimension, declenchee sur le score
/// DECLARE de la dimension (voir `src/scoring/recommendations.rs` et SCORING.md) :
/// palier faible (< 50) -> action CORRECTIVE (`<dim>_title`/`<dim>_desc`),
/// palier moyen (50..=74) -> action de CONSOLIDATION
/// (`<dim>_consolidate_title`/`<dim>_consolidate_desc`), palier fort (>= 75) ->
/// aucune action (c'est une force). S'y ajoute UNE action a 90 jours choisie
/// selon le stade d'adoption q3_stage : un POC pour un stade precoce, un passage
/// a l'echelle pour un stade avance. Les `mapping` (offres Lunatech, outils) ne
/// sont pas traduits et restent dans le code.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecommendationStrings {
    pub strategy_title: String,
    pub strategy_desc: String,
    pub strategy_consolidate_title: String,
    pub strategy_consolidate_desc: String,
    pub data_title: String,
    pub data_desc: String,
    pub data_consolidate_title: String,
    pub data_consolidate_desc: String,
    pub talent_title: String,
    pub talent_desc: String,
    pub talent_consolidate_title: String,
    pub talent_consolidate_desc: String,
    pub governance_title: String,
    pub governance_desc: String,
    pub governance_consolidate_title: String,
    pub governance_consolidate_desc: String,
    pub infrastructure_title: String,
    pub infrastructure_desc: String,
    pub infrastructure_consolidate_title: String,
    pub infrastructure_consolidate_desc: String,
    pub culture_consolidate_title: String,
    pub culture_consolidate_desc: String,
    pub poc_title: String,
    pub poc_desc: String,
    pub scale_title: String,
    pub scale_desc: String,
}

/// Catalogue bilingue charge une seule fois au demarrage.
#[derive(Debug)]
pub struct Catalog {
    fr: Strings,
    en: Strings,
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

impl Catalog {
    /// Renvoie le catalogue global, charge a la premiere invocation.
    ///
    /// Le parsing TOML se fait depuis les fichiers embarques via `include_str!`.
    /// En cas de TOML invalide, la fonction panique avec un message clair : il
    /// s'agit d'une erreur d'initialisation au demarrage, seul cas ou la panique
    /// est toleree par les conventions du projet.
    pub fn global() -> &'static Catalog {
        CATALOG.get_or_init(|| {
            let fr: Strings = toml::from_str(include_str!("../../locales/fr.toml"))
                .expect("catalogue locales/fr.toml invalide ou incomplet");
            let en: Strings = toml::from_str(include_str!("../../locales/en.toml"))
                .expect("catalogue locales/en.toml invalide ou incomplet");
            Catalog { fr, en }
        })
    }

    /// Renvoie le jeu de chaines correspondant a la locale demandee.
    pub fn get(&self, locale: Locale) -> &Strings {
        match locale {
            Locale::Fr => &self.fr,
            Locale::En => &self.en,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_loads_without_panic() {
        let catalog = Catalog::global();
        assert_eq!(catalog.get(Locale::Fr).report.filename_prefix, "rapport");
        assert_eq!(catalog.get(Locale::En).report.filename_prefix, "report");
    }

    /// Parite des cles entre FR et EN : la structure est garantie par le
    /// compilateur (memes structs), ce test verifie en plus qu'aucune valeur
    /// chaine n'est vide, ce qui attrape les traductions oubliees.
    #[test]
    fn no_empty_string_in_either_locale() {
        let catalog = Catalog::global();
        for locale in [Locale::Fr, Locale::En] {
            let value = serde_json::to_value(catalog.get(locale))
                .expect("serialisation du catalogue impossible");
            let mut empty_paths = Vec::new();
            collect_empty_strings(&value, String::new(), &mut empty_paths);
            assert!(
                empty_paths.is_empty(),
                "chaines vides en locale {locale} : {empty_paths:?}"
            );
        }
    }

    /// Parcourt recursivement la valeur JSON et collecte le chemin de toute
    /// chaine vide rencontree.
    fn collect_empty_strings(value: &serde_json::Value, path: String, out: &mut Vec<String>) {
        match value {
            serde_json::Value::String(s) => {
                if s.trim().is_empty() {
                    out.push(path);
                }
            }
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    let child_path = if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}.{key}")
                    };
                    collect_empty_strings(child, child_path, out);
                }
            }
            _ => {}
        }
    }

    /// Parite structurelle explicite : les deux locales serialisent exactement
    /// le meme ensemble de chemins de cles.
    #[test]
    fn fr_and_en_share_the_same_keys() {
        let catalog = Catalog::global();
        let fr = serde_json::to_value(catalog.get(Locale::Fr)).unwrap();
        let en = serde_json::to_value(catalog.get(Locale::En)).unwrap();

        let mut fr_keys = Vec::new();
        let mut en_keys = Vec::new();
        collect_key_paths(&fr, String::new(), &mut fr_keys);
        collect_key_paths(&en, String::new(), &mut en_keys);
        fr_keys.sort();
        en_keys.sort();

        let only_fr: Vec<_> = fr_keys.iter().filter(|k| !en_keys.contains(k)).collect();
        let only_en: Vec<_> = en_keys.iter().filter(|k| !fr_keys.contains(k)).collect();
        assert!(
            only_fr.is_empty() && only_en.is_empty(),
            "cles seulement FR : {only_fr:?} ; cles seulement EN : {only_en:?}"
        );
    }

    fn collect_key_paths(value: &serde_json::Value, path: String, out: &mut Vec<String>) {
        if let serde_json::Value::Object(map) = value {
            for (key, child) in map {
                let child_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                collect_key_paths(child, child_path.clone(), out);
                if !matches!(child, serde_json::Value::Object(_)) {
                    out.push(child_path);
                }
            }
        }
    }
}
