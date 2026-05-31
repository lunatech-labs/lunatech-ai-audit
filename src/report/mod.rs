//! Génération du rapport PDF final.

pub mod charts;
pub mod data;
pub mod fonts;
pub mod pdf;
pub mod perception;
pub mod provenance;
pub mod reference;
pub mod typst_env;

pub use data::ReportData;
pub use reference::{audit_reference, AuditReference};
