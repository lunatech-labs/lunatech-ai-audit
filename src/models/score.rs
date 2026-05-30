//! Modèle du score AI-Readiness.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DimensionScores {
    pub strategy: f32,
    pub data: f32,
    pub infrastructure: f32,
    pub talent: f32,
    pub governance: f32,
    pub culture: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    pub global: f32,
    pub level: MaturityLevel,
    pub by_dimension: DimensionScores,
    pub gap_perception: f32,
    pub score_self: f32,
    pub score_external: f32,
    pub score_usecase: f32,
}

/// Niveaux du AI Capability Assessment Model (Bruton et al. 2023).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum MaturityLevel {
    AdHoc,
    Initial,
    Reproductible,
    Defini,
    Optimise,
}

impl MaturityLevel {
    pub fn from_score(score: f32) -> Self {
        match score as u8 {
            0..=19 => Self::AdHoc,
            20..=39 => Self::Initial,
            40..=59 => Self::Reproductible,
            60..=79 => Self::Defini,
            _ => Self::Optimise,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::AdHoc => "Niveau 0 - Ad hoc",
            Self::Initial => "Niveau 1 - Initial",
            Self::Reproductible => "Niveau 2 - Reproductible",
            Self::Defini => "Niveau 3 - Défini",
            Self::Optimise => "Niveau 4 - Optimisé",
        }
    }
}
