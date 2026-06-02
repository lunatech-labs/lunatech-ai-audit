//! Page résultats + génération PDF.

use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::models::{Assessment, DimensionScores, Score};
use crate::report::pdf;
use crate::report::ReportData;
use crate::scoring;
use crate::scoring::benchmark::median_scores_for;
use crate::scoring::{ActionItem, Recommendations};
use crate::AppState;
use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::Response;

/// Page de resultats HTML.
///
/// EN desactive pour l'affichage (decision PO 2026-05-31) : la page est rendue
/// epinglee en FR. Le selecteur de langue et ses libelles ont ete retires du
/// template ; les champs `locale_is_*` et les libelles de selecteur ne sont donc
/// plus portes par la struct. Le mecanisme EN (catalogue, LocaleExt, canary)
/// reste en place pour une reactivation. Les recommandations portent deja leur
/// `effort_label` localise (lot 4b), affiche par le template via `r.effort_label`.
#[derive(Template)]
#[template(path = "results.html")]
pub struct ResultsTemplate {
    pub audit_id: String,
    pub company_name: String,
    pub score_global: u8,
    pub level_label: String,
    pub gap_perception: i8,
    pub dim_strategy: u8,
    pub dim_data: u8,
    pub dim_infra: u8,
    pub dim_talent: u8,
    pub dim_governance: u8,
    pub dim_culture: u8,
    pub recommendations_30: Vec<ActionItem>,
    pub recommendations_60: Vec<ActionItem>,
    pub recommendations_90: Vec<ActionItem>,
    pub primary_color: String,
    // Code ISO de la locale courante ("fr") pour l'attribut lang. EN desactive
    // pour l'affichage (decision PO 2026-05-31) : la page est toujours FR.
    pub locale_code: String,
    // Libelles localises de la page (resolus depuis le Catalog).
    pub label_score_heading: String,
    pub label_gap: String,
    pub label_gap_suffix: String,
    pub label_dimensions_heading: String,
    pub label_plan_heading: String,
    pub label_horizon_30: String,
    pub label_horizon_60: String,
    pub label_horizon_90: String,
    pub label_effort_prefix: String,
    pub label_download: String,
    // Noms localises des 6 dimensions.
    pub label_dim_strategy: String,
    pub label_dim_data: String,
    pub label_dim_infrastructure: String,
    pub label_dim_talent: String,
    pub label_dim_governance: String,
    pub label_dim_culture: String,
}

pub async fn show_result(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    // EN desactive pour l'affichage (decision PO 2026-05-31) : la page de
    // resultats est rendue epinglee en FR. On n'utilise plus la locale resolue
    // par LocaleExt (extracteur retire de la signature) ; les recos et les
    // libelles sont resolus en FR. Mecanisme EN conserve pour reactivation.
    let locale = crate::i18n::Locale::Fr;
    let assessment = Assessment::load(&state.db, &id).await?;
    let score = scoring::compute(&assessment);
    let recs = scoring::recommendations(&assessment, &score, locale);

    let strings = crate::i18n::Catalog::global().get(locale);
    let page = &strings.results_page;
    let dims = &strings.report.dimensions;

    Ok(ResultsTemplate {
        audit_id: id,
        company_name: assessment.company_name,
        score_global: score.global as u8,
        level_label: score.level.label(locale),
        gap_perception: score.gap_perception as i8,
        dim_strategy: score.by_dimension.strategy as u8,
        dim_data: score.by_dimension.data as u8,
        dim_infra: score.by_dimension.infrastructure as u8,
        dim_talent: score.by_dimension.talent as u8,
        dim_governance: score.by_dimension.governance as u8,
        dim_culture: score.by_dimension.culture as u8,
        recommendations_30: recs.thirty_days,
        recommendations_60: recs.sixty_days,
        recommendations_90: recs.ninety_days,
        primary_color: state.config.company_primary_color,
        locale_code: locale.as_str().to_string(),
        label_score_heading: page.score_heading.clone(),
        label_gap: page.gap_label.clone(),
        label_gap_suffix: page.gap_suffix.clone(),
        label_dimensions_heading: page.dimensions_heading.clone(),
        label_plan_heading: page.plan_heading.clone(),
        label_horizon_30: page.horizon_30.clone(),
        label_horizon_60: page.horizon_60.clone(),
        label_horizon_90: page.horizon_90.clone(),
        label_effort_prefix: page.effort_prefix.clone(),
        label_download: page.download_button.clone(),
        label_dim_strategy: dims.strategy.clone(),
        label_dim_data: dims.data.clone(),
        label_dim_infrastructure: dims.infrastructure.clone(),
        label_dim_talent: dims.talent.clone(),
        label_dim_governance: dims.governance.clone(),
        label_dim_culture: dims.culture.clone(),
    })
}

/// Construit le `ReportData` puis rend le PDF de l'audit, en renvoyant les
/// octets et l'indicateur `partial` (audit incomplet -> bandeau, AC 14).
///
/// Pipeline reutilisable a partir des ingredients deja charges (config, audit,
/// score, recos, medianes, locale) : la route de telechargement et la future
/// route publique tokenisee (T-03-25) partagent ce meme chemin de rendu. La
/// construction du `ReportData` (SVG plotters) est CPU-bound : elle tourne dans
/// son propre `spawn_blocking`. Le rendu Typst, son timeout et la purge du cache
/// comemo sont delegues a [`pdf::render_pdf`].
pub(crate) async fn render_audit_pdf(
    config: AppConfig,
    assessment: Assessment,
    score: Score,
    recs: Recommendations,
    medians: Option<DimensionScores>,
    locale: crate::i18n::Locale,
) -> AppResult<RenderedReport> {
    // Capture avant que `config` ne soit deplace dans la closure spawn_blocking.
    let pdf_timeout = config.pdf_render_timeout();
    let data = tokio::task::spawn_blocking(move || -> AppResult<ReportData> {
        ReportData::build(
            &config,
            &assessment,
            &score,
            &recs,
            medians.as_ref(),
            locale,
        )
    })
    .await
    .map_err(|e| AppError::Internal(anyhow::anyhow!("echec du join spawn_blocking : {e}")))??;

    let partial = data.partial;
    // Reference deja derivee par ReportData::build de completed_at.or(created_at),
    // donc identique a celle imprimee dans le PDF et dans l'email (AC 25/26).
    let reference = data.reference.clone();
    let bytes = pdf::render_pdf(data, pdf_timeout).await?;
    Ok(RenderedReport {
        bytes,
        partial,
        reference,
    })
}

/// Sortie du pipeline de rendu : octets du PDF, indicateur d'audit partiel et
/// numero de reference d'audit (pour nommer le fichier de maniere coherente avec
/// le contenu du PDF, AC 25/26).
pub(crate) struct RenderedReport {
    pub(crate) bytes: Vec<u8>,
    pub(crate) partial: bool,
    pub(crate) reference: String,
}

/// Point UNIQUE de selection de la locale de rendu du rapport.
///
/// EN desactive pour l'affichage (decision PO 2026-05-31) : rendu epingle FR.
/// Mecanisme EN conserve (catalogue traduit, LocaleExt, canary de parite).
/// Reactivation = renvoyer `requested`.
///
/// L'epinglage ici force en FR toutes les sorties qui passent par ce point :
/// `download_pdf`, la route tokenisee `serve_pdf_by_token` ET l'email (dont la
/// locale de rendu derive de cette meme fonction).
pub(crate) fn render_locale(_requested: crate::i18n::Locale) -> crate::i18n::Locale {
    crate::i18n::Locale::Fr
}

/// Genere et renvoie le PDF de l'audit (`GET /audit/:id/report.pdf`).
///
/// Le travail CPU-bound (generation des SVG via plotters dans `ReportData::build`
/// puis compilation Typst dans `pdf::render_pdf`) est isole dans `spawn_blocking`
/// pour ne pas affamer le runtime async (decision (c) du plan), avec un timeout
/// global et une purge du cache comemo (AC 16).
///
/// Note de portee (AC 17 supersede pour cette route) : on NE refuse PAS un audit
/// incomplet ici. Le telechargement direct sert volontairement les audits
/// partiels avec un bandeau (decision produit, specs 04+, decision (a) AC 14). Le
/// controle de completude (409) s'appliquera uniquement a la route tokenisee
/// (T-03-25), ou un token n'existe que pour un audit finalise.
///
/// La locale demandee est resolue par `LocaleExt` puis passee par `render_locale`
/// (rendu dans la locale demandee). Le nom de fichier est localise et derive du
/// numero de reference d'audit (AC 32) ; la reference est nettoyee avant insertion
/// dans l'en-tete `Content-Disposition`.
pub async fn download_pdf(
    State(state): State<AppState>,
    Path(id): Path<String>,
    crate::i18n::LocaleExt(requested): crate::i18n::LocaleExt,
) -> AppResult<Response> {
    let assessment = Assessment::load(&state.db, &id).await?;
    let score = scoring::compute(&assessment);
    let medians = median_scores_for(&assessment);

    // Locale de rendu = locale demandee (render_locale) : les recos sont
    // construites dans cette meme locale, comme le ReportData et le nom de fichier.
    let locale = render_locale(requested);
    let recs = scoring::recommendations(&assessment, &score, locale);
    let rendered = render_audit_pdf(
        state.config.clone(),
        assessment,
        score,
        recs,
        medians,
        locale,
    )
    .await?;

    if rendered.partial {
        tracing::info!(audit_id = %id, "rapport PDF genere pour un audit partiel");
    }

    let filename = crate::report::filename_from_reference_str(&rendered.reference, locale);

    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        rendered.bytes,
    )
        .into_response())
}

// ----- T-01-13 : tests d'integration de la route PDF (validite, comptage de
// pages, headers, etat partiel, performance). -----
//
// Module IN-CRATE et non `tests/report_pdf.rs` : le crate est un binaire (pas de
// lib.rs), donc un test externe ne pourrait pas atteindre `crate::AppState` ni
// `super::download_pdf`. On appelle donc le handler DIRECTEMENT avec ses
// extracteurs (`State`, `Path`), ce qui evite aussi toute dependance a
// `tower::ServiceExt`.
//
// La table `assessment` n'existe dans aucune migration (dossier `migrations/`
// vide au moment de l'ecriture, gap remonte dans le rapport de tache). On la
// cree donc a la main dans une SQLite en memoire, en reproduisant exactement les
// colonnes lues par `Assessment::load` et inserees par `routes/enrich.rs`.
#[cfg(test)]
mod integration {
    use super::download_pdf;
    use crate::config::AppConfig;
    use crate::i18n::{Locale, LocaleExt};
    use crate::AppState;
    use axum::extract::{Path, State};
    use axum::http::{header, StatusCode};
    use axum::response::Response;

    // Config de test alignee sur celle des tests de `report/pdf.rs` : bases d'API
    // vides (aucun appel reseau dans ces tests), couleurs de marque renseignees.
    fn config_test() -> AppConfig {
        AppConfig::for_tests()
    }

    // Identifiants et SIREN des deux seeds, reutilises dans les assertions.
    const ID_COMPLET: &str = "11111111-1111-1111-1111-111111111111";
    const SIREN_COMPLET: &str = "123456789";
    const ID_PARTIEL: &str = "22222222-2222-2222-2222-222222222222";
    const SIREN_PARTIEL: &str = "987654321";

    // Cree une SQLite en memoire, la table `assessment` (colonnes exactes lues par
    // Assessment::load et inserees par enrich.rs), insere un audit COMPLET et un
    // audit PARTIEL, puis renvoie un AppState de test pret a l'emploi.
    //
    // Detail important : Assessment::load lit `id, siren, company_name, naf_code,
    // size_bucket, answers, enrichment, email, consent_recontact`. siren et
    // company_name y sont desserialises en String non Option : les colonnes
    // correspondantes doivent donc etre NON NULL et renseignees.
    async fn state_de_test() -> AppState {
        // SqlitePoolOptions sur ":memory:" : on force une seule connexion pour que
        // la base en memoire (privee a la connexion) reste la meme entre l'insert
        // et la lecture du handler.
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture de la SQLite en memoire de test");

        sqlx::query(
            "CREATE TABLE assessment (\
                 id TEXT PRIMARY KEY, \
                 siren TEXT NOT NULL, \
                 company_name TEXT NOT NULL, \
                 naf_code TEXT, \
                 size_bucket TEXT, \
                 created_at TEXT, \
                 answers TEXT, \
                 enrichment TEXT, \
                 email TEXT, \
                 consent_recontact INTEGER, \
                 completed_at TEXT, \
                 report_token TEXT, \
                 report_token_expires_at TEXT, \
                 report_token_locale TEXT\
             )",
        )
        .execute(&db)
        .await
        .expect("creation de la table assessment");

        // Audit COMPLET : answers q3..q10 et q12..q15 renseignes, naf_code et
        // size_bucket presents (memes valeurs que les seeds de report/pdf.rs).
        let answers_complet = serde_json::json!({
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
        })
        .to_string();

        sqlx::query(
            "INSERT INTO assessment \
                 (id, siren, company_name, naf_code, size_bucket, created_at, answers, enrichment, email, consent_recontact) \
             VALUES (?, ?, ?, ?, ?, datetime('now'), ?, ?, NULL, 0)",
        )
        .bind(ID_COMPLET)
        .bind(SIREN_COMPLET)
        .bind("Acme")
        .bind("62.01Z")
        .bind("PE")
        .bind(&answers_complet)
        .bind("{}")
        .execute(&db)
        .await
        .expect("insertion de l'audit complet");

        // Audit PARTIEL : answers vides, naf_code et size_bucket NULL.
        sqlx::query(
            "INSERT INTO assessment \
                 (id, siren, company_name, naf_code, size_bucket, created_at, answers, enrichment, email, consent_recontact) \
             VALUES (?, ?, ?, NULL, NULL, datetime('now'), ?, ?, NULL, 0)",
        )
        .bind(ID_PARTIEL)
        .bind(SIREN_PARTIEL)
        .bind("Vide")
        .bind("{}")
        .bind("{}")
        .execute(&db)
        .await
        .expect("insertion de l'audit partiel");

        AppState {
            config: config_test(),
            db,
            http: reqwest::Client::new(),
            token_cache: std::sync::Arc::new(tokio::sync::RwLock::new(None)),
            email: std::sync::Arc::new(crate::email::StubProvider::new()),
        }
    }

    // Lit l'en-tete `name` de la reponse en str, ou panique avec un message FR.
    fn header_str<'a>(response: &'a Response, name: header::HeaderName) -> &'a str {
        response
            .headers()
            .get(&name)
            .unwrap_or_else(|| panic!("l'en-tete {name} doit etre present"))
            .to_str()
            .unwrap_or_else(|_| panic!("l'en-tete {name} doit etre une chaine ASCII valide"))
    }

    // Lit le corps complet d'une reponse en octets (axum 0.7 : to_bytes exige une
    // borne explicite, usize::MAX convient pour un PDF de test).
    async fn corps_octets(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("lecture du corps de la reponse")
            .to_vec()
    }

    // Compte les pages d'un PDF typst-pdf 0.11 sur ses octets, meme methode que
    // les tests de report/pdf.rs : chaque page porte `/Type /Page`, le noeud
    // racine porte `/Type /Pages` (qui matche aussi le prefixe `/Type /Page`), on
    // retranche donc les `/Type /Pages`. On teste ici le CONTRAT de la route (les
    // octets PDF renvoyes au client), pas l'etape intermediaire de compilation.
    fn pages_dans_pdf(pdf: &[u8]) -> usize {
        let occurrences = |motif: &[u8]| pdf.windows(motif.len()).filter(|w| *w == motif).count();
        let total_page = occurrences(b"/Type /Page");
        let noeuds_pages = occurrences(b"/Type /Pages");
        total_page.saturating_sub(noeuds_pages)
    }

    // ROUTE NOMINALE (AC 1, 2, 13) : sur un audit complet seede, download_pdf
    // renvoie 200, Content-Type application/pdf, un Content-Disposition au format
    // exact `attachment; filename="audit-ai-<siren>-<YYYYMMDD>.pdf"`, un corps PDF
    // valide (%PDF- ... %%EOF) et 8 a 12 pages.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn route_audit_complet_renvoie_un_pdf_conforme() {
        let state = state_de_test().await;
        // Session FR (defaut LocaleExt) : le rendu suit la locale, donc le nom de
        // fichier doit etre prefixe `rapport-`.
        let response = download_pdf(
            State(state),
            Path(ID_COMPLET.to_string()),
            LocaleExt(Locale::Fr),
        )
        .await
        .expect("la route doit reussir sur un audit complet");

        // Statut 200.
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "un audit complet doit renvoyer 200"
        );

        // Content-Type application/pdf.
        assert_eq!(
            header_str(&response, header::CONTENT_TYPE),
            "application/pdf",
            "le Content-Type doit etre application/pdf"
        );

        // Content-Disposition : nom de fichier localise FR derive de la reference
        // LUNA (AC 32). Forme `attachment; filename="rapport-LUNA-YYYYMMDD-XXXXXX.pdf"`.
        let disposition = header_str(&response, header::CONTENT_DISPOSITION).to_string();
        let prefixe = "attachment; filename=\"rapport-LUNA-".to_string();
        assert!(
            disposition.starts_with(&prefixe),
            "le nom de fichier FR doit commencer par rapport-LUNA-, obtenu {disposition:?}"
        );
        assert!(
            disposition.ends_with(".pdf\""),
            "le nom de fichier doit se terminer par .pdf"
        );
        // Coeur de la reference : YYYYMMDD-XXXXXX (8 chiffres, tiret, 6 symboles).
        let coeur = disposition
            .trim_start_matches(&prefixe)
            .trim_end_matches(".pdf\"");
        let (date_segment, suffixe) = coeur
            .split_once('-')
            .expect("la reference doit contenir un tiret entre date et suffixe");
        assert_eq!(
            date_segment.len(),
            8,
            "le segment de date doit faire 8 chiffres (YYYYMMDD), obtenu {date_segment:?}"
        );
        assert!(
            date_segment.chars().all(|c| c.is_ascii_digit()),
            "le segment de date doit etre uniquement numerique, obtenu {date_segment:?}"
        );
        assert_eq!(
            suffixe.len(),
            6,
            "le suffixe de reference doit faire 6 symboles, obtenu {suffixe:?}"
        );
        // Pas de caractere parasite injecte dans l'en-tete.
        assert!(
            !disposition.contains('\r') && !disposition.contains('\n'),
            "le Content-Disposition ne doit contenir aucun saut de ligne parasite"
        );

        // Corps : PDF valide non tronque.
        let pdf = corps_octets(response).await;
        assert!(
            pdf.starts_with(b"%PDF-"),
            "le corps doit commencer par l'en-tete %PDF-"
        );
        let queue_debut = pdf.len().saturating_sub(64);
        assert!(
            pdf[queue_debut..].windows(5).any(|w| w == b"%%EOF"),
            "le corps doit se terminer par le trailer %%EOF (fichier non tronque)"
        );

        // Nombre de pages (AC 2).
        let pages = pages_dans_pdf(&pdf);
        // pages > 0 distingue une vraie regression de pagination d'une rupture de
        // la methode de comptage (ex compression future de typst-pdf).
        assert!(pages > 0, "le comptage de pages ne doit pas renvoyer 0");
        assert!(
            (8..=12).contains(&pages),
            "le PDF complet doit faire 8 a 12 pages A4 (AC 2), obtenu {pages}"
        );
    }

    // AUDIT PARTIEL (AC 14, AC 17 supersede ici) : sur un audit non complete, la
    // route renvoie 200 (PAS 404, PAS 409) avec un PDF valide marque d'un bandeau.
    // Le controle de completude est reserve a la route tokenisee (T-03-25).
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn route_audit_partiel_renvoie_200_et_pdf_valide() {
        let state = state_de_test().await;
        let response = download_pdf(
            State(state),
            Path(ID_PARTIEL.to_string()),
            LocaleExt(Locale::Fr),
        )
        .await
        .expect("un audit partiel ne doit pas faire echouer la route (AC 14)");

        assert_eq!(
            response.status(),
            StatusCode::OK,
            "un audit partiel doit renvoyer 200, jamais 404 ni 409 (AC 14)"
        );
        assert_eq!(
            header_str(&response, header::CONTENT_TYPE),
            "application/pdf",
            "le Content-Type doit rester application/pdf pour un audit partiel"
        );
        let disposition = header_str(&response, header::CONTENT_DISPOSITION).to_string();
        assert!(
            disposition.contains("rapport-LUNA-"),
            "le nom de fichier d'un audit partiel reste un rapport-LUNA-, obtenu {disposition:?}"
        );

        let pdf = corps_octets(response).await;
        assert!(
            pdf.starts_with(b"%PDF-"),
            "le corps de l'audit partiel doit etre un PDF valide (%PDF-)"
        );
        let pages = pages_dans_pdf(&pdf);
        assert!(pages > 0, "le comptage de pages ne doit pas renvoyer 0");
        assert!(
            (8..=12).contains(&pages),
            "le PDF partiel doit rester dans 8 a 12 pages (AC 2 + AC 14), obtenu {pages}"
        );
    }

    // ID INCONNU : un audit absent doit produire une erreur (Database / RowNotFound
    // via fetch_one), qui se traduit cote IntoResponse en 500. On verifie qu'on
    // n'a PAS un Ok silencieux : c'est le contrat de Assessment::load (fetch_one).
    #[tokio::test]
    async fn route_id_inconnu_ne_renvoie_pas_un_pdf() {
        let state = state_de_test().await;
        let res = download_pdf(
            State(state),
            Path("id-inexistant".to_string()),
            LocaleExt(Locale::Fr),
        )
        .await;
        let err = res
            .err()
            .expect("un id d'audit inconnu doit produire une erreur, pas un PDF");
        // Le contrat IntoResponse mappe cette erreur en 500 generique, sans fuite.
        assert_eq!(
            axum::response::IntoResponse::into_response(err).status(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "un id inconnu doit retomber en 500 generique"
        );
    }

    // PAGE DE RESULTATS HTML (T-03-17) : EN desactive pour l'affichage (decision
    // PO 2026-05-31). show_result rend desormais la page epinglee en FR, quelle
    // que soit la locale de session (le parametre LocaleExt a ete retire de la
    // signature). Le selecteur de langue a ete retire du template. On rend le
    // template en chaine et on verifie que la page est en FR.
    // Rend la page de resultats et renvoie le HTML.
    async fn rendre_page_resultats() -> String {
        use super::show_result;
        use askama_axum::IntoResponse;
        use axum::extract::{Path, State};

        let state = state_de_test().await;
        let response = show_result(State(state), Path(ID_COMPLET.to_string()))
            .await
            .expect("show_result doit reussir sur un audit complet")
            .into_response();
        let bytes = corps_octets(response).await;
        String::from_utf8(bytes).expect("la page de resultats doit etre de l'UTF-8 valide")
    }

    #[tokio::test]
    async fn show_result_rend_en_francais_par_defaut() {
        let html = rendre_page_resultats().await;

        assert!(
            html.contains("Votre score AI-Readiness"),
            "le titre de score FR doit etre present"
        );
        assert!(
            html.contains("Détail par dimension"),
            "le titre de section dimensions FR doit etre present"
        );
        assert!(
            html.contains("<span>Stratégie</span>"),
            "le nom de dimension FR Stratégie doit etre present"
        );
        // Selecteur de langue retire (EN desactive pour l'affichage).
        assert!(
            !html.contains("/preferences/locale"),
            "le selecteur de langue doit avoir ete retire du template"
        );
    }

    // EN desactive pour l'affichage (decision PO 2026-05-31) : meme avec une
    // session EN, la page reste rendue en FR (epinglage). On le prouve en passant
    // par le routeur reel avec un en-tete Accept-Language en, ce qui exercerait
    // l'extracteur de locale s'il etait encore branche.
    #[tokio::test]
    async fn show_result_reste_fr_meme_en_session_en() {
        use axum::body::Body;
        use axum::http::Request;
        use axum::routing::get;
        use axum::Router;
        use tower::ServiceExt;

        let state = state_de_test().await;
        let app = Router::new()
            .route("/audit/:id/result", get(super::show_result))
            .with_state(state);

        let response = app
            .oneshot(
                Request::builder()
                    .uri(format!("/audit/{ID_COMPLET}/result"))
                    .header("accept-language", "en")
                    .body(Body::empty())
                    .expect("construction de la requete"),
            )
            .await
            .expect("appel de la route show_result");
        let bytes = corps_octets(response).await;
        let html = String::from_utf8(bytes).expect("HTML UTF-8 valide");

        assert!(
            html.contains("Détail par dimension"),
            "la page doit rester en FR meme en session EN (epinglage)"
        );
        assert!(
            !html.contains("Breakdown by dimension"),
            "aucun libelle EN ne doit apparaitre (rendu epingle FR)"
        );
    }

    // PERFORMANCE (AC 1) : la generation du PDF doit tenir sous 3 secondes.
    //
    // L'AC 1 vise 3 s pour la route complete. On mesure ici le coeur CPU-bound
    // (ReportData::build + pdf::build) sur l'audit complet, qui domine entierement
    // le cout : la lecture SQLite en memoire est negligeable. La cible spec est
    // pensee pour une build --release ; en debug le compilateur Typst est plus
    // lent, mais on conserve le seuil strict de 3 s de l'AC. Si la mesure
    // s'approche de la limite (cas debug lent), elle est imprimee pour suivi. Un
    // depassement reel est un defaut a remonter, pas a masquer en relachant le
    // seuil.
    #[tokio::test]
    #[serial_test::serial(typst)]
    async fn generation_pdf_complet_sous_trois_secondes() {
        use crate::models::Assessment;
        use crate::report::ReportData;
        use crate::scoring::{self, benchmark::median_scores_for};
        use std::time::Instant;

        let state = state_de_test().await;
        let assessment = Assessment::load(&state.db, ID_COMPLET)
            .await
            .expect("chargement de l'audit complet");
        let score = scoring::compute(&assessment);
        let recs = scoring::recommendations(&assessment, &score, crate::i18n::Locale::Fr);
        let medians = median_scores_for(&assessment);

        // Mesure du chemin CPU-bound complet (build des SVG + compilation Typst +
        // export PDF), execute en bloquant sur le thread de test.
        let debut = Instant::now();
        let data = ReportData::build(
            &state.config,
            &assessment,
            &score,
            &recs,
            medians.as_ref(),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData");
        let pdf = crate::report::pdf::build(&data).expect("build PDF");
        let ecoule = debut.elapsed();

        assert!(
            pdf.starts_with(b"%PDF-"),
            "le PDF mesure doit etre valide (%PDF-)"
        );
        // Trace lisible meme quand le test passe : utile pour suivre la marge.
        println!("generation PDF complet en {ecoule:?} (cible AC 1 : < 3 s)");
        assert!(
            ecoule < std::time::Duration::from_secs(3),
            "la generation du PDF complet doit tenir sous 3 s (AC 1), obtenu {ecoule:?}"
        );
    }
}
