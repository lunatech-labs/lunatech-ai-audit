//! Numero de reference d'audit LUNA (spec 03, AC #25, #26, #27).
//!
//! Produit un identifiant lisible et stable de la forme `LUNA-YYYYMMDD-XXXXXX`
//! ou la partie date vient de la finalisation de l'audit (UTC) et la partie
//! `XXXXXX` est un derive deterministe de l'identifiant d'audit. La fonction est
//! totale et pure : aucun I/O, aucun panic, meme sur un identifiant vide.

use std::fmt;

use chrono::{DateTime, Datelike, Utc};

/// Alphabet base32 de Crockford, en majuscules, sans les caracteres ambigus
/// I, L, O et U (voir https://www.crockford.com/base32.html).
const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Numero de reference d'audit, du type `LUNA-YYYYMMDD-XXXXXX`.
///
/// Newtype autour d'une `String` deja formee. Construite exclusivement par
/// [`audit_reference`], ce qui garantit le format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReference(String);

impl AuditReference {
    /// Renvoie la reference sous forme de chaine empruntee.
    ///
    /// Exemple de forme produite : `LUNA-20260530-7K2QF3`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AuditReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Construit le numero de reference d'audit `LUNA-YYYYMMDD-XXXXXX`.
///
/// - `YYYYMMDD` est la date de finalisation `finished_at`, formatee en UTC.
/// - `XXXXXX` est derive de `audit_id` : `blake3::hash(audit_id.as_bytes())`,
///   dont on prend les 4 premiers octets (32 bits). On n'en garde que 30 bits,
///   encodes en base32 Crockford sur 6 caracteres (voir
///   https://www.crockford.com/base32.html), sans I, L, O ni U.
///
/// Fonction totale et deterministe : un meme couple `(audit_id, finished_at)`
/// produit toujours la meme reference. Aucun `unwrap`, aucun I/O.
///
/// Pour `finished_at` au 30 mai 2026, la reference a la forme
/// `LUNA-20260530-XXXXXX` ou les 6 derniers caracteres derivent de `audit_id`.
pub fn audit_reference(audit_id: &str, finished_at: DateTime<Utc>) -> AuditReference {
    let date = format!(
        "{:04}{:02}{:02}",
        finished_at.year(),
        finished_at.month(),
        finished_at.day()
    );

    // 4 premiers octets du hash blake3 -> 32 bits big-endian, dont on ne garde
    // que les 30 bits de poids fort (6 symboles base32 de 5 bits chacun).
    let hash = blake3::hash(audit_id.as_bytes());
    let bytes = hash.as_bytes();
    let value32 = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let value30 = value32 >> 2;

    let suffix = crockford_30bits(value30);

    AuditReference(format!("LUNA-{date}-{suffix}"))
}

/// Encode les 30 bits de poids faible de `value` en 6 symboles base32 Crockford
/// (voir https://www.crockford.com/base32.html), du plus significatif au moins
/// significatif. Les bits au-dela du 30e sont ignores.
fn crockford_30bits(value: u32) -> String {
    let mut out = String::with_capacity(6);
    // 6 groupes de 5 bits : decalages 25, 20, 15, 10, 5, 0.
    for shift in (0..6).rev() {
        let index = ((value >> (shift * 5)) & 0b1_1111) as usize;
        out.push(CROCKFORD_ALPHABET[index] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// Construit un `DateTime<Utc>` a partir d'un instant UTC simple.
    fn utc(year: i32, month: u32, day: u32, hour: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, hour, min, 0)
            .single()
            .expect("instant UTC valide")
    }

    #[test]
    fn reference_est_deterministe_sur_cent_appels() {
        let finished_at = utc(2026, 5, 30, 12, 0);
        let attendu = audit_reference("audit-stable", finished_at);
        for _ in 0..100 {
            assert_eq!(
                audit_reference("audit-stable", finished_at),
                attendu,
                "la reference doit etre identique pour un meme couple"
            );
        }
    }

    /// Valide manuellement le format `^LUNA-\d{8}-[A-Z0-9]{6}$` (pas de crate
    /// regex dans le projet).
    fn respecte_le_format(reference: &str) -> bool {
        let mut parts = reference.split('-');
        let prefixe = parts.next();
        let date = parts.next();
        let suffixe = parts.next();
        if prefixe != Some("LUNA") || parts.next().is_some() {
            return false;
        }
        let date_ok = date.is_some_and(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()));
        let suffixe_ok = suffixe.is_some_and(|s| {
            s.len() == 6
                && s.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        });
        date_ok && suffixe_ok
    }

    #[test]
    fn format_respecte_pour_mille_identifiants() {
        let finished_at = utc(2026, 5, 30, 8, 15);
        for i in 0..1000 {
            let id = format!("audit-{i}");
            let reference = audit_reference(&id, finished_at);
            assert!(
                respecte_le_format(reference.as_str()),
                "format invalide pour {id} : {}",
                reference.as_str()
            );
        }
    }

    #[test]
    fn suffixe_sans_caracteres_ambigus_sur_dix_mille_tirages() {
        let finished_at = utc(2026, 1, 1, 0, 0);
        for i in 0..10_000 {
            let id = format!("entreprise-{i}");
            let reference = audit_reference(&id, finished_at);
            // Le suffixe est la portion apres le second tiret (positions 14..20).
            let suffix = &reference.as_str()["LUNA-20260101-".len()..];
            assert_eq!(suffix.len(), 6, "suffixe de 6 caracteres attendu");
            for c in suffix.chars() {
                assert!(
                    !matches!(c, 'I' | 'L' | 'O' | 'U'),
                    "caractere ambigu {c} trouve dans {suffix} (id {id})"
                );
            }
        }
    }

    #[test]
    fn la_portion_date_suit_le_fuseau_utc_et_pas_le_local() {
        // 2026-05-30 23:30 Europe/Paris (UTC+2 en ete) -> 21:30 UTC le 2026-05-30.
        let paris_soir = utc(2026, 5, 30, 21, 30);
        let reference = audit_reference("a", paris_soir);
        assert!(
            reference.as_str().starts_with("LUNA-20260530-"),
            "21:30 UTC reste le 30 mai : {}",
            reference.as_str()
        );

        // 2026-05-31 01:30 Europe/Paris (UTC+2) -> 23:30 UTC le 2026-05-30.
        let paris_nuit = utc(2026, 5, 30, 23, 30);
        let reference = audit_reference("a", paris_nuit);
        assert!(
            reference.as_str().starts_with("LUNA-20260530-"),
            "23:30 UTC reste le 30 mai (et non le 31) : {}",
            reference.as_str()
        );
    }

    #[test]
    fn crockford_borne_haute_et_basse() {
        // 0 -> "000000" ; tous les bits a 1 sur 30 -> dernier symbole de l'alphabet.
        assert_eq!(crockford_30bits(0), "000000");
        assert_eq!(crockford_30bits(0x3FFF_FFFF), "ZZZZZZ");
    }

    #[test]
    fn display_egal_a_as_str() {
        let reference = audit_reference("audit-display", utc(2026, 5, 30, 10, 0));
        assert_eq!(reference.to_string(), reference.as_str());
    }
}
