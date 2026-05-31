//! Extraction et anonymisation des verbatims.
//!
//! La 6e question du questionnaire invite est un champ libre court (160
//! caracteres, voir `questionnaire::FREE_TEXT_MAX_LEN`). On en extrait 3 a 6
//! citations pour le rapport etendu. Aucune donnee nominative n'est conservee :
//! un verbatim ne porte que le texte et le role declare du repondant. Comme
//! `extended_response` est deja dissociee de l'email et du token (dissociation
//! RGPD, voir la migration 0005), l'extraction ne peut structurellement pas
//! exposer l'identite du repondant.
//!
//! Nettoyage defensif (pas de NLP, hors scope V3) :
//! - trim des espaces de bord,
//! - bornage a 160 caracteres (filet, la contrainte de saisie l'impose deja),
//! - exclusion des chaines vides apres trim,
//! - neutralisation des em dash, en dash et emoji residuels (regle d'entreprise
//!   Lunatech : aucun em dash ni emoji en sortie utilisateur).
//!
//! Selection : si plus de 6 citations non vides, on retient les 6 PLUS LONGUES.
//! Regle simple et documentee : un verbatim plus long porte en general un signal
//! plus exploitable qu'une reponse laconique. A egalite de longueur, l'ordre de
//! soumission tranche (tri stable), donc le resultat est deterministe.
//!
//! Fonction pure `extract_verbatims(&[ExtendedResponse]) -> Vec<Verbatim>`,
//! testable sans base. Voir `specs/02-multi-respondent/plan.md`, sous-module
//! `extended::verbatim`.

use crate::extended::invitation::Role;
use crate::extended::questionnaire::FREE_TEXT_MAX_LEN;
use crate::extended::response::ExtendedResponse;

/// Nombre maximum de verbatims publies dans le rapport etendu.
pub const MAX_VERBATIMS: usize = 6;

/// Une citation anonymisee, rattachee au seul role declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verbatim {
    /// Role declare du repondant. `Some` toujours en pratique (toute reponse
    /// porte un role), `Option` par prudence pour un usage futur.
    pub role: Option<Role>,
    /// Texte nettoye et anonyme du verbatim.
    pub text: String,
}

/// Extrait jusqu'a `MAX_VERBATIMS` verbatims des champs libres des reponses.
///
/// Fonction pure. Les champs vides ou blancs sont ignores. Les textes sont
/// nettoyes (trim, bornage 160 caracteres, neutralisation des em dash, en dash
/// et emoji). Si plus de 6 verbatims valides existent, on garde les 6 plus
/// longs (tri stable, donc deterministe).
pub fn extract_verbatims(responses: &[ExtendedResponse]) -> Vec<Verbatim> {
    let mut verbatims: Vec<Verbatim> = responses
        .iter()
        .filter_map(|r| {
            let raw = r.free_text.as_deref()?;
            let text = sanitize(raw);
            if text.is_empty() {
                None
            } else {
                Some(Verbatim {
                    role: Some(r.role),
                    text,
                })
            }
        })
        .collect();

    // Plus de 6 : on retient les plus longs. sort_by est stable, donc a
    // longueur egale l'ordre de soumission est preserve (deterministe).
    if verbatims.len() > MAX_VERBATIMS {
        verbatims.sort_by(|a, b| b.text.chars().count().cmp(&a.text.chars().count()));
        verbatims.truncate(MAX_VERBATIMS);
    }

    verbatims
}

/// Nettoie un champ libre : trim, bornage, neutralisation des caracteres
/// interdits.
///
/// Em dash (U+2014) et en dash (U+2013) sont remplaces par un trait d'union
/// simple ; les emoji sont retires. Le texte est borne a `FREE_TEXT_MAX_LEN`
/// caracteres (compte en `char`, pas en octets, pour ne pas couper un caractere
/// multi-octet). Renvoie une chaine vide si rien d'exploitable ne subsiste.
fn sanitize(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter_map(|c| match c {
            '\u{2014}' | '\u{2013}' => Some('-'),
            c if est_emoji(c) => None,
            c => Some(c),
        })
        .take(FREE_TEXT_MAX_LEN)
        .collect();
    cleaned.trim().to_string()
}

/// Indique si un caractere est un emoji a retirer de la sortie utilisateur.
///
/// Plages Unicode usuelles des emoji (symboles, pictogrammes, drapeaux,
/// transports, dingbats supplementaires). Volontairement large mais limite aux
/// blocs emoji : la ponctuation et les lettres accentuees restent autorisees.
/// Aligne sur le canary du rapport (`report::canary`).
fn est_emoji(c: char) -> bool {
    matches!(c as u32,
        0x1F300..=0x1FAFF // symboles et pictogrammes, supplementaires
        | 0x2600..=0x27BF // symboles divers et dingbats
        | 0x1F000..=0x1F0FF // tuiles, dominos
        | 0xFE00..=0xFE0F // selecteurs de variation
        | 0x1F1E6..=0x1F1FF // indicateurs regionaux (drapeaux)
        | 0x2B00..=0x2BFF // fleches et symboles supplementaires
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;

    fn reponse(role: Role, free_text: Option<&str>) -> ExtendedResponse {
        ExtendedResponse {
            id: "r".to_string(),
            campaign_id: "c".to_string(),
            role,
            answers: json!({}),
            free_text: free_text.map(str::to_string),
            submitted_at: Utc::now(),
        }
    }

    #[test]
    fn extraction_ignore_les_champs_vides_ou_absents() {
        let responses = vec![
            reponse(Role::Decideur, Some("trop lent a decider")),
            reponse(Role::Manager, None),
            reponse(Role::Technique, Some("   ")), // blancs seulement
            reponse(Role::Operationnel, Some("")),
        ];
        let v = extract_verbatims(&responses);
        assert_eq!(v.len(), 1, "un seul champ libre exploitable");
        assert_eq!(v[0].role, Some(Role::Decideur));
        assert_eq!(v[0].text, "trop lent a decider");
    }

    #[test]
    fn extraction_bornee_a_six() {
        // Huit champs libres non vides, de longueurs croissantes.
        let textes: Vec<String> = (1..=8).map(|i| "x".repeat(i)).collect();
        let responses: Vec<ExtendedResponse> = textes
            .iter()
            .map(|t| reponse(Role::Manager, Some(t)))
            .collect();
        let v = extract_verbatims(&responses);
        assert_eq!(v.len(), MAX_VERBATIMS, "borne a 6 verbatims");
        // Les 6 plus longs : longueurs 8,7,6,5,4,3 ; les 2 plus courts exclus.
        let lens: Vec<usize> = v.iter().map(|x| x.text.chars().count()).collect();
        assert_eq!(lens, vec![8, 7, 6, 5, 4, 3]);
    }

    #[test]
    fn em_dash_en_dash_et_emoji_neutralises() {
        let responses = vec![reponse(
            Role::Decideur,
            Some("strategie\u{2014}floue\u{2013}vraiment \u{1F525} et \u{2705} bof"),
        )];
        let v = extract_verbatims(&responses);
        assert_eq!(v.len(), 1);
        let t = &v[0].text;
        assert!(!t.contains('\u{2014}'), "aucun em dash en sortie");
        assert!(!t.contains('\u{2013}'), "aucun en dash en sortie");
        // Les em/en dash deviennent des traits d'union simples.
        assert!(t.contains("strategie-floue-vraiment"));
        // Aucun emoji ne subsiste.
        for c in t.chars() {
            assert!(!est_emoji(c), "emoji residuel : {c:?}");
        }
    }

    #[test]
    fn texte_borne_a_160_caracteres() {
        let long = "a".repeat(300);
        let responses = vec![reponse(Role::Technique, Some(&long))];
        let v = extract_verbatims(&responses);
        assert_eq!(v.len(), 1);
        assert_eq!(
            v[0].text.chars().count(),
            FREE_TEXT_MAX_LEN,
            "le texte doit etre borne a 160 caracteres"
        );
    }

    #[test]
    fn extraction_deterministe() {
        let responses = vec![
            reponse(Role::Decideur, Some("aaa")),
            reponse(Role::Manager, Some("bbbb")),
            reponse(Role::Technique, Some("cc")),
        ];
        let a = extract_verbatims(&responses);
        let b = extract_verbatims(&responses);
        assert_eq!(a, b, "meme entree, meme sortie");
    }

    #[test]
    fn role_conserve_aucune_autre_donnee() {
        // Le verbatim ne porte que role + texte (anonyme par construction).
        let responses = vec![reponse(Role::Operationnel, Some("ca avance doucement"))];
        let v = extract_verbatims(&responses);
        assert_eq!(v[0].role, Some(Role::Operationnel));
        assert_eq!(v[0].text, "ca avance doucement");
    }

    #[test]
    fn extraction_entre_trois_et_six_sur_jeu_realiste() {
        let responses = vec![
            reponse(Role::Decideur, Some("budget incertain")),
            reponse(Role::Manager, Some("manque de temps")),
            reponse(Role::Technique, Some("pas de donnees propres")),
            reponse(Role::Operationnel, None),
        ];
        let v = extract_verbatims(&responses);
        assert!(
            (3..=6).contains(&v.len()),
            "entre 3 et 6 verbatims attendus, obtenu {}",
            v.len()
        );
    }
}
