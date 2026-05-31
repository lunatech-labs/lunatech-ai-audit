//! Détection de la nature d'une saisie utilisateur (SIREN, SIRET ou nom).
//!
//! Fonction pure, sans aucun I/O ni appel réseau. On classe la saisie avant
//! tout appel API afin d'aiguiller le flux : identification directe pour un
//! identifiant, recherche par nom sinon.

/// Nature de la saisie utilisateur, déterminée sans aucun appel réseau.
///
/// La valeur portée par `Siren` et `Siret` est la forme normalisee (chiffres
/// uniquement, separateurs retires), prete a etre envoyee a l'API. La valeur
/// portee par `Name` est le terme de recherche tel quel (entree d'origine `trim()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryKind {
    /// Numero SIREN : 9 chiffres exactement, separateurs retires.
    Siren(String),
    /// Numero SIRET : 14 chiffres exactement, separateurs retires.
    Siret(String),
    /// Tout le reste : terme de recherche plein texte (entree d'origine trim).
    Name(String),
}

/// Classe une saisie utilisateur en SIREN, SIRET ou nom, sans aucun I/O.
///
/// On retire les separateurs courants (espaces, points, tirets) de la chaine
/// deja `trim()`, puis on teste si le reste est purement numerique en ASCII.
/// Un reste de 9 chiffres donne un SIREN, de 14 chiffres un SIRET. Tout le
/// reste (texte, numerique de longueur autre, nom contenant des chiffres,
/// chaine vide) donne un nom : on ne devine pas, on laisse l'utilisateur
/// desambiguiser.
///
/// # Exemples de classification
///
/// Une saisie de 9 chiffres donne un `Siren`, de 14 chiffres un `Siret`, et tout
/// le reste un `Name` : "552081317" et "552 081 317" donnent un `Siren`,
/// "Carrefour" donne un `Name`. Les separateurs (espaces, points, tirets) sont
/// toleres dans les identifiants. Les cas exacts sont couverts par les tests du
/// module (le crate etant un binaire seul, ces exemples ne sont pas des doctests).
pub fn classify(input: &str) -> QueryKind {
    let trimmed = input.trim();

    // Chemin courant (un nom) : des qu'un caractere n'est ni un chiffre ASCII ni
    // un separateur courant, c'est un nom. On sort sans allouer la chaine
    // normalisee, qui ne sert que pour les identifiants.
    let only_digits_or_separators = !trimmed.is_empty()
        && trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '.' | '-'));

    if only_digits_or_separators {
        // Reste purement numerique apres retrait des separateurs courants.
        let digits: String = trimmed
            .chars()
            .filter(|c| !matches!(c, ' ' | '.' | '-'))
            .collect();
        match digits.len() {
            9 => return QueryKind::Siren(digits),
            14 => return QueryKind::Siret(digits),
            // Numerique de longueur 10/11/12 etc., ou que des separateurs : on
            // retombe sur nom. Ni SIREN ni SIRET.
            _ => {}
        }
    }

    QueryKind::Name(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::{classify, QueryKind};

    #[test]
    fn classify_reconnait_un_siren() {
        assert_eq!(
            classify("552081317"),
            QueryKind::Siren("552081317".to_string())
        );
    }

    #[test]
    fn classify_reconnait_un_siret() {
        assert_eq!(
            classify("55208131700024"),
            QueryKind::Siret("55208131700024".to_string())
        );
    }

    #[test]
    fn classify_traite_un_nom_alpha_comme_nom() {
        assert_eq!(
            classify("Carrefour"),
            QueryKind::Name("Carrefour".to_string())
        );
    }

    #[test]
    fn classify_traite_un_nom_avec_chiffres_comme_nom() {
        // Contient des chiffres mais pas purement numerique.
        assert_eq!(
            classify("Web3 SAS"),
            QueryKind::Name("Web3 SAS".to_string())
        );
    }

    #[test]
    fn classify_nettoie_les_espaces_pour_un_siren() {
        assert_eq!(
            classify("123 456 789"),
            QueryKind::Siren("123456789".to_string())
        );
    }

    #[test]
    fn classify_nettoie_les_points_pour_un_siren() {
        assert_eq!(
            classify("552.081.317"),
            QueryKind::Siren("552081317".to_string())
        );
    }

    #[test]
    fn classify_dix_chiffres_donne_un_nom() {
        assert_eq!(
            classify("1234567890"),
            QueryKind::Name("1234567890".to_string())
        );
    }

    #[test]
    fn classify_douze_chiffres_donne_un_nom() {
        assert_eq!(
            classify("123456789012"),
            QueryKind::Name("123456789012".to_string())
        );
    }

    #[test]
    fn classify_chaine_vide_donne_un_nom() {
        assert_eq!(classify(""), QueryKind::Name(String::new()));
    }

    #[test]
    fn classify_espaces_seuls_donne_un_nom_apres_trim() {
        assert_eq!(classify("  "), QueryKind::Name(String::new()));
    }

    #[test]
    fn classify_normalise_la_valeur_portee() {
        // La valeur portee par Siren/Siret est bien sans separateurs.
        match classify("123-456-789") {
            QueryKind::Siren(s) => assert_eq!(s, "123456789"),
            other => panic!("attendu Siren, obtenu {other:?}"),
        }
        match classify("552 081 317 00024") {
            QueryKind::Siret(s) => assert_eq!(s, "55208131700024"),
            other => panic!("attendu Siret, obtenu {other:?}"),
        }
    }

    #[test]
    fn classify_chiffres_unicode_non_ascii_donne_un_nom() {
        // Chiffres arabes orientaux (U+0660 a U+0668) : 9 "chiffres" visuels mais
        // pas is_ascii_digit, donc on retombe sur Name et la valeur est preservee.
        let arabic = "\u{0665}\u{0665}\u{0662}\u{0660}\u{0668}\u{0661}\u{0663}\u{0661}\u{0667}";
        assert_eq!(classify(arabic), QueryKind::Name(arabic.to_string()));
    }

    #[test]
    fn classify_siren_avec_espaces_internes_et_bordure() {
        // Espaces de bordure retires par trim, espaces internes par le filtre.
        assert_eq!(
            classify(" 552 081 317 "),
            QueryKind::Siren("552081317".to_string())
        );
    }

    #[test]
    fn classify_siren_avec_tirets() {
        assert_eq!(
            classify("552-081-317"),
            QueryKind::Siren("552081317".to_string())
        );
    }

    #[test]
    fn classify_huit_chiffres_donne_un_nom() {
        // Juste sous la borne SIREN (9).
        assert_eq!(
            classify("12345678"),
            QueryKind::Name("12345678".to_string())
        );
    }

    #[test]
    fn classify_treize_chiffres_donne_un_nom() {
        // Juste sous la borne SIRET (14).
        assert_eq!(
            classify("1234567890123"),
            QueryKind::Name("1234567890123".to_string())
        );
    }

    #[test]
    fn classify_quinze_chiffres_donne_un_nom() {
        // Juste au-dessus de la borne SIRET (14).
        assert_eq!(
            classify("123456789012345"),
            QueryKind::Name("123456789012345".to_string())
        );
    }

    #[test]
    fn classify_chaine_numerique_avec_signe_plus_donne_un_nom() {
        // Le '+' n'est pas un separateur gere, donc le reste n'est pas purement
        // numerique : on retombe sur Name avec la valeur trim d'origine.
        assert_eq!(
            classify("+33123456789"),
            QueryKind::Name("+33123456789".to_string())
        );
    }

    #[test]
    fn classify_chaine_numerique_avec_symbole_arobase_donne_un_nom() {
        // '@' non retire, donc 9 chiffres + un symbole : pas purement numerique.
        assert_eq!(
            classify("552081317@"),
            QueryKind::Name("552081317@".to_string())
        );
    }

    #[test]
    fn classify_nom_avec_accents_preserve_la_valeur() {
        // Casse et accents preserves tels quels (entree trim).
        assert_eq!(
            classify("Crédit Agricole"),
            QueryKind::Name("Crédit Agricole".to_string())
        );
    }

    #[test]
    fn classify_siren_avec_points_normalise_sans_separateurs() {
        // Verification explicite de la normalisation : la valeur portee par Siren
        // ne contient plus aucun separateur.
        match classify("552.081.317") {
            QueryKind::Siren(s) => assert_eq!(s, "552081317"),
            other => panic!("attendu Siren, obtenu {other:?}"),
        }
    }

    #[test]
    fn classify_name_conserve_les_separateurs_de_l_entree() {
        // A l'inverse de Siren/Siret, la valeur d'un Name garde les separateurs
        // de l'entree d'origine (apres trim seulement).
        match classify("  Saint-Gobain Distribution  ") {
            QueryKind::Name(s) => assert_eq!(s, "Saint-Gobain Distribution"),
            other => panic!("attendu Name, obtenu {other:?}"),
        }
    }
}
