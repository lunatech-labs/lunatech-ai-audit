//! Page résultats + génération PDF.

use crate::models::Assessment;
use crate::report::pdf;
use crate::report::ReportData;
use crate::scoring;
use crate::scoring::benchmark::median_scores_for;
use crate::scoring::ActionItem;
use crate::{error::AppResult, AppState};
use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::Response;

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

pub async fn download_pdf(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    let assessment = Assessment::load(&state.db, &id).await?;
    let score = scoring::compute(&assessment);
    let recs = scoring::recommendations(&assessment, &score);
    let medians = median_scores_for(&assessment);

    // Construction temporaire (T-01-11 fera le polish : spawn_blocking, headers
    // définitifs, nom de fichier daté, gestion partielle).
    let data = ReportData::build(&state.config, &assessment, &score, &recs, medians.as_ref())?;
    let pdf_bytes = pdf::build(&data)?;

    let filename = format!("audit-ai-{}.pdf", assessment.siren);
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", filename),
            ),
        ],
        pdf_bytes,
    )
        .into_response())
}
