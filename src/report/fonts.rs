//! Polices embarquées dans le binaire et leur chargement en `Font` Typst.
//!
//! Deux familles sont figées dans le binaire via `include_bytes!` (aucun accès
//! disque, rendu déterministe) : Instrument Serif pour les titres et grands
//! chiffres serif (Regular 400) et DM Sans pour le corps (4 graisses Regular,
//! Medium, SemiBold, Bold), theme ivoire et bordeaux (voir
//! specs/08-refonte-theme-ivoire/plan.md, Decision 3 : polices).
//! Le parsing est mis en cache une seule fois dans un `OnceLock` au niveau
//! module (voir plan 01-pdf-report, sections "Implémentation du World" et
//! "Polices embarquées").

use std::sync::OnceLock;

use typst::foundations::Bytes;
use typst::text::Font;

use crate::error::AppError;

/// Instrument Serif Regular (400), titres de page et grands chiffres serif.
static INSTRUMENT_SERIF_REGULAR: &[u8] =
    include_bytes!("../../assets/fonts/InstrumentSerif-Regular.ttf");

/// DM Sans Regular (400), corps de texte.
static DM_SANS_REGULAR: &[u8] = include_bytes!("../../assets/fonts/DMSans-Regular.ttf");

/// DM Sans Medium (500), accents et mises en valeur légères.
static DM_SANS_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/DMSans-Medium.ttf");

/// DM Sans SemiBold (600), sous-titres.
static DM_SANS_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/DMSans-SemiBold.ttf");

/// DM Sans Bold (700), titres de corps et mises en valeur fortes.
static DM_SANS_BOLD: &[u8] = include_bytes!("../../assets/fonts/DMSans-Bold.ttf");

/// Couples (nom lisible, octets) des 5 polices embarquées : Instrument Serif
/// Regular (titres serif) et 4 graisses DM Sans (corps). Le nom sert
/// uniquement aux messages d'erreur FR.
const EMBEDDED: &[(&str, &[u8])] = &[
    ("Instrument Serif Regular", INSTRUMENT_SERIF_REGULAR),
    ("DM Sans Regular", DM_SANS_REGULAR),
    ("DM Sans Medium", DM_SANS_MEDIUM),
    ("DM Sans SemiBold", DM_SANS_SEMIBOLD),
    ("DM Sans Bold", DM_SANS_BOLD),
];

/// Cache des polices parsées. Le parsing TrueType est payé une seule fois.
static FONTS: OnceLock<Vec<Font>> = OnceLock::new();

/// Parse les 5 polices embarquées (1 Instrument Serif + 4 DM Sans) en `Font`
/// Typst.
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

/// Renvoie les polices embarquées (Instrument Serif + DM Sans) parsées et
/// mises en cache.
///
/// Le parsing n'a lieu qu'au premier appel. En cas d'asset corrompu, on
/// panique avec un message FR clair : c'est une defaillance d'initialisation
/// (les polices sont figees dans le binaire), seul cas ou un panic est tolere
/// par les conventions du projet. La voie sans panic reste `load_fonts`.
pub fn embedded_fonts() -> &'static [Font] {
    FONTS
        .get_or_init(|| load_fonts().expect("polices embarquees invalides, asset corrompu"))
        .as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_fonts_renvoie_au_moins_cinq_fontes() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert!(
            fonts.len() >= 5,
            "au moins cinq fontes attendues (1 Instrument Serif + 4 DM Sans), obtenu {}",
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
            fonts.len() >= 5,
            "au moins cinq fontes en cache attendues, obtenu {}",
            fonts.len()
        );
        // Deuxieme appel : doit reutiliser le meme cache sans repanic.
        assert_eq!(embedded_fonts().len(), fonts.len());
    }

    // On embarque exactement 5 faces (1 Instrument Serif + 4 DM Sans, theme
    // ivoire et bordeaux), chaque TTF etant mono-face (1 fichier = 1 Font). Si
    // ce nombre change, c'est un ajout ou un retrait de graisse a documenter,
    // pas un effet de bord silencieux.
    #[test]
    fn load_fonts_renvoie_exactement_cinq_fontes() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert_eq!(
            fonts.len(),
            5,
            "cinq faces attendues (1 Instrument Serif + 4 DM Sans), obtenu {}",
            fonts.len()
        );
    }

    // Chaque face parsee doit etre reellement exploitable par Typst : sa famille
    // typographique vaut soit "Instrument Serif" (titres) soit "DM Sans"
    // (corps), verifie via l'API typst 0.11 font.info().family. Une famille
    // vide ou inattendue signalerait un asset mal sous-ensemble ou la mauvaise
    // police.
    #[test]
    fn chaque_fonte_appartient_a_une_famille_connue() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        for font in &fonts {
            let family = &font.info().family;
            assert!(
                !family.is_empty(),
                "la famille de fonte ne doit pas etre vide"
            );
            assert!(
                family == "Instrument Serif" || family == "DM Sans",
                "famille attendue Instrument Serif ou DM Sans, obtenu {family}"
            );
        }
    }

    // Exactement deux familles sont embarquees : Instrument Serif (titres serif)
    // et DM Sans (corps). C'est le coeur du contraste typographique du theme
    // ivoire et bordeaux (corps sobre vs serif display).
    #[test]
    fn deux_familles_instrument_serif_et_dm_sans() {
        use std::collections::BTreeSet;
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        let familles: BTreeSet<String> = fonts.iter().map(|f| f.info().family.clone()).collect();
        assert_eq!(
            familles,
            BTreeSet::from(["DM Sans".to_string(), "Instrument Serif".to_string()]),
            "deux familles attendues : Instrument Serif et DM Sans, obtenu {familles:?}"
        );
    }

    // Au moins une face serif "Instrument Serif" doit etre presente : c'est
    // l'ajout central du theme ivoire (titres et grands chiffres serif).
    #[test]
    fn au_moins_une_face_instrument_serif() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert!(
            fonts.iter().any(|f| f.info().family == "Instrument Serif"),
            "au moins une face Instrument Serif attendue"
        );
    }

    // Les graisses sont celles prevues par le plan : DM Sans en Regular 400,
    // Medium 500, SemiBold 600, Bold 700 ; Instrument Serif en Regular 400. On
    // verifie chaque famille separement.
    #[test]
    fn graisses_par_famille_conformes_au_plan() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        let weights_de = |famille: &str| -> Vec<u16> {
            let mut w: Vec<u16> = fonts
                .iter()
                .filter(|f| f.info().family == famille)
                .map(|f| f.info().variant.weight.to_number())
                .collect();
            w.sort_unstable();
            w
        };
        assert_eq!(
            weights_de("DM Sans"),
            vec![400, 500, 600, 700],
            "les quatre graisses DM Sans Regular/Medium/SemiBold/Bold attendues"
        );
        assert_eq!(
            weights_de("Instrument Serif"),
            vec![400],
            "la graisse Instrument Serif Regular attendue"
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
