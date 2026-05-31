//! Derivation de la provenance des donnees publiques restituee dans le rapport.
//!
//! Projette le blob `enrichment` de l'`Assessment` en une liste typee de sources,
//! chacune avec un etat parmi trois (contributive, sans resultat, non interrogee)
//! et, si elle a contribue, un resume factuel borne. La derivation est purement
//! restitutive, infaillible par conception (retourne toujours un `Vec`) et
//! strictement defensive : aucune cle absente ou de type inattendu ne panique
//! (graceful degradation, CLAUDE.md).

use serde::Serialize;
use serde_json::Value;

use crate::config::AppConfig;
use crate::i18n::{Catalog, Locale, ProvenanceStrings};

/// Etat de restitution d'une source publique dans le rapport.
/// Trois etats distincts exiges par la spec 06.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    /// Interrogee, signal exploitable trouve.
    Contributive,
    /// Interrogee, rien d'exploitable renvoye.
    SansResultat,
    /// Pas pu etre interrogee (non branchee, cle absente ou null).
    NonInterrogee,
}

impl SourceState {
    /// Libelle localise sobre de l'etat, porte par le texte et jamais par la
    /// seule couleur. Tire du catalogue i18n selon la locale du rapport.
    fn label(&self, s: &ProvenanceStrings) -> String {
        match self {
            SourceState::Contributive => s.status_exploited.clone(),
            SourceState::SansResultat => s.status_no_result.clone(),
            SourceState::NonInterrogee => s.status_not_queried.clone(),
        }
    }
}

/// Une source publique restituee dans la section provenance du rapport.
#[derive(Debug, Clone, Serialize)]
pub struct DataSource {
    /// Nom lisible affiche au client (ex "INSEE Sirene").
    pub label: String,
    /// Ce que la source apporte a l'audit, phrase courte FR.
    pub contribution: String,
    /// Etat parmi les trois.
    pub state: SourceState,
    /// Libelle localise de l'etat, precalcule cote Rust (jamais dans le Typst).
    pub state_label: String,
    /// Resume factuel court du signal, present seulement si Contributive.
    /// Borne : derive de champs structures, jamais du contenu brut scrape.
    pub summary: Option<String>,
}

impl DataSource {
    /// Construit une source en precalculant `state_label` localise depuis `state`.
    fn new(
        label: &str,
        contribution: &str,
        state: SourceState,
        summary: Option<String>,
        s: &ProvenanceStrings,
    ) -> Self {
        DataSource {
            label: label.to_string(),
            contribution: contribution.to_string(),
            state,
            state_label: state.label(s),
            summary,
        }
    }
}

/// Projette le blob `enrichment` en liste de sources restituees, dans l'ordre
/// canonique du plus structurel au plus exploratoire : INSEE Sirene, France
/// Travail, GitHub, BODACC, Site web. Pure et infaillible : un blob vide donne
/// cinq sources en `NonInterrogee`.
///
/// `config` n'est utilise que pour le repli de compatibilite ascendante de
/// France Travail (audits legacy persistes sans champ `outcome`). `locale`
/// selectionne les chaines du catalogue (libelles d'etat, contributions et
/// resumes) ; les noms propres de sources ne sont jamais traduits.
pub fn derive(config: &AppConfig, enrichment: &Value, locale: Locale) -> Vec<DataSource> {
    let s = &Catalog::global().get(locale).report.provenance;
    vec![
        derive_sirene(enrichment.get("sirene"), s),
        derive_france_travail(config, enrichment.get("france_travail"), s),
        derive_github(enrichment.get("github"), s),
        derive_bodacc(enrichment.get("bodacc"), s),
        derive_website(enrichment.get("website"), s),
    ]
}

/// Etat generique : cle absente ou null => NonInterrogee, objet present => true.
/// Retourne `None` quand la source n'a pas pu etre interrogee.
fn presence(value: Option<&Value>) -> Option<&Value> {
    match value {
        Some(v) if !v.is_null() => Some(v),
        _ => None,
    }
}

/// INSEE Sirene : porteur si `naf_code` ou `size_bucket` ou `created_year` present.
/// Le resume reste minimal et NE recopie ni le code NAF, ni la taille, ni l'annee
/// (non-redondance avec le bloc `company` de la spec 10).
fn derive_sirene(value: Option<&Value>, s: &ProvenanceStrings) -> DataSource {
    const LABEL: &str = "INSEE Sirene";
    let contrib = &s.desc_insee;
    let obj = match presence(value) {
        None => return DataSource::new(LABEL, contrib, SourceState::NonInterrogee, None, s),
        Some(v) => v,
    };
    let porteur = obj.get("naf_code").map(|v| !v.is_null()).unwrap_or(false)
        || obj
            .get("size_bucket")
            .map(|v| !v.is_null())
            .unwrap_or(false)
        || obj
            .get("created_year")
            .map(|v| !v.is_null())
            .unwrap_or(false);
    if porteur {
        let summary = Some(s.summary_insee.clone());
        DataSource::new(LABEL, contrib, SourceState::Contributive, summary, s)
    } else {
        DataSource::new(LABEL, contrib, SourceState::SansResultat, None, s)
    }
}

/// France Travail : etat lu directement depuis `outcome` (spec 07, serialise
/// snake_case). Repli de compatibilite ascendante pour les audits legacy sans
/// champ `outcome` : on retombe sur l'ancienne heuristique basee sur le client_id.
fn derive_france_travail(
    config: &AppConfig,
    value: Option<&Value>,
    s: &ProvenanceStrings,
) -> DataSource {
    const LABEL: &str = "France Travail";
    let contrib = &s.desc_france_travail;
    let obj = presence(value);

    // Source de verite : le champ outcome ecrit par la spec 07.
    let outcome = obj.and_then(|v| v.get("outcome")).and_then(|v| v.as_str());

    let state = match outcome {
        Some("matched") => SourceState::Contributive,
        Some("no_match") => SourceState::SansResultat,
        Some("not_queried") => SourceState::NonInterrogee,
        // Outcome absent ou non lisible (audit legacy) : repli sur l'heuristique.
        _ => {
            if config.france_travail_client_id.is_none() || obj.is_none() {
                SourceState::NonInterrogee
            } else {
                SourceState::SansResultat
            }
        }
    };

    let summary = if state == SourceState::Contributive {
        Some(france_travail_summary(obj, s))
    } else {
        None
    };

    DataSource::new(LABEL, contrib, state, summary, s)
}

/// Resume factuel France Travail citant les compteurs structures (spec 07),
/// interpole dans le gabarit localise du catalogue.
fn france_travail_summary(obj: Option<&Value>, s: &ProvenanceStrings) -> String {
    let matched = read_u64(obj, "matched_offers");
    let ai = read_u64(obj, "ai_offers_count");
    let data = read_u64(obj, "data_offers_count");
    s.summary_france_travail
        .replace("{matched}", &matched.to_string())
        .replace("{ai}", &ai.to_string())
        .replace("{data}", &data.to_string())
}

/// GitHub : porteur si `org_login` est une chaine non vide.
fn derive_github(value: Option<&Value>, s: &ProvenanceStrings) -> DataSource {
    const LABEL: &str = "GitHub";
    let contrib = &s.desc_github;
    let obj = match presence(value) {
        None => return DataSource::new(LABEL, contrib, SourceState::NonInterrogee, None, s),
        Some(v) => v,
    };
    let org_login = obj
        .get("org_login")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());
    match org_login {
        Some(_) => {
            let repos = read_u64(Some(obj), "repos_count");
            let ai_repos = read_u64(Some(obj), "ai_related_repos");
            let summary = Some(
                s.summary_github
                    .replace("{repos}", &repos.to_string())
                    .replace("{ai_repos}", &ai_repos.to_string()),
            );
            DataSource::new(LABEL, contrib, SourceState::Contributive, summary, s)
        }
        None => DataSource::new(LABEL, contrib, SourceState::SansResultat, None, s),
    }
}

/// BODACC : porteur si `recent_announcements > 0`.
fn derive_bodacc(value: Option<&Value>, s: &ProvenanceStrings) -> DataSource {
    const LABEL: &str = "BODACC";
    let contrib = &s.desc_bodacc;
    let obj = match presence(value) {
        None => return DataSource::new(LABEL, contrib, SourceState::NonInterrogee, None, s),
        Some(v) => v,
    };
    let recent = read_u64(Some(obj), "recent_announcements");
    if recent > 0 {
        let mut summary = s.summary_bodacc.replace("{recent}", &recent.to_string());
        if obj
            .get("has_procedure_collective")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            summary.push(' ');
            summary.push_str(&s.summary_bodacc_procedure);
        }
        if obj
            .get("has_capital_increase")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            summary.push(' ');
            summary.push_str(&s.summary_bodacc_capital);
        }
        DataSource::new(LABEL, contrib, SourceState::Contributive, Some(summary), s)
    } else {
        DataSource::new(LABEL, contrib, SourceState::SansResultat, None, s)
    }
}

/// Site web : porteur si `mentions_ai`, `has_tech_blog`, `has_careers_page`
/// ou `detected_tech` non vide. Le resume ne recopie aucun extrait de page :
/// il restitue des constats booleens et des technos deja normalisees.
fn derive_website(value: Option<&Value>, s: &ProvenanceStrings) -> DataSource {
    // "Site web" / "Website" : nom commun localise (les autres sources sont des
    // noms propres laisses tels quels).
    let label = s.label_website.as_str();
    let contrib = &s.desc_website;
    let obj = match presence(value) {
        None => return DataSource::new(label, contrib, SourceState::NonInterrogee, None, s),
        Some(v) => v,
    };
    let mentions_ai = obj
        .get("mentions_ai")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let has_tech_blog = obj
        .get("has_tech_blog")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let has_careers = obj
        .get("has_careers_page")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let tech: Vec<&str> = obj
        .get("detected_tech")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();

    let porteur = mentions_ai || has_tech_blog || has_careers || !tech.is_empty();
    if !porteur {
        return DataSource::new(label, contrib, SourceState::SansResultat, None, s);
    }

    let mut constats: Vec<String> = Vec::new();
    if mentions_ai {
        constats.push(s.website_mentions_ai.clone());
    }
    if has_tech_blog {
        constats.push(s.website_tech_blog.clone());
    }
    if has_careers {
        constats.push(s.website_careers.clone());
    }
    if !tech.is_empty() {
        constats.push(s.website_techs.replace("{techs}", &tech.join(", ")));
    }
    let summary = s
        .summary_website
        .replace("{constats}", &constats.join(", "));
    DataSource::new(label, contrib, SourceState::Contributive, Some(summary), s)
}

/// Lit un entier non signe defensif depuis un sous champ (0 si absent ou type inattendu).
fn read_u64(obj: Option<&Value>, key: &str) -> u64 {
    obj.and_then(|v| v.get(key))
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config_sans_ft() -> AppConfig {
        AppConfig::for_tests()
    }

    fn config_avec_ft() -> AppConfig {
        AppConfig {
            france_travail_client_id: Some("client".into()),
            ..config_sans_ft()
        }
    }

    fn find<'a>(sources: &'a [DataSource], label: &str) -> &'a DataSource {
        sources
            .iter()
            .find(|s| s.label == label)
            .expect("source attendue presente")
    }

    #[test]
    fn enrichment_riche_complet_contributif() {
        let enrichment = json!({
            "sirene": { "naf_code": "62.01Z", "size_bucket": "PME", "created_year": 2014 },
            "france_travail": { "outcome": "matched", "matched_offers": 5, "ai_offers_count": 2, "data_offers_count": 1 },
            "github": { "org_login": "lunatech", "repos_count": 40, "ai_related_repos": 6 },
            "bodacc": { "recent_announcements": 3, "has_capital_increase": true },
            "website": { "mentions_ai": true, "has_tech_blog": true, "detected_tech": ["rust", "kubernetes"] },
        });
        let sources = derive(&config_avec_ft(), &enrichment, Locale::Fr);
        assert_eq!(sources.len(), 5);
        for label in [
            "INSEE Sirene",
            "France Travail",
            "GitHub",
            "BODACC",
            "Site web",
        ] {
            let s = find(&sources, label);
            assert_eq!(
                s.state,
                SourceState::Contributive,
                "{label} doit contribuer"
            );
            assert!(
                s.summary.as_deref().map(|x| !x.is_empty()).unwrap_or(false),
                "{label} doit avoir un summary non vide"
            );
        }
    }

    #[test]
    fn ordre_canonique_et_state_label_non_vide() {
        let sources = derive(&config_sans_ft(), &json!({}), Locale::Fr);
        let labels: Vec<&str> = sources.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "INSEE Sirene",
                "France Travail",
                "GitHub",
                "BODACC",
                "Site web"
            ]
        );
        for s in &sources {
            assert!(!s.state_label.is_empty());
        }
    }

    #[test]
    fn triplet_des_trois_etats_dans_un_appel() {
        let enrichment = json!({
            "sirene": { "naf_code": "62.01Z" }, // Contributive
            "github": {},                        // SansResultat
            // france_travail, bodacc, website absents => NonInterrogee
        });
        let sources = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        assert_eq!(
            find(&sources, "INSEE Sirene").state,
            SourceState::Contributive
        );
        assert_eq!(find(&sources, "GitHub").state, SourceState::SansResultat);
        assert_eq!(find(&sources, "BODACC").state, SourceState::NonInterrogee);
        assert_eq!(find(&sources, "Site web").state, SourceState::NonInterrogee);
    }

    #[test]
    fn france_travail_outcome_not_queried_non_interrogee() {
        let enrichment = json!({ "france_travail": { "outcome": "not_queried" } });
        let s = derive(&config_avec_ft(), &enrichment, Locale::Fr);
        let ft = find(&s, "France Travail");
        assert_eq!(ft.state, SourceState::NonInterrogee);
        assert!(ft.summary.is_none());
    }

    #[test]
    fn france_travail_outcome_no_match_sans_resultat() {
        let enrichment = json!({ "france_travail": { "outcome": "no_match" } });
        let s = derive(&config_avec_ft(), &enrichment, Locale::Fr);
        let ft = find(&s, "France Travail");
        assert_eq!(ft.state, SourceState::SansResultat);
        assert!(ft.summary.is_none());
    }

    #[test]
    fn france_travail_outcome_matched_contributif_avec_compteurs() {
        let enrichment = json!({
            "france_travail": { "outcome": "matched", "matched_offers": 7, "ai_offers_count": 3, "data_offers_count": 2 }
        });
        let s = derive(&config_avec_ft(), &enrichment, Locale::Fr);
        let ft = find(&s, "France Travail");
        assert_eq!(ft.state, SourceState::Contributive);
        let summary = ft.summary.as_deref().expect("summary attendu");
        assert!(summary.contains('7'));
        assert!(summary.contains('3'));
        assert!(summary.contains('2'));
    }

    #[test]
    fn france_travail_legacy_sans_outcome_et_client_id_absent() {
        // Audit legacy : objet present sans outcome, et pas de client_id configure.
        let enrichment = json!({ "france_travail": { "matched_offers": 0 } });
        let s = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        assert_eq!(find(&s, "France Travail").state, SourceState::NonInterrogee);
    }

    #[test]
    fn france_travail_outcome_type_inattendu_sans_panic() {
        // outcome non-string : on retombe sur le repli sans paniquer.
        let enrichment = json!({ "france_travail": { "outcome": 42 } });
        let s = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        assert_eq!(find(&s, "France Travail").state, SourceState::NonInterrogee);
    }

    #[test]
    fn enrichment_vide_toutes_non_interrogees() {
        let sources = derive(&config_sans_ft(), &json!({}), Locale::Fr);
        assert_eq!(sources.len(), 5);
        for s in &sources {
            assert_eq!(s.state, SourceState::NonInterrogee);
            assert!(s.summary.is_none());
        }
    }

    #[test]
    fn enrichment_partiel_objet_vide_sans_resultat() {
        let enrichment = json!({ "github": {} });
        let s = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        let gh = find(&s, "GitHub");
        assert_eq!(gh.state, SourceState::SansResultat);
        assert!(gh.summary.is_none());
    }

    #[test]
    fn types_inattendus_sans_panic() {
        let enrichment = json!({
            "sirene": "texte",
            "github": 42,
            "france_travail": { "outcome": true },
            "bodacc": [1, 2, 3],
            "website": false,
        });
        let s = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        // Aucun panic ; les objets non lisibles degradent vers SansResultat ou NonInterrogee.
        assert_eq!(s.len(), 5);
        assert_eq!(find(&s, "INSEE Sirene").state, SourceState::SansResultat);
        assert_eq!(find(&s, "GitHub").state, SourceState::SansResultat);
        assert_eq!(find(&s, "BODACC").state, SourceState::SansResultat);
        assert_eq!(find(&s, "Site web").state, SourceState::SansResultat);
    }

    #[test]
    fn null_explicite_est_non_interrogee() {
        let enrichment = json!({ "github": null, "bodacc": null });
        let s = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        assert_eq!(find(&s, "GitHub").state, SourceState::NonInterrogee);
        assert_eq!(find(&s, "BODACC").state, SourceState::NonInterrogee);
    }

    #[test]
    fn resume_insee_ne_recopie_ni_naf_ni_annee() {
        let enrichment = json!({
            "sirene": { "naf_code": "62.01Z", "size_bucket": "PME", "created_year": 2014 }
        });
        let s = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        let insee = find(&s, "INSEE Sirene");
        assert_eq!(insee.state, SourceState::Contributive);
        let summary = insee.summary.as_deref().expect("summary attendu");
        assert!(
            !summary.contains("62.01Z"),
            "le code NAF ne doit pas etre recopie"
        );
        assert!(
            !summary.contains("2014"),
            "l'annee ne doit pas etre recopiee"
        );
        assert!(
            !summary.contains("PME"),
            "la taille ne doit pas etre recopiee"
        );
    }

    #[test]
    fn website_summary_sans_extrait_brut() {
        let enrichment = json!({
            "website": { "detected_tech": ["rust"], "has_careers_page": true }
        });
        let s = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        let web = find(&s, "Site web");
        assert_eq!(web.state, SourceState::Contributive);
        let summary = web.summary.as_deref().expect("summary attendu");
        assert!(summary.contains("rust"));
        assert!(summary.contains("recrutement"));
    }

    #[test]
    fn aucun_texte_avec_em_dash_ni_emoji() {
        let enrichment = json!({
            "sirene": { "naf_code": "62.01Z" },
            "france_travail": { "outcome": "matched", "matched_offers": 5, "ai_offers_count": 2, "data_offers_count": 1 },
            "github": { "org_login": "lunatech", "repos_count": 40, "ai_related_repos": 6 },
            "bodacc": { "recent_announcements": 3, "has_procedure_collective": true, "has_capital_increase": true },
            "website": { "mentions_ai": true, "has_tech_blog": true, "has_careers_page": true, "detected_tech": ["rust", "kubernetes"] },
        });
        let sources = derive(&config_avec_ft(), &enrichment, Locale::Fr);
        let json = serde_json::to_string(&sources).expect("serialisation valide");
        assert!(
            !json.contains('\u{2014}'),
            "pas d'em dash dans les textes generes"
        );
        // Plage emoji courante (emoticons, symboles, pictogrammes).
        for ch in json.chars() {
            let c = ch as u32;
            assert!(
                !(0x1F300..=0x1FAFF).contains(&c) && !(0x2600..=0x27BF).contains(&c),
                "pas d'emoji dans les textes generes"
            );
        }
    }

    #[test]
    fn locale_en_localise_etats_et_resumes_sans_traduire_les_noms() {
        let enrichment = json!({
            "sirene": { "naf_code": "62.01Z" },
            "github": {},
            // france_travail, bodacc, website absents => NonInterrogee
        });
        let fr = derive(&config_sans_ft(), &enrichment, Locale::Fr);
        let en = derive(&config_sans_ft(), &enrichment, Locale::En);

        // Les noms propres de sources restent identiques (INSEE Sirene, France
        // Travail, GitHub, BODACC) ; seul "Site web" (nom commun) est localise.
        let fr_labels: Vec<&str> = fr.iter().map(|s| s.label.as_str()).collect();
        let en_labels: Vec<&str> = en.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(&fr_labels[..4], &en_labels[..4]);
        assert_eq!(fr_labels[4], "Site web");
        assert_eq!(en_labels[4], "Website");

        // Les libelles d'etat sont traduits : EN distinct du FR sur chaque etat.
        let fr_insee = find(&fr, "INSEE Sirene");
        let en_insee = find(&en, "INSEE Sirene");
        assert_eq!(fr_insee.state, en_insee.state);
        assert_eq!(fr_insee.state_label, "Donnees exploitees");
        assert_eq!(en_insee.state_label, "Data used");
        assert_eq!(
            en_insee.contribution,
            "Official structural data about the company."
        );
        assert_eq!(
            en_insee.summary.as_deref(),
            Some("Structural INSEE data retrieved.")
        );

        let en_github = find(&en, "GitHub");
        assert_eq!(en_github.state, SourceState::SansResultat);
        assert_eq!(en_github.state_label, "Queried, no result");

        let en_bodacc = find(&en, "BODACC");
        assert_eq!(en_bodacc.state_label, "Not queried");
    }

    #[test]
    fn locale_en_interpole_les_placeholders() {
        let enrichment = json!({
            "france_travail": { "outcome": "matched", "matched_offers": 7, "ai_offers_count": 3, "data_offers_count": 2 },
            "github": { "org_login": "lunatech", "repos_count": 40, "ai_related_repos": 6 },
            "bodacc": { "recent_announcements": 3, "has_capital_increase": true },
            "website": { "detected_tech": ["rust"], "has_careers_page": true },
        });
        let en = derive(&config_avec_ft(), &enrichment, Locale::En);

        let ft = find(&en, "France Travail")
            .summary
            .clone()
            .expect("summary");
        assert!(ft.contains('7') && ft.contains('3') && ft.contains('2'));

        let gh = find(&en, "GitHub").summary.clone().expect("summary");
        assert!(gh.contains("40") && gh.contains('6'));

        let bodacc = find(&en, "BODACC").summary.clone().expect("summary");
        assert!(bodacc.contains('3') && bodacc.contains("Capital increase detected."));

        let web = find(&en, "Website").summary.clone().expect("summary");
        assert!(web.contains("rust") && web.contains("careers page"));
    }
}
