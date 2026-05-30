//! Génération de graphiques SVG pour le rapport PDF.
//! V1.1 : implémentation via le crate `plotters`.

use crate::models::DimensionScores;

/// Stub V1 : retourne un SVG vide.
pub fn radar_svg(_scores: &DimensionScores) -> String {
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"></svg>"#.into()
}

/// Stub V1 : retourne un SVG vide.
pub fn comparison_bar_svg(_self_score: f32, _benchmark: f32) -> String {
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200"></svg>"#.into()
}
