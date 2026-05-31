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
use chrono::Utc;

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
}

pub async fn show_result(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let assessment = Assessment::load(&state.db, &id).await?;
    let score = scoring::compute(&assessment);
    let recs = scoring::recommendations(&assessment, &score);

    Ok(ResultsTemplate {
        audit_id: id,
        company_name: assessment.company_name,
        score_global: score.global as u8,
        level_label: score.level.label().to_string(),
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
    })
}

/// Compose le nom de fichier du PDF au format `audit-ai-<siren>-<YYYYMMDD>.pdf`
/// (AC 13). Le SIREN est nettoye pour ne garder que ses chiffres ASCII, ce qui
/// neutralise toute injection d'en-tete (guillemets, CR, LF, caracteres de
/// controle). Si le SIREN nettoye est vide, un repli neutre est utilise pour ne
/// jamais produire de segment vide entre les tirets.
///
/// ```text
/// pdf_filename("123456789", "20260530") == "audit-ai-123456789-20260530.pdf"
/// ```
pub fn pdf_filename(siren: &str, date_yyyymmdd: &str) -> String {
    let cleaned: String = siren.chars().filter(|c| c.is_ascii_digit()).collect();
    let siren_safe = if cleaned.is_empty() {
        "inconnu"
    } else {
        cleaned.as_str()
    };
    format!("audit-ai-{}-{}.pdf", siren_safe, date_yyyymmdd)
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
async fn render_audit_pdf(
    config: AppConfig,
    assessment: Assessment,
    score: Score,
    recs: Recommendations,
    medians: Option<DimensionScores>,
    locale: crate::i18n::Locale,
) -> AppResult<(Vec<u8>, bool)> {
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
    let bytes = pdf::render_pdf(data).await?;
    Ok((bytes, partial))
}

/// Genere et renvoie le PDF de l'audit (`GET /audit/:id/report.pdf`).
///
/// Le travail CPU-bound (generation des SVG via plotters dans `ReportData::build`
/// puis compilation Typst dans `pdf::render_pdf`) est isole dans `spawn_blocking`
/// pour ne pas affamer le runtime async (decision (c) du plan), avec un timeout
/// global et une purge du cache comemo (AC 16). Un audit partiel produit toujours
/// un PDF marque d'un bandeau, jamais un 404 (decision (a), AC 14). Le nom de
/// fichier est date et le SIREN est sanitize avant insertion dans l'en-tete
/// (AC 13).
pub async fn download_pdf(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    let assessment = Assessment::load(&state.db, &id).await?;
    let score = scoring::compute(&assessment);
    let recs = scoring::recommendations(&assessment, &score);
    let medians = median_scores_for(&assessment);

    // Recupere avant le move : le SIREN sert a nommer le fichier dans le handler.
    let siren = assessment.siren.clone();

    // Rendu epingle FR tant que la prose analytique n'est pas traduite (decision
    // tasks.md). LocaleExt cablera la locale en T-03-15.
    let (pdf_bytes, partial) = render_audit_pdf(
        state.config.clone(),
        assessment,
        score,
        recs,
        medians,
        crate::i18n::Locale::Fr,
    )
    .await?;

    if partial {
        tracing::info!(audit_id = %id, "rapport PDF genere pour un audit partiel");
    }

    let today = Utc::now().format("%Y%m%d").to_string();
    let filename = pdf_filename(&siren, &today);

    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        pdf_bytes,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::pdf_filename;

    #[test]
    fn pdf_filename_nominal() {
        assert_eq!(
            pdf_filename("123456789", "20260530"),
            "audit-ai-123456789-20260530.pdf"
        );
    }

    #[test]
    fn pdf_filename_sanitize_siren() {
        let out = pdf_filename("123 456\"789\r\n", "20260530");
        assert_eq!(out, "audit-ai-123456789-20260530.pdf");
        assert!(!out.contains('"'));
        assert!(!out.contains('\r'));
        assert!(!out.contains('\n'));
        assert!(!out.contains(' '));
    }

    #[test]
    fn pdf_filename_siren_non_numerique_repli_neutre() {
        let out = pdf_filename("abc-xyz", "20260530");
        assert_eq!(out, "audit-ai-inconnu-20260530.pdf");
        // Aucun segment vide entre les tirets.
        assert!(!out.contains("--"));
    }

    #[test]
    fn pdf_filename_sans_caracteres_dangereux() {
        let out = pdf_filename("9\"9\r\n9", "20260530");
        assert!(!out.contains('"'));
        assert!(!out.contains('\r'));
        assert!(!out.contains('\n'));
    }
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
    async fn route_audit_complet_renvoie_un_pdf_conforme() {
        let state = state_de_test().await;
        let response = download_pdf(State(state), Path(ID_COMPLET.to_string()))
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

        // Content-Disposition : format exact attendu (AC 13).
        let disposition = header_str(&response, header::CONTENT_DISPOSITION).to_string();
        let today = chrono::Utc::now().format("%Y%m%d").to_string();
        let attendu = format!("attachment; filename=\"audit-ai-{SIREN_COMPLET}-{today}.pdf\"");
        assert_eq!(
            disposition, attendu,
            "le Content-Disposition doit suivre exactement le format AC 13"
        );

        // Decomposition explicite pour ne pas dependre uniquement de l'egalite.
        let prefixe = format!("attachment; filename=\"audit-ai-{SIREN_COMPLET}-");
        assert!(
            disposition.starts_with(&prefixe),
            "le nom de fichier doit commencer par audit-ai-<siren>-"
        );
        assert!(
            disposition.ends_with(".pdf\""),
            "le nom de fichier doit se terminer par .pdf"
        );
        // Exactement 8 chiffres de date entre le SIREN et .pdf.
        let date_segment = disposition
            .trim_start_matches(&prefixe)
            .trim_end_matches(".pdf\"");
        assert_eq!(
            date_segment.len(),
            8,
            "le segment de date doit faire 8 chiffres (YYYYMMDD), obtenu {date_segment:?}"
        );
        assert!(
            date_segment.chars().all(|c| c.is_ascii_digit()),
            "le segment de date doit etre uniquement numerique, obtenu {date_segment:?}"
        );
        // Pas de caractere parasite injecte dans l'en-tete.
        assert!(
            !date_segment.contains('"')
                && !disposition.contains('\r')
                && !disposition.contains('\n'),
            "le Content-Disposition ne doit contenir aucun guillemet ou saut de ligne parasite"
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

    // AUDIT PARTIEL (AC 14) : sur un audit non complete, la route renvoie 200 (PAS
    // 404) avec un PDF valide. Le SIREN partiel doit bien apparaitre dans le nom
    // de fichier.
    #[tokio::test]
    async fn route_audit_partiel_renvoie_200_et_pdf_valide() {
        let state = state_de_test().await;
        let response = download_pdf(State(state), Path(ID_PARTIEL.to_string()))
            .await
            .expect("un audit partiel ne doit pas faire echouer la route (AC 14)");

        assert_eq!(
            response.status(),
            StatusCode::OK,
            "un audit partiel doit renvoyer 200, jamais 404 (AC 14)"
        );
        assert_eq!(
            header_str(&response, header::CONTENT_TYPE),
            "application/pdf",
            "le Content-Type doit rester application/pdf pour un audit partiel"
        );
        let disposition = header_str(&response, header::CONTENT_DISPOSITION).to_string();
        assert!(
            disposition.contains(&format!("audit-ai-{SIREN_PARTIEL}-")),
            "le nom de fichier doit porter le SIREN de l'audit partiel"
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
        let res = download_pdf(State(state), Path("id-inexistant".to_string())).await;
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
        let recs = scoring::recommendations(&assessment, &score);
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
