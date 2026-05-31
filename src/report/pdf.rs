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

use std::time::Duration;

use typst::diag::SourceDiagnostic;
use typst::eval::Tracer;
use typst::foundations::Smart;

use crate::error::AppError;
use crate::report::typst_env::{self, LunatechWorld, EXTENDED_REPORT_MAIN_TYP, REPORT_MAIN_TYP};
use crate::report::{ExtendedReportData, ReportData};

/// Delai maximal accorde au rendu d'un PDF (compilation Typst + export).
///
/// Au-dela, [`render_pdf`] renvoie [`AppError::PdfTimeout`] (AC #16). L'enveloppe
/// 5 s est plus stricte que le SLA spec : le compilateur Typst tourne en local,
/// le timeout 3 s des appels externes ne s'applique pas ici. Voir
/// specs/03-rapport-pdf-client/plan.md, section "Flux principal".
const PDF_RENDER_TIMEOUT: Duration = Duration::from_secs(5);

/// Age maximal conserve dans le cache memoize global de comemo apres un rendu.
///
/// `typst::compile` alimente un cache memoize GLOBAL (partage entre tous les
/// rendus). Sans purge, ce cache croit indefiniment en service long et fuit la
/// memoire. On appelle `comemo::evict(PDF_CACHE_MAX_AGE)` apres CHAQUE rendu
/// (succes ou echec) : tout resultat dont l'age depasse ce seuil est evince, ce
/// qui borne l'empreinte memoire tout en gardant un cache utile pour les rendus
/// rapproches. La valeur 10 est un compromis empirique recommande par Typst.
/// Voir specs/03-rapport-pdf-client/plan.md, decision 9 (crate `comemo`).
const PDF_CACHE_MAX_AGE: usize = 10;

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
    let json = report_payload_json(data)?;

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

/// Rend le PDF du rapport de facon asynchrone, avec timeout et purge du cache.
///
/// Le rendu ([`build`]) est CPU-bound (compilation Typst), il est donc execute
/// dans `tokio::task::spawn_blocking` pour ne pas affamer le runtime async. Le
/// resultat est enveloppe dans un timeout de [`PDF_RENDER_TIMEOUT`] : un
/// depassement renvoie [`AppError::PdfTimeout`] (AC #16). `data` est pris par
/// valeur car la closure `spawn_blocking` exige un futur `'static` + `Send`
/// (`ReportData` possede toutes ses donnees, il l'est).
///
/// Apres CHAQUE rendu, succes comme echec, `comemo::evict` purge le cache
/// memoize global de Typst pour borner l'empreinte memoire en service long
/// (voir [`PDF_CACHE_MAX_AGE`]). L'eviction tourne SOUS le meme verrou que la
/// compilation (`typst_env::with_compile_lock`) : `comemo::evict` mute le cache
/// memoize GLOBAL, donc l'executer pendant qu'un autre rendu compile corromprait
/// ce cache (echecs "file not found" intermittents en charge concurrente, et en
/// prod sur deux requetes simultanees). Le verrou serialise donc compile ET
/// evict, sans jamais les laisser se chevaucher.
///
/// Ce pipeline est le point d'entree unique du rendu, reutilisable tel quel par
/// la route de telechargement et par la route publique tokenisee.
pub async fn render_pdf(data: ReportData) -> Result<Vec<u8>, AppError> {
    let rendu = tokio::task::spawn_blocking(move || build(&data));

    let resultat = match tokio::time::timeout(PDF_RENDER_TIMEOUT, rendu).await {
        Ok(join_result) => join_result.map_err(|e| {
            // Erreur de join (tache annulee ou paniquee) : on la trace et on la
            // mappe proprement, jamais d'unwrap sur le JoinHandle.
            tracing::error!(error = %e, "join de la tache de rendu PDF échoué");
            AppError::PdfRender(format!("échec de la tâche de rendu : {e}"))
        }),
        Err(_) => {
            tracing::error!(timeout_s = PDF_RENDER_TIMEOUT.as_secs(), "rendu PDF expiré");
            Err(AppError::PdfTimeout)
        }
    };

    // Purge du cache memoize global apres chaque tentative de rendu (y compris
    // timeout et erreur de compilation), SOUS le verrou de compilation pour ne
    // jamais evincer pendant qu'un autre rendu compile (course = corruption du
    // cache comemo global).
    typst_env::with_compile_lock(|| comemo::evict(PDF_CACHE_MAX_AGE));

    // En cas de timeout, la tache spawn_blocking peut survivre en arriere-plan :
    // l'evict ci-dessus, repris au prochain rendu, finira par evincer son cache.
    resultat?
}

/// Compile le rapport ETENDU Typst (spec 02) et exporte le PDF.
///
/// Memes invariants que [`build`] (verrou de compilation, export deterministe,
/// diagnostics jamais exposes bruts). Reutilise le World canonique du rapport via
/// `with_extended_report_templates` (toutes les sections solo plus les sections
/// etendues) et la source principale `EXTENDED_REPORT_MAIN_TYP`. Le payload aplatit
/// le `ReportData` solo a la racine et greffe `data.extended` et `data.strings`.
pub fn build_extended(data: &ExtendedReportData) -> Result<Vec<u8>, AppError> {
    let json = extended_report_payload_json(data)?;

    let document = typst_env::with_compile_lock(|| {
        let world = LunatechWorld::new(EXTENDED_REPORT_MAIN_TYP.to_string())
            .with_extended_report_templates()
            .with_inputs(json);
        let mut tracer = Tracer::new();
        typst::compile(&world, &mut tracer)
    })
    .map_err(|diagnostics| {
        let detail = format_diagnostics(&diagnostics);
        tracing::error!(diagnostics = %detail, "compilation Typst du rapport etendu échouée");
        AppError::Pdf(format!("compilation du rapport etendu : {detail}"))
    })?;

    let bytes = typst_pdf::pdf(&document, Smart::Auto, None);
    Ok(bytes)
}

/// Rend le PDF du rapport ETENDU de facon asynchrone, avec timeout et purge cache.
///
/// Strictement analogue a [`render_pdf`] : compilation CPU-bound sous
/// `spawn_blocking`, enveloppe de timeout [`PDF_RENDER_TIMEOUT`], puis
/// `comemo::evict` sous le verrou de compilation. Le rendu reste epingle FR au
/// site d'appel (le `base.locale` est porte par `data`). Appele par le scheduler,
/// pas par un handler interactif.
pub async fn render_extended_pdf(data: ExtendedReportData) -> Result<Vec<u8>, AppError> {
    let rendu = tokio::task::spawn_blocking(move || build_extended(&data));

    let resultat = match tokio::time::timeout(PDF_RENDER_TIMEOUT, rendu).await {
        Ok(join_result) => join_result.map_err(|e| {
            tracing::error!(error = %e, "join de la tache de rendu PDF etendu échoué");
            AppError::PdfRender(format!("échec de la tâche de rendu etendu : {e}"))
        }),
        Err(_) => {
            tracing::error!(
                timeout_s = PDF_RENDER_TIMEOUT.as_secs(),
                "rendu PDF etendu expiré"
            );
            Err(AppError::PdfTimeout)
        }
    };

    typst_env::with_compile_lock(|| comemo::evict(PDF_CACHE_MAX_AGE));

    resultat?
}

/// Construit la chaine JSON injectee dans le World Typst (`sys.inputs.at("data")`).
///
/// Sérialise le [`ReportData`] en `Value` puis greffe le nœud `strings` (le
/// catalogue de la locale du rendu, `data.locale`). Le template lit ainsi
/// `data.company`, `data.score` comme avant, plus `data.strings.report.*` pour le
/// chrome localisable et `data.locale` (deja un champ du `ReportData`). Le bloc
/// `strings` ne porte que des libellés de chrome, jamais d'email ni de donnee
/// client : l'invariant AC 27 (aucune fuite d'email dans le payload) est preserve.
pub(crate) fn report_payload_json(data: &ReportData) -> Result<String, AppError> {
    let mut payload = serde_json::to_value(data).map_err(|e| {
        tracing::error!(error = %e, "sérialisation JSON du ReportData échouée");
        AppError::Pdf(format!("sérialisation des données du rapport : {e}"))
    })?;
    if let Some(obj) = payload.as_object_mut() {
        let strings = crate::i18n::Catalog::global().get(data.locale);
        let strings_value = serde_json::to_value(strings).map_err(|e| {
            tracing::error!(error = %e, "sérialisation JSON du catalogue échouée");
            AppError::Pdf(format!("sérialisation du catalogue : {e}"))
        })?;
        obj.insert("strings".to_string(), strings_value);
    }
    serde_json::to_string(&payload).map_err(|e| {
        tracing::error!(error = %e, "sérialisation JSON du payload échouée");
        AppError::Pdf(format!("sérialisation du payload du rapport : {e}"))
    })
}

/// Construit la chaine JSON du rapport ETENDU injectee dans le World Typst.
///
/// Le `ReportData` solo est aplati a la racine (`#[serde(flatten)]`), donc le
/// template lit `data.company`, `data.score`, etc. comme le solo, plus
/// `data.extended.*`. On greffe le noeud `strings` (catalogue de `base.locale`)
/// exactement comme le solo. Comme `base` est aplati, l'invariant de non-fuite de
/// l'email (le `ReportData` n'embarque jamais l'email client) tient ici aussi.
pub(crate) fn extended_report_payload_json(data: &ExtendedReportData) -> Result<String, AppError> {
    let mut payload = serde_json::to_value(data).map_err(|e| {
        tracing::error!(error = %e, "sérialisation JSON de l'ExtendedReportData échouée");
        AppError::Pdf(format!("sérialisation des données du rapport etendu : {e}"))
    })?;
    if let Some(obj) = payload.as_object_mut() {
        let strings = crate::i18n::Catalog::global().get(data.base.locale);
        let strings_value = serde_json::to_value(strings).map_err(|e| {
            tracing::error!(error = %e, "sérialisation JSON du catalogue échouée");
            AppError::Pdf(format!("sérialisation du catalogue : {e}"))
        })?;
        obj.insert("strings".to_string(), strings_value);
    }
    serde_json::to_string(&payload).map_err(|e| {
        tracing::error!(error = %e, "sérialisation JSON du payload etendu échouée");
        AppError::Pdf(format!("sérialisation du payload du rapport etendu : {e}"))
    })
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

/// Outils d'extraction de texte d'un PDF typst-pdf, partages par les tests de ce
/// module et par le canary de parite FR/EN ([`crate::report::canary`]).
///
/// `lopdf::extract_text` echoue sur la sortie de typst-pdf
/// (`ToUnicodeCMap(Parse(Error))`) car il ne sait pas parser les CMaps Identity-H
/// emises par Typst. On contourne en lisant nous memes la table `/ToUnicode` (que
/// lopdf expose comme flux brut) et en decodant les codes glyphe 2 octets. Le
/// decodage couvre le BMP UTF-16BE (suffisant pour l'ASCII et les accents FR).
#[cfg(test)]
pub(crate) mod pdf_text {
    use lopdf::content::Content;
    use lopdf::Object;

    /// Extrait tout le texte rendu d'un PDF (toutes pages).
    pub(crate) fn texte_pdf(pdf: &[u8]) -> String {
        let doc = lopdf::Document::load_mem(pdf).expect("PDF lisible par lopdf");
        let pages = doc.get_pages();
        assert!(!pages.is_empty(), "le PDF doit avoir au moins une page");

        let mut texte = String::new();
        for (_num, page_id) in pages {
            // Table de decodage par nom de police de la page : code glyphe (u16)
            // vers chaine Unicode, derivee du /ToUnicode de chaque police.
            let fonts = doc
                .get_page_fonts(page_id)
                .expect("polices de la page lisibles");
            let mut cmaps: std::collections::HashMap<
                Vec<u8>,
                std::collections::HashMap<u16, String>,
            > = std::collections::HashMap::new();
            for (nom, font) in fonts {
                if let Some(map) = to_unicode_cmap(&doc, font) {
                    cmaps.insert(nom, map);
                }
            }

            let content_data = doc
                .get_page_content(page_id)
                .expect("contenu de la page lisible");
            let content = Content::decode(&content_data).expect("contenu decodable");

            let mut courante: Option<&std::collections::HashMap<u16, String>> = None;
            for op in &content.operations {
                match op.operator.as_str() {
                    "Tf" => {
                        // Premier operande : nom de la police selectionnee.
                        courante = op
                            .operands
                            .first()
                            .and_then(|o| o.as_name().ok())
                            .and_then(|nom| cmaps.get(nom));
                    }
                    "Tj" | "TJ" => {
                        if let Some(map) = courante {
                            decode_operands(&mut texte, map, &op.operands);
                        }
                    }
                    "ET" => {
                        if !texte.ends_with('\n') {
                            texte.push('\n');
                        }
                    }
                    _ => {}
                }
            }
        }
        texte
    }

    // Decode les operandes d'un operateur Tj/TJ (chaines et tableaux) en codes
    // glyphe 2 octets (Identity-H), traduits via la CMap fournie.
    fn decode_operands(
        out: &mut String,
        map: &std::collections::HashMap<u16, String>,
        operands: &[Object],
    ) {
        for operand in operands {
            match operand {
                Object::String(bytes, _) => {
                    for paire in bytes.chunks_exact(2) {
                        let code = u16::from_be_bytes([paire[0], paire[1]]);
                        if let Some(s) = map.get(&code) {
                            out.push_str(s);
                        }
                    }
                }
                Object::Array(arr) => decode_operands(out, map, arr),
                _ => {}
            }
        }
    }

    // Suit le /ToUnicode d'un dictionnaire de police et renvoie la table code
    // glyphe (u16) vers chaine Unicode. `None` si la police n'a pas de /ToUnicode
    // lisible.
    fn to_unicode_cmap(
        doc: &lopdf::Document,
        font: &lopdf::Dictionary,
    ) -> Option<std::collections::HashMap<u16, String>> {
        let to_unicode = font.get(b"ToUnicode").ok()?;
        let id = to_unicode.as_reference().ok()?;
        let stream = doc.get_object(id).ok()?.as_stream().ok()?;
        let bytes = stream.get_plain_content().ok()?;
        Some(parse_bfchar(&bytes))
    }

    // Parse les blocs beginbfchar/endbfchar et beginbfrange/endbfrange d'un flux
    // CMap /ToUnicode (texte ASCII), en une table code -> chaine Unicode.
    fn parse_bfchar(bytes: &[u8]) -> std::collections::HashMap<u16, String> {
        let texte = String::from_utf8_lossy(bytes);
        let mut map = std::collections::HashMap::new();

        let mut reste = texte.as_ref();
        while let Some(pos) = reste.find("beginbf") {
            let apres = &reste[pos..];
            let est_range = apres.starts_with("beginbfrange");
            let fin_token = if est_range { "endbfrange" } else { "endbfchar" };
            let Some(fin) = apres.find(fin_token) else {
                break;
            };
            let corps = &apres[..fin];
            let hexs: Vec<u16> = hex_tokens(corps);

            if est_range {
                for triplet in hexs.chunks_exact(3) {
                    let (lo, hi, dst) = (triplet[0], triplet[1], triplet[2]);
                    if hi >= lo {
                        for (i, code) in (lo..=hi).enumerate() {
                            if let Some(c) = char::from_u32(dst as u32 + i as u32) {
                                map.insert(code, c.to_string());
                            }
                        }
                    }
                }
            } else {
                for paire in hexs.chunks_exact(2) {
                    if let Some(c) = char::from_u32(paire[1] as u32) {
                        map.insert(paire[0], c.to_string());
                    }
                }
            }

            reste = &apres[fin + fin_token.len()..];
        }
        map
    }

    // Extrait les tokens hexadecimaux <....> d'un fragment CMap, tronques aux 16
    // bits de poids fort.
    fn hex_tokens(fragment: &str) -> Vec<u16> {
        let mut out = Vec::new();
        let mut reste = fragment;
        while let Some(debut) = reste.find('<') {
            let apres = &reste[debut + 1..];
            let Some(fin) = apres.find('>') else { break };
            let hex = &apres[..fin];
            let tronque: String = hex
                .chars()
                .filter(|c| c.is_ascii_hexdigit())
                .take(4)
                .collect();
            if !tronque.is_empty() {
                if let Ok(v) = u16::from_str_radix(&tronque, 16) {
                    out.push(v);
                }
            }
            reste = &apres[fin + 1..];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::pdf_text::texte_pdf;
    use super::*;
    use crate::config::AppConfig;
    use crate::models::{Assessment, DimensionScores, MaturityLevel, Score};
    use crate::scoring::{ActionItem, Effort, Recommendations};

    fn config_test() -> AppConfig {
        AppConfig::for_tests()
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
            effort_label: "moyen".into(),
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
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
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
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    fn report_data_complet() -> ReportData {
        ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData complet")
    }

    // build sur un ReportData complet doit renvoyer un Vec<u8> non vide commençant
    // par les octets %PDF- (en-tete PDF valide).
    #[test]
    #[serial_test::serial(typst)]
    fn build_complet_renvoie_un_pdf_valide() {
        let pdf = build(&report_data_complet()).expect("build PDF complet");
        assert!(!pdf.is_empty(), "le PDF ne doit pas etre vide");
        assert!(
            pdf.starts_with(b"%PDF-"),
            "le PDF doit commencer par l'en-tete %PDF-"
        );
    }

    // render_pdf (chemin nominal) : le pipeline async doit renvoyer des octets
    // commençant par l'en-tete %PDF-, prouvant que spawn_blocking + timeout +
    // evict du cache comemo n'altere pas la sortie de build. data est pris par
    // valeur (move dans la closure spawn_blocking).
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn render_pdf_renvoie_un_pdf_valide() {
        let pdf = render_pdf(report_data_complet())
            .await
            .expect("render_pdf doit reussir sur un ReportData complet");
        assert!(!pdf.is_empty(), "le PDF ne doit pas etre vide");
        assert!(
            pdf.starts_with(b"%PDF-"),
            "render_pdf doit produire un PDF commençant par %PDF-"
        );
    }

    // Aperçu manuel : ecrit un PDF d'exemple a la racine du projet pour
    // inspection visuelle (Apercu, Acrobat, Chrome). Ignore par defaut, lancer
    // avec : cargo test ecrit_un_pdf_exemple -- --ignored --nocapture
    #[test]
    #[ignore]
    #[serial_test::serial(typst)]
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
    #[serial_test::serial(typst)]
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
    #[serial_test::serial(typst)]
    fn build_partiel_renvoie_un_pdf_valide() {
        let data = ReportData::build(
            &config_test(),
            &assessment_partiel(),
            &score_test(),
            &recs_test(),
            None,
            crate::i18n::Locale::Fr,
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
            crate::i18n::Locale::Fr,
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
    #[serial_test::serial(typst)]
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
    #[serial_test::serial(typst)]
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
    #[serial_test::serial(typst)]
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
    #[serial_test::serial(typst)]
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
    #[serial_test::serial(typst)]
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
    #[serial_test::serial(typst)]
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

    // --- Numero de reference LUNA et confidentialite de l'email (spec 03) -----

    // Concatene toutes les chaines (string objects) du dictionnaire /Info du
    // PDF (Title, Author, Subject, Keywords, Creator, Producer, ...). Renvoie une
    // chaine vide si le document n'expose pas de bloc /Info. Sert au test de
    // non-fuite de l'email dans les metadonnees (AC 27).
    fn metadonnees_pdf(pdf: &[u8]) -> String {
        let doc = lopdf::Document::load_mem(pdf).expect("PDF lisible par lopdf");
        // Le bloc /Info est reference depuis le trailer. Absent -> pas de
        // metadonnees a inspecter, on renvoie une chaine vide (l'assertion
        // d'absence reste vraie trivialement).
        let info_ref = match doc.trailer.get(b"Info") {
            Ok(obj) => obj,
            Err(_) => return String::new(),
        };
        let info_id = info_ref
            .as_reference()
            .expect("/Info doit etre une reference d'objet");
        let info = doc
            .get_object(info_id)
            .and_then(|o| o.as_dict())
            .expect("/Info doit pointer vers un dictionnaire");

        // On agrege la valeur de chaque entree string du dictionnaire. Les
        // valeurs PDF sont des octets : on les decode en lossy pour la recherche
        // de sous-chaine (l'email canary est de l'ASCII pur, insensible au
        // decodage).
        let mut buffer = String::new();
        for (_clef, valeur) in info.iter() {
            if let Ok(bytes) = valeur.as_str() {
                buffer.push_str(&String::from_utf8_lossy(bytes));
                buffer.push('\n');
            }
        }
        buffer
    }

    // Valide manuellement le format `^LUNA-\d{8}-[A-Z0-9]{6}$` (pas de crate
    // regex dans le projet). Copie deliberee du helper de reference.rs : on teste
    // ici le motif tel qu'il ressort du PDF rendu, sans coupler les deux modules.
    fn respecte_le_format_luna(reference: &str) -> bool {
        let mut parts = reference.split('-');
        let prefixe = parts.next();
        let date = parts.next();
        let suffixe = parts.next();
        if prefixe != Some("LUNA") || parts.next().is_some() {
            return false;
        }
        let date_ok = date.is_some_and(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()));
        let suffixe_ok = suffixe.is_some_and(|s| {
            s.len() == 6
                && s.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        });
        date_ok && suffixe_ok
    }

    // AC 25 : le numero de reference LUNA doit apparaitre dans le PDF rendu au
    // moins DEUX fois (couverture + pied de page). On verifie en plus que la
    // valeur extraite respecte le format `LUNA-\d{8}-[A-Z0-9]{6}` ET que sa
    // portion deterministe XXXXXX correspond bien a celle calculee par
    // audit_reference pour le meme assessment.id. La portion date depend de
    // Utc::now() cote build : on ne la fige donc PAS dans le test, on n'asserte
    // que sa forme.
    #[test]
    #[serial_test::serial(typst)]
    fn ac25_reference_luna_presente_au_moins_deux_fois_dans_le_pdf() {
        use crate::report::reference::audit_reference;

        let assessment = assessment_complet();
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData complet");

        // La reference portee par ReportData est la source de verite injectee
        // dans le template. On la relit pour cibler la recherche dans le texte.
        let reference = data.reference.clone();
        assert!(
            respecte_le_format_luna(&reference),
            "la reference du ReportData doit respecter le format LUNA, obtenu : {reference}"
        );

        // La portion deterministe XXXXXX (apres le second tiret) doit coincider
        // avec ce que audit_reference derive de assessment.id, independamment de
        // la date. On compare donc les suffixes, pas la reference complete (la
        // date vient de Utc::now() dans build).
        let suffixe_attendu = {
            let r = audit_reference(&assessment.id, chrono::Utc::now());
            r.as_str()
                .rsplit('-')
                .next()
                .expect("suffixe present")
                .to_string()
        };
        let suffixe_obtenu = reference
            .rsplit('-')
            .next()
            .expect("suffixe present dans la reference du ReportData")
            .to_string();
        assert_eq!(
            suffixe_obtenu, suffixe_attendu,
            "la portion deterministe de la reference doit deriver de assessment.id"
        );

        let pdf = build(&data).expect("build PDF complet");
        let texte = texte_pdf(&pdf);

        // Comptage des occurrences de la reference complete dans le texte rendu.
        let occurrences = texte.matches(reference.as_str()).count();
        assert!(
            occurrences >= 2,
            "la reference {reference} doit apparaitre au moins 2 fois (couverture + \
             pied de page), trouvee {occurrences} fois. Texte extrait : {texte}"
        );

        // Garde-fou complementaire : le motif litteral LUNA- doit lui aussi
        // apparaitre au moins deux fois (detecte une eventuelle troncature du
        // prefixe sans la valeur complete).
        assert!(
            texte.matches("LUNA-").count() >= 2,
            "le prefixe LUNA- doit apparaitre au moins 2 fois dans le PDF"
        );
    }

    // --- Section "Gap de perception" rendue dans le PDF (spec 03, T-03-10) ------

    // Construit un score de fixture en ne faisant varier QUE le gap de perception.
    // Le reste (global, dimensions, sous-scores) reste celui de score_test() :
    // seul gap_perception pilote la zone et la valeur affichee dans la section.
    fn score_with_gap(gap: f32) -> Score {
        Score {
            gap_perception: gap,
            ..score_test()
        }
    }

    // Construit le ReportData complet pour un gap donne (assessment + recos +
    // medianes de fixture), tel qu'il sera serialise puis compile en PDF.
    fn report_data_avec_gap(gap: f32) -> ReportData {
        ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_with_gap(gap),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData avec gap")
    }

    // AC 22 + AC 23 : pour chacune des trois zones (surevaluation +25, coherence 0,
    // sous-evaluation -25), le PDF rendu doit porter, dans son TEXTE extrait :
    //   - la valeur du gap avec son signe tel que Typst le typographie (le moins
    //     d'un nombre negatif est le signe mathematique U+2212, pas le tiret ASCII ;
    //     le plus est l'ASCII U+002B ; zero n'a pas de signe) ;
    //   - le libelle exact de la zone effective (zone_overrating / coherence /
    //     underrating du catalogue FR, cf. locales/fr.toml) ;
    //   - le paragraphe pedagogique : presence du mot "calcul" et des bornes "+15"
    //     et "-15" (texte litteral de la methode, donc tirets ASCII).
    // On prouve ainsi que le bloc atteint reellement le PDF compile, pas seulement
    // la struct serialisee.
    #[test]
    #[serial_test::serial(typst)]
    fn perception_les_trois_zones_atteignent_le_pdf() {
        // (gap, valeur signee attendue dans le texte, libelle de zone attendu).
        // Le moins de -25 est U+2212 (minus sign typographique de Typst).
        let cas: &[(f32, &str, &str)] = &[
            (25.0, "+25 points", "surevaluation"),
            (0.0, "0 points", "coherence"),
            (-25.0, "\u{2212}25 points", "sous-evaluation"),
        ];

        for &(gap, valeur_attendue, zone_attendue) in cas {
            let pdf = build(&report_data_avec_gap(gap)).expect("build PDF");
            let texte = texte_pdf(&pdf);

            // Le titre de la section est present (la section est bien rendue).
            assert!(
                texte.contains("Gap de perception"),
                "gap {gap} : titre de section absent du PDF"
            );

            // AC 22 : la valeur signee du gap apparait telle que rendue par Typst.
            assert!(
                texte.contains(valeur_attendue),
                "gap {gap} : valeur signee {valeur_attendue:?} absente du PDF rendu.\n\
                 Texte extrait : {texte}"
            );

            // AC 22 : le libelle de la zone effective apparait.
            assert!(
                texte.contains(zone_attendue),
                "gap {gap} : libelle de zone {zone_attendue:?} absent du PDF rendu.\n\
                 Texte extrait : {texte}"
            );

            // AC 23 : paragraphe pedagogique present (mot calcul + bornes +/- 15).
            // Les bornes sont du texte litteral i18n, donc en tirets ASCII.
            assert!(
                texte.contains("calcul"),
                "gap {gap} : le paragraphe pedagogique (mot 'calcul') est absent du PDF"
            );
            assert!(
                texte.contains("+15"),
                "gap {gap} : la borne +15 du paragraphe pedagogique est absente du PDF"
            );
            assert!(
                texte.contains("-15"),
                "gap {gap} : la borne -15 du paragraphe pedagogique est absente du PDF"
            );
        }
    }

    // AC 23, garde-fou anti-confusion de zone : le PDF d'un gap donne ne doit PAS
    // afficher le libelle d'une AUTRE zone. Sans ce controle negatif, un template
    // qui afficherait les trois libelles passerait le test de presence ci-dessus.
    // Note : "surevaluation" est sous-chaine d'aucune autre, "sous-evaluation"
    // contient "evaluation" mais pas "surevaluation" ; on compare donc les trois
    // libelles entiers.
    #[test]
    #[serial_test::serial(typst)]
    fn perception_zone_effective_exclut_les_autres_libelles() {
        let pdf = build(&report_data_avec_gap(25.0)).expect("build PDF surevaluation");
        let texte = texte_pdf(&pdf);
        assert!(
            texte.contains("surevaluation"),
            "zone surevaluation attendue"
        );
        assert!(
            !texte.contains("sous-evaluation"),
            "le PDF d'une surevaluation ne doit pas afficher 'sous-evaluation'"
        );

        let pdf = build(&report_data_avec_gap(-25.0)).expect("build PDF sous-evaluation");
        let texte = texte_pdf(&pdf);
        assert!(
            texte.contains("sous-evaluation"),
            "zone sous-evaluation attendue"
        );
        // "surevaluation" n'est pas sous-chaine de "sous-evaluation".
        assert!(
            !texte.contains("surevaluation"),
            "le PDF d'une sous-evaluation ne doit pas afficher 'surevaluation'"
        );
    }

    // AC 24 : la section gap de perception cite ses sources academiques, et le PDF
    // rendu mentionne au moins DEUX des trois sources attendues (libelles exacts
    // de perception_sources()). On verifie sur la fixture de coherence.
    #[test]
    #[serial_test::serial(typst)]
    fn perception_sources_academiques_dans_le_pdf() {
        let pdf = build(&report_data_avec_gap(0.0)).expect("build PDF");
        let texte = texte_pdf(&pdf);

        let attendues = ["Sopra Steria", "METR", "arXiv 2502.15870"];
        let presentes = attendues.iter().filter(|s| texte.contains(**s)).count();
        assert!(
            presentes >= 2,
            "au moins deux des sources {attendues:?} doivent apparaitre dans le PDF, \
             trouve {presentes}.\nTexte extrait : {texte}"
        );
    }

    // AC 27 : l'email du client ne doit JAMAIS apparaitre dans le PDF, ni dans le
    // texte rendu (couverture, corps, pied de page), ni dans les metadonnees du
    // document (/Info : Title, Author, Subject, Keywords, ...). On injecte un
    // email canary unique et improbable pour eviter tout faux negatif par
    // collision avec un autre contenu.
    #[test]
    #[serial_test::serial(typst)]
    fn ac27_email_client_absent_du_texte_et_des_metadonnees_du_pdf() {
        const CANARY: &str = "unique-canary-xyz@example.test";

        let mut assessment = assessment_complet();
        assessment.email = Some(CANARY.to_string());

        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData complet");

        let pdf = build(&data).expect("build PDF complet");

        let texte = texte_pdf(&pdf);
        assert!(
            !texte.contains(CANARY),
            "l'email client ne doit pas apparaitre dans le texte du PDF (AC 27)"
        );

        let metadonnees = metadonnees_pdf(&pdf);
        assert!(
            !metadonnees.contains(CANARY),
            "l'email client ne doit pas apparaitre dans les metadonnees /Info du PDF (AC 27)"
        );

        // Filet de securite supplementaire : meme une fuite hors texte/metadonnees
        // (commentaire PDF, flux non rendu) serait captee en scannant les octets
        // bruts. L'email canary est de l'ASCII, donc detectable tel quel dans le
        // buffer si jamais il y figurait en clair.
        assert!(
            !pdf.windows(CANARY.len()).any(|w| w == CANARY.as_bytes()),
            "l'email client ne doit apparaitre nulle part dans les octets du PDF (AC 27)"
        );
    }

    // --- Section CTA "Prochaines etapes avec Lunatech" (spec 03, T-03-18, AC 28) ---

    // AC 28 : la section CTA doit reellement atteindre le PDF compile. On rend un
    // PDF complet, on extrait le texte et on verifie la presence de tous les
    // elements porteurs de la section : le titre (valeur exacte du catalogue FR
    // [cta].title), les libelles des trois modalites, l'email de contact
    // (config.lunatech_contact_email, ai-audit@lunatech.com par defaut), la
    // mention legale "offert et sans engagement", et le prefixe de reference
    // LUNA-. On lit les valeurs exactes depuis le catalogue plutot que de les
    // coder en dur, pour rester aligne avec locales/fr.toml.
    //
    // Canary de sobriete (AC 28, rapport sobre, pas de discours commercial) :
    // aucun superlatif marketing dans le texte rendu de tout le PDF.
    #[test]
    #[serial_test::serial(typst)]
    fn ac28_section_cta_atteint_le_pdf_avec_contact_et_sans_superlatif() {
        let config = config_test();
        let data = report_data_complet();
        let texte = texte_pdf(&build(&data).expect("build PDF complet"));

        let cta = &crate::i18n::Catalog::global()
            .get(crate::i18n::Locale::Fr)
            .cta;

        // Titre de la section (valeur exacte du catalogue FR).
        assert!(
            texte.contains(&cta.title),
            "le titre de la section CTA {:?} doit apparaitre dans le PDF.\nTexte extrait : {texte}",
            cta.title
        );

        // Libelles des trois modalites d'accompagnement.
        for label in [
            &cta.modality1_label,
            &cta.modality2_label,
            &cta.modality3_label,
        ] {
            assert!(
                texte.contains(label),
                "le libelle de modalite {label:?} doit apparaitre dans le PDF"
            );
        }

        // Email de contact Lunatech, injecte depuis la config (jamais l'email du
        // client). Defaut ai-audit@lunatech.com en config de test.
        assert_eq!(
            config.lunatech_contact_email, "ai-audit@lunatech.com",
            "pre-condition : l'email de contact de test est celui par defaut"
        );
        assert!(
            texte.contains(&config.lunatech_contact_email),
            "l'email de contact {:?} doit apparaitre dans le PDF (AC 28)",
            config.lunatech_contact_email
        );

        // Mention legale "offert et sans engagement" (valeur exacte du catalogue).
        assert!(
            texte.contains(&cta.legal_note),
            "la mention legale {:?} doit apparaitre dans le PDF",
            cta.legal_note
        );
        // Garde explicite sur la formulation attendue par la spec.
        assert!(
            texte.contains("offert et sans engagement"),
            "la mention 'offert et sans engagement' doit apparaitre litteralement"
        );

        // Numero de reference present dans la section (rappel LUNA-).
        assert!(
            texte.contains("LUNA-"),
            "la reference LUNA- doit apparaitre dans le PDF (rappel CTA)"
        );

        // Canary de sobriete : aucun superlatif commercial dans tout le PDF.
        // On compare en minuscules pour attraper les variantes de casse.
        let texte_min = texte.to_lowercase();
        for superlatif in [
            "exceptionnel",
            "incontournable",
            "leader",
            "revolutionnaire",
        ] {
            assert!(
                !texte_min.contains(superlatif),
                "superlatif commercial interdit dans le PDF : {superlatif:?}"
            );
        }
    }

    // --- T-03-26 (b) : canary em dash / en dash / emoji sur le PDF FR rendu ----

    // Indique si un caractere est un emoji a interdire dans la sortie utilisateur.
    // Plages couvertes (cf. T-03-26) : symboles supplementaires et pictogrammes
    // U+1F300..=U+1FAFF, et symboles divers / dingbats U+2600..=U+27BF. Le signe
    // moins typographique U+2212 (rendu par Typst pour les nombres negatifs) n'est
    // PAS un emoji et n'est PAS dans ces plages : il reste autorise.
    fn est_emoji(c: char) -> bool {
        let u = c as u32;
        (0x1_F300..=0x1_FAFF).contains(&u) || (0x2600..=0x27BF).contains(&u)
    }

    // T-03-26 (b) : le PDF FR rendu ne doit contenir AUCUN em dash (U+2014), en
    // dash (U+2013) ni emoji. Le signe moins typographique U+2212, lui, reste
    // autorise (Typst l'emet pour les nombres negatifs, ex le gap -25). On rend un
    // PDF complet, on extrait le texte via l'extracteur /ToUnicode et on scanne.
    #[test]
    #[serial_test::serial(typst)]
    fn t0326_pdf_fr_sans_em_dash_en_dash_ni_emoji() {
        let texte = texte_pdf(&build(&report_data_complet()).expect("build PDF complet"));

        assert!(
            !texte.contains('\u{2014}'),
            "em dash (U+2014) interdit dans le PDF rendu"
        );
        assert!(
            !texte.contains('\u{2013}'),
            "en dash (U+2013) interdit dans le PDF rendu"
        );
        let emoji: Vec<char> = texte.chars().filter(|c| est_emoji(*c)).collect();
        assert!(
            emoji.is_empty(),
            "emoji(s) interdit(s) dans le PDF rendu : {emoji:?}"
        );
    }

    // --- T-02-15 : rapport ETENDU (donnees + rendu PDF) -------------------------

    use crate::extended::consensus::compute_consensus;
    use crate::extended::invitation::Role;
    use crate::extended::response::ExtendedResponse;
    use crate::extended::verbatim::Verbatim;
    use crate::report::charts::{ChartTheme, DimensionLabels};
    use crate::report::extended_charts::heatmap_svg;
    use crate::report::ExtendedReportData;

    // Reponse d'invite de fixture, rattachee a un role.
    fn reponse_etendue(
        role: Role,
        answers: serde_json::Value,
        libre: Option<&str>,
    ) -> ExtendedResponse {
        ExtendedResponse {
            id: "r".into(),
            campaign_id: "c".into(),
            role,
            answers,
            free_text: libre.map(str::to_string),
            submitted_at: chrono::Utc::now(),
        }
    }

    // Construit un ExtendedReportData de fixture : rapport solo complet du
    // commanditaire + consensus sur 4 reponses (friction marquee sur la Strategie)
    // + verbatims + heatmap SVG. Rendu FR (epingle).
    fn extended_report_data_complet() -> ExtendedReportData {
        use crate::i18n::Locale;
        let base = report_data_complet();
        let responses = vec![
            reponse_etendue(
                Role::Decideur,
                serde_json::json!({ "q3_stage": 5, "q7_talents": 4, "q9_culture": 4 }),
                Some("La direction avance plus vite que le terrain."),
            ),
            reponse_etendue(
                Role::Manager,
                serde_json::json!({ "q3_stage": 2, "q7_talents": 3, "q9_culture": 3 }),
                Some("Manque de temps pour se former serieusement."),
            ),
            reponse_etendue(
                Role::Technique,
                serde_json::json!({ "q3_stage": 2, "q7_talents": 4, "q9_culture": 2 }),
                Some("Les donnees ne sont pas pretes pour l'AI."),
            ),
            reponse_etendue(
                Role::Operationnel,
                serde_json::json!({ "q3_stage": 1, "q7_talents": 2, "q9_culture": 2 }),
                Some("On ne voit pas encore l'interet au quotidien."),
            ),
        ];
        let consensus = compute_consensus(&responses);
        let verbatims: Vec<Verbatim> = crate::extended::verbatim::extract_verbatims(&responses);
        let labels = DimensionLabels::from_catalog(
            &crate::i18n::Catalog::global()
                .get(Locale::Fr)
                .report
                .dimensions,
        );
        let svg = heatmap_svg(&consensus, &ChartTheme::light_paper(), &labels).expect("heatmap");
        ExtendedReportData::assemble(base, &consensus, &verbatims, svg, Locale::Fr)
    }

    // build_extended doit produire un PDF valide (en-tete %PDF-, trailer %%EOF) de
    // taille raisonnable.
    #[test]
    #[serial_test::serial(typst)]
    fn build_extended_renvoie_un_pdf_valide() {
        let pdf = build_extended(&extended_report_data_complet()).expect("build PDF etendu");
        assert!(pdf.starts_with(b"%PDF-"), "en-tete %PDF- attendu");
        let queue = &pdf[pdf.len().saturating_sub(64)..];
        assert!(
            queue.windows(5).any(|w| w == b"%%EOF"),
            "le PDF etendu doit se terminer par %%EOF"
        );
        const PLANCHER: usize = 2 * 1024;
        const PLAFOND: usize = 4 * 1024 * 1024;
        assert!(
            pdf.len() > PLANCHER,
            "PDF etendu trop petit : {} octets",
            pdf.len()
        );
        assert!(
            pdf.len() < PLAFOND,
            "PDF etendu trop gros : {} octets",
            pdf.len()
        );
    }

    // render_extended_pdf (chemin async) doit produire un PDF valide via
    // spawn_blocking + timeout + evict, sans alterer la sortie de build_extended.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn render_extended_pdf_renvoie_un_pdf_valide() {
        let pdf = render_extended_pdf(extended_report_data_complet())
            .await
            .expect("render_extended_pdf");
        assert!(pdf.starts_with(b"%PDF-"), "en-tete %PDF- attendu");
    }

    // T-02-15 (coeur) : le texte du PDF etendu contient les titres des sections
    // etendues (consensus, heatmap, frictions, verbatims, plan ajuste), au moins un
    // verbatim, la mention de l'ecart-type/consensus, ET les sections solo (titre
    // de methodologie, entreprise auditee, provenance). Les titres sont lus depuis
    // le catalogue FR pour rester aligne sur locales/fr.toml.
    #[test]
    #[serial_test::serial(typst)]
    fn rapport_etendu_contient_les_sections_etendues_et_solo() {
        use crate::i18n::{Catalog, Locale};
        let data = extended_report_data_complet();
        let texte = texte_pdf(&build_extended(&data).expect("build PDF etendu"));
        let ext = &Catalog::global().get(Locale::Fr).extended;

        // Titres des cinq sections etendues.
        for titre in [
            ext.consensus_title.as_str(),
            ext.heatmap_title.as_str(),
            ext.frictions_title.as_str(),
            ext.verbatims_title.as_str(),
            ext.plan_title.as_str(),
        ] {
            assert!(
                texte.contains(titre),
                "titre de section etendue absent du PDF : {titre:?}.\nTexte : {texte}"
            );
        }

        // Au moins un verbatim de la fixture (fragment court et stable).
        assert!(
            texte.contains("terrain") || texte.contains("former") || texte.contains("donnees"),
            "aucun verbatim retrouve dans le PDF etendu"
        );

        // Mention de l'ecart-type / consensus (libelle du catalogue). L'en-tete du
        // tableau est typographie en majuscules par le template (upper(...)), on
        // compare donc en minuscules pour rester robuste a la casse.
        let texte_min = texte.to_lowercase();
        assert!(
            texte_min.contains(&ext.consensus_stddev_label.to_lowercase())
                || texte_min.contains(&ext.consensus_mean_label.to_lowercase()),
            "mention d'ecart-type ou de moyenne (consensus) absente du PDF.\nTexte : {texte}"
        );

        // Sections solo conservees : nom de l'entreprise et methodologie.
        assert!(
            texte.contains("Acme"),
            "entreprise auditee absente (section solo)"
        );
        let texte_sans_accent: String = texte
            .chars()
            .map(|c| match c {
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'É' => 'E',
                other => other,
            })
            .collect();
        assert!(
            texte_sans_accent.contains("Methodologie"),
            "section methodologie solo absente du rapport etendu"
        );
    }

    // T-02-15 : le rapport etendu rendu en FR ne contient ni em dash, ni en dash,
    // ni emoji (regle d'entreprise Lunatech), et aucun email canary ne fuit.
    #[test]
    #[serial_test::serial(typst)]
    fn rapport_etendu_sans_em_dash_emoji_ni_email_canary() {
        const CANARY: &str = "unique-canary-xyz@example.test";
        let mut base_assessment = assessment_complet();
        base_assessment.email = Some(CANARY.to_string());

        // On reconstruit une base avec l'email canary, le reste de la fixture est
        // inchange (consensus, verbatims, heatmap).
        let base = ReportData::build(
            &config_test(),
            &base_assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build base avec canary");
        let mut data = extended_report_data_complet();
        data.base = base;

        let pdf = build_extended(&data).expect("build PDF etendu");
        let texte = texte_pdf(&pdf);

        assert!(
            !texte.contains('\u{2014}'),
            "em dash interdit dans le PDF etendu"
        );
        assert!(
            !texte.contains('\u{2013}'),
            "en dash interdit dans le PDF etendu"
        );
        let emoji: Vec<char> = texte.chars().filter(|c| est_emoji(*c)).collect();
        assert!(
            emoji.is_empty(),
            "emoji interdit dans le PDF etendu : {emoji:?}"
        );
        assert!(
            !pdf.windows(CANARY.len()).any(|w| w == CANARY.as_bytes()),
            "l'email canary ne doit apparaitre nulle part dans le PDF etendu"
        );
    }
}
