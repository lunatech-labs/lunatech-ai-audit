//! Page d'accueil : description du service + champ SIREN/nom entreprise.

use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::State;
use crate::{AppState, error::AppResult};

#[derive(Template)]
#[template(path = "home.html")]
pub struct HomeTemplate {
    pub company_name: String,
    pub primary_color: String,
    pub secondary_color: String,
}

pub async fn index(State(state): State<AppState>) -> AppResult<impl IntoResponse> {
    Ok(HomeTemplate {
        company_name: state.config.company_name,
        primary_color: state.config.company_primary_color,
        secondary_color: state.config.company_secondary_color,
    })
}
