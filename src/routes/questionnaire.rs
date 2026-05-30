//! Questionnaire en 4 étapes (Confirm, Self-eval, Use case, Submit).
//!
//! GET  /audit/:id/step/:n  affiche l'étape
//! POST /audit/:id/step/:n  sauvegarde puis redirige vers step n+1 ou /result

use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::{Path, State, Form};
use axum::response::Redirect;
use axum::response::Response;
use serde::Deserialize;
use crate::{AppState, error::{AppError, AppResult}};

#[derive(Template)]
#[template(path = "questionnaire.html")]
pub struct StepTemplate {
    pub audit_id: String,
    pub step: u8,
    pub total_steps: u8,
    pub progress_pct: u8,
    pub company_name: String,
    pub primary_color: String,
}

pub async fn show_step(
    State(state): State<AppState>,
    Path((id, n)): Path<(String, u8)>,
) -> AppResult<Response> {
    if !(1..=3).contains(&n) {
        return Err(AppError::NotFound);
    }

    let row: (String,) = sqlx::query_as("SELECT company_name FROM assessment WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::NotFound)?;

    let tpl = StepTemplate {
        audit_id: id,
        step: n,
        total_steps: 3,
        progress_pct: (n as u32 * 100 / 3) as u8,
        company_name: row.0,
        primary_color: state.config.company_primary_color.clone(),
    };
    Ok(tpl.into_response())
}

#[derive(Deserialize)]
pub struct StepForm {
    // Tous les champs du questionnaire en optionnel ; chaque étape n'envoie que ses propres champs.
    // Voir templates/questionnaire.html pour le mapping.
    #[serde(flatten)]
    pub answers: serde_json::Value,
}

pub async fn submit_step(
    State(state): State<AppState>,
    Path((id, n)): Path<(String, u8)>,
    Form(form): Form<StepForm>,
) -> AppResult<Redirect> {
    // Merge des réponses dans le JSON 'answers' de l'audit.
    let existing: (Option<String>,) =
        sqlx::query_as("SELECT answers FROM assessment WHERE id = ?")
            .bind(&id)
            .fetch_one(&state.db)
            .await
            .map_err(|_| AppError::NotFound)?;

    let mut current: serde_json::Value = existing.0
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    if let (Some(cur), Some(new)) = (current.as_object_mut(), form.answers.as_object()) {
        for (k, v) in new {
            cur.insert(k.clone(), v.clone());
        }
    }

    sqlx::query("UPDATE assessment SET answers = ? WHERE id = ?")
        .bind(current.to_string())
        .bind(&id)
        .execute(&state.db)
        .await?;

    let next = match n {
        1 | 2 => format!("/audit/{}/step/{}", id, n + 1),
        3 => format!("/audit/{}/result", id),
        _ => return Err(AppError::NotFound),
    };
    Ok(Redirect::to(&next))
}
