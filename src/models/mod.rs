//! Modèles métier.

pub mod assessment;
pub mod company;
pub mod company_profile;
pub mod score;

pub use assessment::Assessment;
pub use company::Company;
pub use company_profile::CompanyProfile;
pub use score::{DimensionScores, MaturityLevel, Score};
