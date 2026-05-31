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

/// Variante a partir de la reference deja calculee sous forme de chaine.
///
/// Sert le handler de telechargement, qui dispose de `ReportData::reference`
/// (une `String` derivee de la meme source que la reference imprimee dans le
/// PDF et l'email, AC 25/26). La chaine est nettoyee pour ne garder que les
/// caracteres surs en en-tete HTTP (`A-Z`, `0-9`, `-`), ce qui neutralise toute
/// injection de `Content-Disposition` (guillemets, CR, LF) ; un repli neutre
/// evite un segment vide si la chaine est entierement filtree.
pub fn filename_from_reference_str(reference: &str, locale: Locale) -> String {
    let cleaned: String = reference
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    let safe = if cleaned.is_empty() {
        "LUNA-INCONNU"
    } else {
        cleaned.as_str()
    };
    let prefix = &Catalog::global().get(locale).report.filename_prefix;
    format!("{}-{}.pdf", prefix, safe)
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

    #[test]
    fn filename_from_reference_str_fr_et_en() {
        let r = "LUNA-20260530-7K2QF3";
        assert_eq!(
            filename_from_reference_str(r, Locale::Fr),
            "rapport-LUNA-20260530-7K2QF3.pdf"
        );
        assert_eq!(
            filename_from_reference_str(r, Locale::En),
            "report-LUNA-20260530-7K2QF3.pdf"
        );
    }

    #[test]
    fn filename_from_reference_str_neutralise_l_injection() {
        // Guillemets, CR, LF et minuscules retires : aucune injection d'en-tete.
        let out = filename_from_reference_str("LUNA-2026\"\r\n-abcDEF", Locale::Fr);
        assert!(!out.contains('"'));
        assert!(!out.contains('\r'));
        assert!(!out.contains('\n'));
        assert_eq!(out, "rapport-LUNA-2026-DEF.pdf");
    }

    #[test]
    fn filename_from_reference_str_repli_si_vide() {
        let out = filename_from_reference_str("???", Locale::Fr);
        assert_eq!(out, "rapport-LUNA-INCONNU.pdf");
        assert!(!out.contains("--"));
    }
}
