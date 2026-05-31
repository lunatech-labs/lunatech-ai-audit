//! Nom de fichier localise du rapport PDF (spec 03, T-03-14).
//!
//! Fonction pure et totale : ne fait aucun I/O et ne peut pas paniquer. Le
//! prefixe (`rapport` en FR, `report` en EN) provient du catalogue de chaines ;
//! la portion `LUNA-...` provient du numero de reference d'audit.

use crate::i18n::{Catalog, Locale};
use crate::report::AuditReference;

/// Construit le nom de fichier localise du rapport, sous la forme
/// `rapport-LUNA-YYYYMMDD-XXXXXX.pdf` (FR) ou
/// `report-LUNA-YYYYMMDD-XXXXXX.pdf` (EN).
///
/// Le prefixe est lu dans `Catalog::get(locale).report.filename_prefix`. La
/// fonction est pure : memes entrees, meme sortie, sans effet de bord.
pub fn report_filename(reference: &AuditReference, locale: Locale) -> String {
    let prefix = &Catalog::global().get(locale).report.filename_prefix;
    format!("{}-{}.pdf", prefix, reference.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::audit_reference;
    use chrono::{TimeZone, Utc};

    /// Reference fixee pour des assertions stables sur le nom de fichier.
    fn reference_fixe() -> AuditReference {
        let finished_at = Utc
            .with_ymd_and_hms(2026, 5, 30, 12, 0, 0)
            .single()
            .expect("instant UTC valide");
        audit_reference("audit-stable", finished_at)
    }

    #[test]
    fn nom_de_fichier_fr_commence_par_rapport() {
        let reference = reference_fixe();
        let nom = report_filename(&reference, Locale::Fr);
        assert_eq!(nom, format!("rapport-{}.pdf", reference.as_str()));
        assert!(nom.starts_with("rapport-LUNA-"));
        assert!(nom.ends_with(".pdf"));
    }

    #[test]
    fn nom_de_fichier_en_commence_par_report() {
        let reference = reference_fixe();
        let nom = report_filename(&reference, Locale::En);
        assert_eq!(nom, format!("report-{}.pdf", reference.as_str()));
        assert!(nom.starts_with("report-LUNA-"));
        assert!(nom.ends_with(".pdf"));
    }
}
