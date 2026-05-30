//! Polices Inter embarquées dans le binaire et leur chargement en `Font` Typst.
//!
//! Les 4 graisses (Regular, Medium, SemiBold, Bold) sont figées dans le
//! binaire via `include_bytes!` : aucun accès disque, rendu déterministe.
//! Le parsing est mis en cache une seule fois dans un `OnceLock` au niveau
//! module (voir plan 01-pdf-report, sections "Implémentation du World" et
//! "Polices embarquées").

use std::sync::OnceLock;

use typst::foundations::Bytes;
use typst::text::Font;

use crate::error::AppError;

/// Inter Regular, corps de texte.
static INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");

/// Inter Medium, accents et mises en valeur légères.
static INTER_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/Inter-Medium.ttf");

/// Inter SemiBold, sous-titres.
static INTER_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");

/// Inter Bold, titres.
static INTER_BOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.ttf");

/// Couples (nom lisible, octets) des 4 polices Inter embarquées.
/// Le nom sert uniquement aux messages d'erreur FR.
const EMBEDDED: &[(&str, &[u8])] = &[
    ("Inter Regular", INTER_REGULAR),
    ("Inter Medium", INTER_MEDIUM),
    ("Inter SemiBold", INTER_SEMIBOLD),
    ("Inter Bold", INTER_BOLD),
];

/// Cache des polices parsées. Le parsing TrueType est payé une seule fois.
static FONTS: OnceLock<Vec<Font>> = OnceLock::new();

/// Parse les 4 polices Inter embarquées en `Font` Typst.
///
/// Chaque fichier est un TTF mono-face, on lit donc l'index 0. Un échec de
/// parsing (asset corrompu) remonte en `AppError::Pdf` avec un message FR
/// identifiant la police fautive. Voie sans panic utilisée par le World et
/// les tests.
pub fn load_fonts() -> Result<Vec<Font>, AppError> {
    let mut fonts = Vec::with_capacity(EMBEDDED.len());
    for (name, raw) in EMBEDDED {
        // Bytes::from copie les octets statiques dans le conteneur Typst.
        let bytes = Bytes::from(*raw);
        let font = Font::new(bytes, 0)
            .ok_or_else(|| AppError::Pdf(format!("police embarquee illisible : {name}")))?;
        fonts.push(font);
    }
    Ok(fonts)
}

/// Renvoie les polices Inter parsées et mises en cache.
///
/// Le parsing n'a lieu qu'au premier appel. En cas d'asset corrompu, on
/// panique avec un message FR clair : c'est une defaillance d'initialisation
/// (les polices sont figees dans le binaire), seul cas ou un panic est tolere
/// par les conventions du projet. La voie sans panic reste `load_fonts`.
pub fn embedded_fonts() -> &'static [Font] {
    FONTS
        .get_or_init(|| load_fonts().expect("polices Inter embarquees invalides, asset corrompu"))
        .as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_fonts_renvoie_au_moins_quatre_fontes() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert!(
            fonts.len() >= 4,
            "au moins quatre fontes attendues, obtenu {}",
            fonts.len()
        );
    }

    #[test]
    fn polices_embarquees_non_vides() {
        for (name, raw) in EMBEDDED {
            assert!(!raw.is_empty(), "la police {name} ne doit pas etre vide");
        }
    }

    #[test]
    fn total_embarque_sous_deux_mega_octets() {
        let total: usize = EMBEDDED.iter().map(|(_, raw)| raw.len()).sum();
        assert!(
            total < 2 * 1024 * 1024,
            "le total des polices doit rester sous 2 Mo, obtenu {total} octets"
        );
    }

    #[test]
    fn embedded_fonts_exerce_le_cache() {
        let fonts = embedded_fonts();
        assert!(
            fonts.len() >= 4,
            "au moins quatre fontes en cache attendues, obtenu {}",
            fonts.len()
        );
        // Deuxieme appel : doit reutiliser le meme cache sans repanic.
        assert_eq!(embedded_fonts().len(), fonts.len());
    }

    // On embarque exactement les 4 graisses Inter, chaque TTF etant mono-face
    // (1 fichier = 1 Font). Le critere d'acceptation parle d'"au moins 4", mais
    // la realite de l'asset est figee a 4 : si ce nombre change, c'est un ajout
    // ou un retrait de graisse a documenter, pas un effet de bord silencieux.
    #[test]
    fn load_fonts_renvoie_exactement_quatre_fontes() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert_eq!(
            fonts.len(),
            4,
            "quatre graisses Inter attendues, obtenu {}",
            fonts.len()
        );
    }

    // Chaque face parsee doit etre reellement exploitable par Typst : la famille
    // typographique vaut "Inter" (verifie via l'API typst 0.11 font.info().family).
    // Une famille vide ou differente signalerait un asset mal sous-ensemble ou la
    // mauvaise police embarquee.
    #[test]
    fn chaque_fonte_appartient_a_la_famille_inter() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        for font in &fonts {
            let family = &font.info().family;
            assert!(
                !family.is_empty(),
                "la famille de fonte ne doit pas etre vide"
            );
            assert_eq!(
                family, "Inter",
                "famille attendue Inter, obtenu {family}"
            );
        }
    }

    // Les 4 faces correspondent aux 4 graisses distinctes prevues par le plan
    // (Regular 400, Medium 500, SemiBold 600, Bold 700). On verifie qu'aucune
    // graisse n'est dupliquee : sinon la hierarchie typographique du PDF serait
    // cassee (deux fichiers identiques embarques par erreur, par exemple).
    #[test]
    fn les_quatre_graisses_sont_distinctes() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        let mut weights: Vec<u16> = fonts
            .iter()
            .map(|font| font.info().variant.weight.to_number())
            .collect();
        weights.sort_unstable();
        assert_eq!(
            weights,
            vec![400, 500, 600, 700],
            "les quatre graisses Regular/Medium/SemiBold/Bold attendues, obtenu {weights:?}"
        );
    }

    // Le plan exclut explicitement les variantes italiques (non utilisees, pour
    // rester leger). On garantit que seules des faces droites sont embarquees.
    #[test]
    fn aucune_fonte_italique_embarquee() {
        use typst::text::FontStyle;
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        for font in &fonts {
            assert_eq!(
                font.info().variant.style,
                FontStyle::Normal,
                "seules les variantes droites doivent etre embarquees"
            );
        }
    }

    // Le cache OnceLock doit renvoyer la meme tranche memoire a chaque appel, pas
    // un reparsing. On compare l'identite des pointeurs de slice, ce qui prouve
    // que le parsing n'a lieu qu'une fois.
    #[test]
    fn embedded_fonts_renvoie_la_meme_tranche() {
        let premier = embedded_fonts();
        let second = embedded_fonts();
        assert!(
            std::ptr::eq(premier, second),
            "les deux appels doivent pointer vers la meme tranche mise en cache"
        );
    }
}
