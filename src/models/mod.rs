//! Modèles métier.

pub mod assessment;
pub mod company;
pub mod score;

pub use assessment::Assessment;
pub use company::Company;
pub use score::{Score, DimensionScores, MaturityLevel};
