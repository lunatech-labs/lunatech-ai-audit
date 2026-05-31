//! Token de partage public du rapport (spec 03, T-03-20).
//!
//! Le token est tire d'un CSPRNG de l'OS (`OsRng`) sur 32 octets, puis encode
//! en base64url sans padding. La longueur resultante est de 43 caracteres et le
//! charset est `[A-Za-z0-9_-]`. Le lien expire 30 jours apres son emission.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use rand::rngs::OsRng;
use rand::RngCore;

/// Nombre d'octets aleatoires tires avant encodage. 32 octets en base64url sans
/// padding donnent exactement 43 caracteres.
const TOKEN_BYTES: usize = 32;

/// Longueur attendue du token encode (base64url de 32 octets, sans padding).
const TOKEN_LEN: usize = 43;

/// Duree de validite du lien de partage, en jours (AC 19).
const EXPIRY_DAYS: i64 = 30;

/// Genere un nouveau token de partage : 32 octets du CSPRNG de l'OS, encodes en
/// base64url sans padding (43 caracteres).
pub fn generate() -> String {
    let mut bytes = [0u8; TOKEN_BYTES];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Verifie qu'une chaine a le format d'un token : exactement 43 caracteres du
/// charset base64url (`A-Z`, `a-z`, `0-9`, `-`, `_`). Ne valide ni l'existence
/// en base ni l'expiration.
pub fn validate(token: &str) -> bool {
    token.len() == TOKEN_LEN
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Calcule l'instant d'expiration du lien de partage : `now + 30 jours`.
pub fn report_link_expiry(now: DateTime<Utc>) -> DateTime<Utc> {
    now + Duration::days(EXPIRY_DAYS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::collections::HashSet;

    #[test]
    fn generate_a_la_bonne_longueur_et_le_bon_charset() {
        let token = generate();
        assert_eq!(token.len(), 43, "longueur base64url attendue : {token}");
        assert!(
            validate(&token),
            "le token genere doit etre valide : {token}"
        );
    }

    #[test]
    fn dix_mille_tokens_sont_tous_uniques() {
        let mut seen = HashSet::new();
        for _ in 0..10_000 {
            let token = generate();
            assert!(seen.insert(token.clone()), "collision detectee : {token}");
        }
    }

    #[test]
    fn report_link_expiry_ajoute_exactement_trente_jours() {
        let now = Utc
            .with_ymd_and_hms(2026, 5, 31, 10, 0, 0)
            .single()
            .expect("instant UTC valide");
        assert_eq!(report_link_expiry(now), now + Duration::days(30));
    }

    #[test]
    fn validate_rejette_la_mauvaise_longueur() {
        assert!(!validate(""));
        assert!(!validate("trop-court"));
        // 42 et 44 caracteres : valides en charset mais mauvaise longueur.
        assert!(!validate(&"a".repeat(42)));
        assert!(!validate(&"a".repeat(44)));
    }

    #[test]
    fn validate_rejette_les_caracteres_hors_charset() {
        // 43 caracteres mais avec un caractere interdit a la fin.
        let base = "a".repeat(42);
        for forbidden in ['+', '/', '='] {
            let token = format!("{base}{forbidden}");
            assert_eq!(token.len(), 43);
            assert!(!validate(&token), "doit rejeter {forbidden}");
        }
    }
}
