//! Génération du rapport PDF final.

pub mod canary;
pub mod charts;
pub mod data;
pub mod extended_charts;
pub mod extended_data;
pub mod filename;
pub mod fonts;
pub mod pdf;
pub mod perception;
pub mod provenance;
pub mod reference;
pub mod token;
pub mod typst_env;

pub use data::ReportData;
pub use extended_data::ExtendedReportData;
// report_filename est consomme par la future route tokenisee (T-03-25) ; le
// handler de telechargement direct utilise filename_from_reference_str.
#[allow(unused_imports)]
pub use filename::{filename_from_reference_str, report_filename};
// audit_reference n'est consomme que par son chemin complet (reference::) et par
// les tests via le chemin court ; on conserve le re-export pour l'API publique.
#[allow(unused_imports)]
pub use reference::{audit_reference, AuditReference};
