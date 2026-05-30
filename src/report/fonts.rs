//! Polices embarquées dans le binaire et leur chargement en `Font` Typst.
//!
//! Deux familles sont figées dans le binaire via `include_bytes!` (aucun accès
//! disque, rendu déterministe) : Inter pour le corps (4 graisses Regular,
//! Medium, SemiBold, Bold) et Playfair Display pour les titres et grands
//! chiffres serif (2 graisses SemiBold 600 et Bold 700, theme luxe V1.1, voir
//! specs/01-pdf-report/plan-v1.1-theme-luxe.md).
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

/// Inter Bold, titres de corps et mises en valeur fortes.
static INTER_BOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.ttf");

/// Playfair Display SemiBold (600), sous-titres serif du theme luxe.
static PLAYFAIR_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/PlayfairDisplay-SemiBold.ttf");

/// Playfair Display Bold (700), titres de page et grands chiffres serif.
static PLAYFAIR_BOLD: &[u8] = include_bytes!("../../assets/fonts/PlayfairDisplay-Bold.ttf");

/// Couples (nom lisible, octets) des 6 polices embarquées : 4 graisses Inter
/// (corps) et 2 graisses Playfair Display (titres serif). Le nom sert
/// uniquement aux messages d'erreur FR.
const EMBEDDED: &[(&str, &[u8])] = &[
    ("Inter Regular", INTER_REGULAR),
    ("Inter Medium", INTER_MEDIUM),
    ("Inter SemiBold", INTER_SEMIBOLD),
    ("Inter Bold", INTER_BOLD),
    ("Playfair Display SemiBold", PLAYFAIR_SEMIBOLD),
    ("Playfair Display Bold", PLAYFAIR_BOLD),
];

/// Cache des polices parsées. Le parsing TrueType est payé une seule fois.
static FONTS: OnceLock<Vec<Font>> = OnceLock::new();

/// Parse les 6 polices embarquées (4 Inter + 2 Playfair Display) en `Font`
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

/// Renvoie les polices embarquées (Inter + Playfair Display) parsées et mises
/// en cache.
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
    fn load_fonts_renvoie_au_moins_six_fontes() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert!(
            fonts.len() >= 6,
            "au moins six fontes attendues (4 Inter + 2 Playfair Display), obtenu {}",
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
            fonts.len() >= 6,
            "au moins six fontes en cache attendues, obtenu {}",
            fonts.len()
        );
        // Deuxieme appel : doit reutiliser le meme cache sans repanic.
        assert_eq!(embedded_fonts().len(), fonts.len());
    }

    // On embarque exactement 6 faces (4 Inter + 2 Playfair Display, theme luxe
    // V1.1), chaque TTF etant mono-face (1 fichier = 1 Font). Si ce nombre
    // change, c'est un ajout ou un retrait de graisse a documenter, pas un effet
    // de bord silencieux.
    #[test]
    fn load_fonts_renvoie_exactement_six_fontes() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert_eq!(
            fonts.len(),
            6,
            "six faces attendues (4 Inter + 2 Playfair Display), obtenu {}",
            fonts.len()
        );
    }

    // Chaque face parsee doit etre reellement exploitable par Typst : sa famille
    // typographique vaut soit "Inter" (corps) soit "Playfair Display" (titres),
    // verifie via l'API typst 0.11 font.info().family. Une famille vide ou
    // inattendue signalerait un asset mal sous-ensemble ou la mauvaise police.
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
                family == "Inter" || family == "Playfair Display",
                "famille attendue Inter ou Playfair Display, obtenu {family}"
            );
        }
    }

    // Exactement deux familles sont embarquees : Inter (corps) et Playfair
    // Display (titres serif). C'est le coeur du contraste typographique du theme
    // luxe (corps sobre vs serif display a fort contraste).
    #[test]
    fn deux_familles_inter_et_playfair() {
        use std::collections::BTreeSet;
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        let familles: BTreeSet<String> = fonts.iter().map(|f| f.info().family.clone()).collect();
        assert_eq!(
            familles,
            BTreeSet::from(["Inter".to_string(), "Playfair Display".to_string()]),
            "deux familles attendues : Inter et Playfair Display, obtenu {familles:?}"
        );
    }

    // Au moins une face serif "Playfair Display" doit etre presente : c'est
    // l'ajout central de la V1.1 (titres et grands chiffres serif).
    #[test]
    fn au_moins_une_face_playfair_display() {
        let fonts = load_fonts().expect("le chargement des polices doit reussir");
        assert!(
            fonts.iter().any(|f| f.info().family == "Playfair Display"),
            "au moins une face Playfair Display attendue"
        );
    }

    // Les graisses sont celles prevues par le plan : Inter en Regular 400,
    // Medium 500, SemiBold 600, Bold 700 ; Playfair Display en SemiBold 600 et
    // Bold 700. On verifie chaque famille separement pour ne pas confondre les
    // graisses partagees (600 et 700 existent dans les deux familles).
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
            weights_de("Inter"),
            vec![400, 500, 600, 700],
            "les quatre graisses Inter Regular/Medium/SemiBold/Bold attendues"
        );
        assert_eq!(
            weights_de("Playfair Display"),
            vec![600, 700],
            "les deux graisses Playfair SemiBold/Bold attendues"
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
