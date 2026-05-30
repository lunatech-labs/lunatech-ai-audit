//! Génération du rapport PDF via Typst.
//!
//! `build` sérialise un [`ReportData`] en JSON, l'injecte dans un
//! [`LunatechWorld`] (sandbox total, polices embarquées), compile le template
//! `report.typ` via `typst::compile` puis exporte le document en PDF avec
//! `typst_pdf::pdf`. Voir specs/01-pdf-report/plan.md, section "Approche
//! d'intégration Typst depuis Rust".
//!
//! Les diagnostics de compilation Typst ne sont JAMAIS exposés bruts au client :
//! ils sont concaténés en une chaine lisible cote serveur, loggés via
//! `tracing::error!`, et renvoyés enveloppés dans [`AppError::Pdf`].

use typst::diag::SourceDiagnostic;
use typst::eval::Tracer;
use typst::foundations::Smart;

use crate::error::AppError;
use crate::report::typst_env::{self, LunatechWorld, REPORT_MAIN_TYP};
use crate::report::ReportData;

/// Compile le rapport Typst et exporte le PDF.
///
/// Sérialise `data` en JSON, construit le World canonique du rapport
/// (`REPORT_MAIN_TYP` + templates + inputs), compile et exporte. L'export est
/// rendu déterministe (`ident: Smart::Auto`, `timestamp: None`) : deux appels
/// successifs sur le meme `ReportData` produisent des octets identiques.
///
/// Renvoie [`AppError::Pdf`] si la sérialisation ou la compilation échoue. Les
/// diagnostics Typst sont concaténés en une chaine lisible et loggés, jamais
/// propagés bruts au client.
pub fn build(data: &ReportData) -> Result<Vec<u8>, AppError> {
    let json = serde_json::to_string(data).map_err(|e| {
        tracing::error!(error = %e, "sérialisation JSON du ReportData échouée");
        AppError::Pdf(format!("sérialisation des données du rapport : {e}"))
    })?;

    // Construction du World ET compilation dans la meme section critique : le
    // cache memoize global de comemo (interning des FileId virtuels inclus) n'est
    // pas sur en concurrence. Voir typst_env::with_compile_lock.
    let document = typst_env::with_compile_lock(|| {
        let world = LunatechWorld::new(REPORT_MAIN_TYP.to_string())
            .with_report_templates()
            .with_inputs(json);
        let mut tracer = Tracer::new();
        typst::compile(&world, &mut tracer)
    })
    .map_err(|diagnostics| {
        let detail = format_diagnostics(&diagnostics);
        tracing::error!(diagnostics = %detail, "compilation Typst du rapport échouée");
        AppError::Pdf(format!("compilation du rapport : {detail}"))
    })?;

    // Export volontairement HORS du verrou de compilation : l'export PDF ne
    // touche pas le cache memoize des sources comemo, inutile de serialiser
    // cette part purement CPU.
    // ident: Smart::Auto et timestamp: None garantissent un export reproductible
    // (pas d'horodatage courant injecté). pdf() renvoie directement les octets.
    let bytes = typst_pdf::pdf(&document, Smart::Auto, None);
    Ok(bytes)
}

/// Concatène une liste de diagnostics Typst en une chaine lisible cote serveur.
///
/// Chaque diagnostic est rendu sous la forme `message` ou `message (span ...)`
/// quand un identifiant de fichier est disponible, séparés par ` | `. Cette
/// chaine n'est jamais exposée brute au client : elle alimente le log et le
/// message d'erreur interne.
fn format_diagnostics(diagnostics: &[SourceDiagnostic]) -> String {
    diagnostics
        .iter()
        .map(|d| match d.span.id() {
            Some(id) => format!(
                "{} ({})",
                d.message,
                id.vpath().as_rootless_path().display()
            ),
            None => d.message.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::models::{Assessment, DimensionScores, MaturityLevel, Score};
    use crate::scoring::{ActionItem, Effort, Recommendations};

    fn config_test() -> AppConfig {
        AppConfig {
            binding_address: "0.0.0.0:3000".parse().expect("adresse de test valide"),
            database_url: "sqlite::memory:".into(),
            insee_api_base: String::new(),
            insee_api_key: None,
            recherche_entreprises_base: String::new(),
            annuaire_entreprises_base: String::new(),
            france_travail_base: String::new(),
            france_travail_auth_base: String::new(),
            france_travail_client_id: None,
            france_travail_client_secret: None,
            bodacc_base: String::new(),
            github_api_base: String::new(),
            github_token: None,
            company_name: "Lunatech".into(),
            company_primary_color: "#0B5FFF".into(),
            company_secondary_color: "#FFD43B".into(),
        }
    }

    fn dims_test() -> DimensionScores {
        DimensionScores {
            strategy: 40.0,
            data: 65.0,
            infrastructure: 30.0,
            talent: 55.0,
            governance: 20.0,
            culture: 70.0,
        }
    }

    fn score_test() -> Score {
        Score {
            global: 48.0,
            level: MaturityLevel::from_score(48.0),
            by_dimension: dims_test(),
            gap_perception: 8.0,
            score_self: 50.0,
            score_external: 42.0,
            score_usecase: 62.0,
        }
    }

    fn recs_test() -> Recommendations {
        let item = |t: &str| ActionItem {
            title: t.into(),
            description: "Mettez en place les conditions de succes de cette action.".into(),
            effort: Effort::Moyen,
            mapping: "Lunatech AI Strategy Sprint".into(),
        };
        Recommendations {
            thirty_days: vec![
                item("Cadrer la strategie AI"),
                item("Cartographier les donnees"),
            ],
            sixty_days: vec![item("Lancer un pilote"), item("Former les equipes")],
            ninety_days: vec![item("Industrialiser"), item("Gouverner les modeles")],
        }
    }

    fn assessment_complet() -> Assessment {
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
        }
    }

    fn assessment_partiel() -> Assessment {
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
        }
    }

    fn report_data_complet() -> ReportData {
        ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
        )
        .expect("build ReportData complet")
    }

    // build sur un ReportData complet doit renvoyer un Vec<u8> non vide commençant
    // par les octets %PDF- (en-tete PDF valide).
    #[test]
    fn build_complet_renvoie_un_pdf_valide() {
        let pdf = build(&report_data_complet()).expect("build PDF complet");
        assert!(!pdf.is_empty(), "le PDF ne doit pas etre vide");
        assert!(
            pdf.starts_with(b"%PDF-"),
            "le PDF doit commencer par l'en-tete %PDF-"
        );
    }

    // Aperçu manuel : ecrit un PDF d'exemple a la racine du projet pour
    // inspection visuelle (Apercu, Acrobat, Chrome). Ignore par defaut, lancer
    // avec : cargo test ecrit_un_pdf_exemple -- --ignored --nocapture
    #[test]
    #[ignore]
    fn ecrit_un_pdf_exemple() {
        let pdf = build(&report_data_complet()).expect("build PDF exemple");
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/sample-report.pdf");
        std::fs::write(chemin, &pdf).expect("ecriture du PDF exemple");
        println!("PDF exemple ecrit : {chemin} ({} octets)", pdf.len());
    }

    // Idempotence : deux appels successifs de build sur le MEME ReportData
    // produisent des octets identiques. ident: Smart::Auto + timestamp: None
    // suppriment toute source d'horodatage non déterministe ; les polices sont
    // embarquées. Si cette assertion devait sauter, ce serait le signe d'une
    // source de non-déterminisme a documenter (aucune observée ici).
    #[test]
    fn build_est_idempotent() {
        let data = report_data_complet();
        let a = build(&data).expect("premier export");
        let b = build(&data).expect("second export");
        assert_eq!(
            a, b,
            "deux exports du meme ReportData doivent etre identiques au byte pres"
        );
    }

    // Cas dégradé : un ReportData partiel (partial = true, use_case None) doit
    // produire un PDF valide non vide, sans erreur.
    #[test]
    fn build_partiel_renvoie_un_pdf_valide() {
        let data = ReportData::build(
            &config_test(),
            &assessment_partiel(),
            &score_test(),
            &recs_test(),
            None,
        )
        .expect("build ReportData partiel");
        assert!(data.partial, "l'assessment vide doit etre marque partiel");
        assert!(data.use_case.is_none(), "use_case doit etre None");

        let pdf = build(&data).expect("build PDF partiel");
        assert!(!pdf.is_empty(), "le PDF partiel ne doit pas etre vide");
        assert!(
            pdf.starts_with(b"%PDF-"),
            "le PDF partiel doit commencer par l'en-tete %PDF-"
        );
    }

    // Construit un ReportData partiel reutilisable (assessment vide, use_case
    // absent), pour les tests qui ont besoin d'un cas degrade.
    fn report_data_partiel() -> ReportData {
        ReportData::build(
            &config_test(),
            &assessment_partiel(),
            &score_test(),
            &recs_test(),
            None,
        )
        .expect("build ReportData partiel")
    }

    // Compte le nombre de pages dans les octets d'un PDF typst-pdf 0.11.
    //
    // Methode retenue (sonde validee sur la sortie reelle) : typst-pdf emet une
    // sortie non compressee ou chaque page porte l'objet `/Type /Page` (avec un
    // espace avant `Page`) et le noeud racine de l'arbre des pages porte
    // `/Type /Pages` (pluriel). Le motif `/Type /Page` matche aussi le prefixe de
    // `/Type /Pages` : on retranche donc le nombre de `/Type /Pages`. Le resultat
    // egale exactement `Document.pages.len()` (croise avec la compilation directe
    // dans typst_env). On garde la mesure sur les octets ici car elle teste le
    // CONTRAT de `build` (le PDF exporte), pas l'etape intermediaire de
    // compilation deja couverte cote typst_env.
    fn pages_dans_pdf(pdf: &[u8]) -> usize {
        let occurrences = |motif: &[u8]| pdf.windows(motif.len()).filter(|w| *w == motif).count();
        let total_page = occurrences(b"/Type /Page");
        let noeuds_pages = occurrences(b"/Type /Pages");
        total_page.saturating_sub(noeuds_pages)
    }

    // VALIDITE STRUCTURELLE : un PDF complet doit porter l'en-tete %PDF- ET se
    // terminer par le marqueur de fin de fichier %%EOF. Garantit un fichier non
    // tronque (un export coupe en plein milieu n'aurait pas son trailer).
    #[test]
    fn build_complet_est_structurellement_complet() {
        let pdf = build(&report_data_complet()).expect("build PDF complet");
        assert!(
            pdf.starts_with(b"%PDF-"),
            "le PDF doit commencer par l'en-tete %PDF-"
        );
        // Le marqueur %%EOF doit etre present pres de la fin : un PDF tronque en
        // perdrait le trailer. On le cherche dans les derniers octets.
        let queue_debut = pdf.len().saturating_sub(64);
        let queue = &pdf[queue_debut..];
        assert!(
            queue.windows(5).any(|w| w == b"%%EOF"),
            "le PDF doit se terminer par le trailer %%EOF (fichier non tronque)"
        );
    }

    // NOMBRE DE PAGES (AC 2) : le PDF complet exporte doit faire 8 a 12 pages,
    // mesure directement sur les octets du PDF (le contrat de build, pas l'etape
    // de compilation). Si la valeur sort de [8, 12], c'est un vrai defaut de mise
    // en page a remonter, pas a corriger ici.
    #[test]
    fn build_complet_fait_huit_a_douze_pages() {
        let pdf = build(&report_data_complet()).expect("build PDF complet");
        let pages = pages_dans_pdf(&pdf);
        assert!(
            (8..=12).contains(&pages),
            "le PDF complet doit faire 8 a 12 pages A4 (AC 2), obtenu {pages}"
        );
    }

    // NOMBRE DE PAGES, cas degrade (AC 2 + AC 14) : meme le PDF partiel doit
    // rester dans la borne 8 a 12 pages.
    #[test]
    fn build_partiel_fait_huit_a_douze_pages() {
        let pdf = build(&report_data_partiel()).expect("build PDF partiel");
        let pages = pages_dans_pdf(&pdf);
        assert!(
            (8..=12).contains(&pages),
            "le PDF partiel doit faire 8 a 12 pages A4 (AC 2), obtenu {pages}"
        );
    }

    // TAILLE RAISONNABLE : le PDF doit peser moins de 3 Mo (cible spec, risque
    // taille fichier) et plus qu'un plancher de 2 Ko. Un PDF sous le plancher
    // trahirait un document vide ou degenere (en-tete + trailer sans contenu).
    #[test]
    fn build_complet_taille_dans_les_bornes() {
        let pdf = build(&report_data_complet()).expect("build PDF complet");
        const PLANCHER: usize = 2 * 1024;
        const PLAFOND: usize = 3 * 1024 * 1024;
        assert!(
            pdf.len() > PLANCHER,
            "le PDF doit peser plus de 2 Ko (sinon document degenere), obtenu {} octets",
            pdf.len()
        );
        assert!(
            pdf.len() < PLAFOND,
            "le PDF doit peser moins de 3 Mo (cible spec), obtenu {} octets",
            pdf.len()
        );
    }

    // DETERMINISME ETENDU : deux ReportData EGAUX mais construits independamment
    // (pas le meme objet reutilise) doivent produire des octets de PDF
    // identiques. Prouve que la serialisation JSON puis la compilation sont
    // deterministes en elles-memes, au-dela de l'idempotence sur un meme objet
    // (build_est_idempotent). Une divergence ici signalerait une source de
    // non-determinisme (ordre de map, horodatage) a documenter, pas a masquer.
    #[test]
    fn build_deterministe_sur_deux_objets_egaux_independants() {
        let a = report_data_complet();
        let b = report_data_complet();
        // Pre-condition du test : les deux objets sont bien egaux par valeur, donc
        // toute difference de PDF viendrait de la generation, pas des donnees.
        assert_eq!(
            serde_json::to_string(&a).expect("serialisation a"),
            serde_json::to_string(&b).expect("serialisation b"),
            "les deux ReportData doivent etre serialises identiquement"
        );
        let pdf_a = build(&a).expect("build PDF a");
        let pdf_b = build(&b).expect("build PDF b");
        assert_eq!(
            pdf_a, pdf_b,
            "deux ReportData egaux construits independamment doivent donner le meme PDF"
        );
    }

    // CONCURRENCE (non-regression du verrou comemo) : plusieurs build lances en
    // PARALLELE depuis des threads distincts doivent tous reussir et produire un
    // PDF valide. Sans la serialisation via with_compile_lock (construction du
    // World + compilation dans la meme section critique), le cache memoize global
    // de comemo se corromprait et certains build echoueraient en "file not found"
    // de facon non deterministe. Ce test doit passer de facon stable.
    #[test]
    fn build_concurrent_huit_threads_tous_valides() {
        use std::sync::Arc;
        use std::thread;

        // Donnees partagees en lecture seule entre les threads. On melange complet
        // et partiel pour exercer deux chemins de compilation en parallele.
        let complet = Arc::new(report_data_complet());
        let partiel = Arc::new(report_data_partiel());

        let mut handles = Vec::new();
        for i in 0..8 {
            let complet = Arc::clone(&complet);
            let partiel = Arc::clone(&partiel);
            handles.push(thread::spawn(move || {
                let data = if i % 2 == 0 { &*complet } else { &*partiel };
                let pdf = build(data)
                    .unwrap_or_else(|e| panic!("build concurrent du thread {i} a echoue : {e:?}"));
                assert!(
                    pdf.starts_with(b"%PDF-"),
                    "thread {i} : le PDF doit commencer par %PDF-"
                );
                let pages = pages_dans_pdf(&pdf);
                assert!(
                    (8..=12).contains(&pages),
                    "thread {i} : le PDF doit faire 8 a 12 pages, obtenu {pages}"
                );
            }));
        }
        for (i, h) in handles.into_iter().enumerate() {
            h.join()
                .unwrap_or_else(|_| panic!("le thread {i} a panique pendant le build concurrent"));
        }
    }
}
