//! Génération du rapport PDF final.

pub mod charts;
pub mod data;
pub mod filename;
pub mod fonts;
pub mod pdf;
pub mod perception;
pub mod provenance;
pub mod reference;
pub mod token;
pub mod typst_env;

pub use data::ReportData;
pub use filename::report_filename;
pub use reference::{audit_reference, AuditReference};
