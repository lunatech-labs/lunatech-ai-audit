//! Modèle du score AI-Readiness.

use serde::{Deserialize, Serialize};

use crate::i18n::{Catalog, Locale};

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

    /// Index numérique du niveau (0 a 4), partie chiffrée du libellé AI-CAM.
    fn index(&self) -> u8 {
        match self {
            Self::AdHoc => 0,
            Self::Initial => 1,
            Self::Reproductible => 2,
            Self::Defini => 3,
            Self::Optimise => 4,
        }
    }

    /// Libellé localisé du niveau, composé `"{level_word} {n} - {nom court}"`.
    ///
    /// Les chaines sont lues dans le catalogue i18n (section `[report.aicam]`).
    /// La sortie FR reste identique au libellé historique (AI-CAM, Bruton et al.
    /// 2023).
    pub fn label(&self, locale: Locale) -> String {
        let aicam = &Catalog::global().get(locale).report.aicam;
        let name = match self {
            Self::AdHoc => &aicam.level_0,
            Self::Initial => &aicam.level_1,
            Self::Reproductible => &aicam.level_2,
            Self::Defini => &aicam.level_3,
            Self::Optimise => &aicam.level_4,
        };
        format!("{} {} - {}", aicam.level_word, self.index(), name)
    }

    /// Description localisée du niveau de maturité (AI-CAM, Bruton et al. 2023).
    ///
    /// Phrases issues de SCORING.md, sans em dash, utilisées dans la section
    /// score du rapport PDF. La sortie FR reste identique au texte historique.
    pub fn description(&self, locale: Locale) -> &'static str {
        let aicam = &Catalog::global().get(locale).report.aicam;
        let desc = match self {
            Self::AdHoc => &aicam.desc_0,
            Self::Initial => &aicam.desc_1,
            Self::Reproductible => &aicam.desc_2,
            Self::Defini => &aicam.desc_3,
            Self::Optimise => &aicam.desc_4,
        };
        desc.as_str()
    }
}
