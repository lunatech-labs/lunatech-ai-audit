//! Page résultats + génération PDF.

use crate::error::{AppError, AppResult};
use crate::models::Assessment;
use crate::report::pdf;
use crate::report::ReportData;
use crate::scoring;
use crate::scoring::benchmark::median_scores_for;
use crate::scoring::ActionItem;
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

/// Genere et renvoie le PDF de l'audit (`GET /audit/:id/report.pdf`).
///
/// Le travail CPU-bound (generation des SVG via plotters dans `ReportData::build`
/// puis compilation Typst dans `pdf::build`) est isole dans `spawn_blocking` pour
/// ne pas affamer le runtime async (decision (c) du plan). Un audit partiel
/// produit toujours un PDF marque d'un bandeau, jamais un 404 (decision (a),
/// AC 14). Le nom de fichier est date et le SIREN est sanitize avant insertion
/// dans l'en-tete (AC 13).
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

    // Donnees clonees/deplacees dans la closure pour etre 'static. La construction
    // de ReportData (SVG plotters) et la compilation Typst sont toutes deux
    // CPU-bound et restent donc dans le meme bloc isole.
    let config = state.config.clone();
    let (pdf_bytes, partial) =
        tokio::task::spawn_blocking(move || -> AppResult<(Vec<u8>, bool)> {
            let data = ReportData::build(&config, &assessment, &score, &recs, medians.as_ref())?;
            let partial = data.partial;
            let bytes = pdf::build(&data)?;
            Ok((bytes, partial))
        })
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("echec du join spawn_blocking : {e}")))??;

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
