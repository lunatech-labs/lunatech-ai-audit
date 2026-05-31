//! Génération de graphiques SVG pour le rapport PDF.
//!
//! Deux graphiques sont produits, en mémoire (pas de fichier), de façon pure et
//! déterministe : un radar des 6 dimensions Cisco AI Readiness Index et des
//! barres horizontales comparant le score client à la médiane sectorielle.
//!
//! Les couleurs viennent du thème Lunatech (`ChartTheme`), jamais codées en dur.
//! La famille de police des SVG est imposée à "DM Sans" (police de corps du
//! theme ivoire et bordeaux, reellement embarquee) pour rester cohérent avec le
//! PDF final.

use plotters::backend::SVGBackend;
use plotters::prelude::*;
use plotters::style::RGBColor;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::i18n::DimensionStrings;
use crate::models::DimensionScores;

/// Famille de police imposée dans les SVG (cohérence avec le PDF Typst).
///
/// DM Sans est la police de corps du theme ivoire et bordeaux et est reellement
/// embarquee dans le FontBook (voir `fonts.rs`). Les libelles des SVG, rendus
/// par Typst contre ce FontBook, doivent donc cibler une face presente : Inter
/// n'est plus embarque et tomberait sur une police de repli.
const FONT_FAMILY: &str = "DM Sans";

/// Libellés des 6 dimensions du Cisco AI Readiness Index, dans l'ordre de dessin
/// (Stratégie, Données, Infrastructure, Talents, Gouvernance, Culture).
///
/// Construits une fois depuis le catalogue de la locale du rendu via
/// [`DimensionLabels::from_catalog`], puis lus dans la boucle de dessin sans
/// aucun lookup runtime. Les references empruntent au `Strings` global (statique
/// au demarrage), d'ou la borne de vie `'a`.
#[derive(Debug, Clone, Copy)]
pub struct DimensionLabels<'a> {
    /// Les 6 libellés dans l'ordre canonique (Stratégie ... Culture).
    ordered: [&'a str; 6],
}

impl<'a> DimensionLabels<'a> {
    /// Construit les libellés des axes depuis la section `report.dimensions` du
    /// catalogue de la locale courante. L'ordre suit l'ordre canonique Cisco.
    pub fn from_catalog(dims: &'a DimensionStrings) -> Self {
        Self {
            ordered: [
                dims.strategy.as_str(),
                dims.data.as_str(),
                dims.infrastructure.as_str(),
                dims.talent.as_str(),
                dims.governance.as_str(),
                dims.culture.as_str(),
            ],
        }
    }

    /// Les 6 libellés dans l'ordre canonique Cisco (Stratégie ... Culture).
    ///
    /// Expose le tableau interne pour les graphiques tiers qui partagent l'ordre
    /// canonique des dimensions (ex. la carte de chaleur de `extended_charts`).
    pub fn ordered(&self) -> [&'a str; 6] {
        self.ordered
    }
}

// Le PDF utilise desormais ChartTheme::light_paper() par defaut (theme ivoire
// et bordeaux, spec 08). Les chemins sombres (ChartTheme::dark et ses constantes
// encre/or) et le chemin pilotable par la marque (ChartTheme::from_config et ses
// constantes blanches) ne sont plus actifs en production : ils restent derriere
// #[allow(dead_code)], references par leurs tests, prets a l'emploi.

/// Couleur de grille et de texte neutre (gris), utilisée pour le fond clair du
/// radar et la barre médiane quand aucune couleur secondaire n'est plus
/// pertinente (mode clair, variante ivoire).
#[allow(dead_code)]
const GRID_COLOR: RGBColor = RGBColor(150, 150, 150);

/// Couleur de texte des libellés en mode clair (gris foncé lisible).
#[allow(dead_code)]
const TEXT_COLOR: RGBColor = RGBColor(60, 60, 60);

/// Fond blanc opaque du mode clair (variante ivoire).
#[allow(dead_code)]
const WHITE_BACKGROUND: RGBColor = RGBColor(255, 255, 255);

/// Fond encre du theme luxe sombre (design system #0E0F13). Pose sur la page
/// encre du PDF, le SVG se fond dans la page sans dalle blanche.
const INK_BACKGROUND: RGBColor = RGBColor(0x0E, 0x0F, 0x13);

/// Or du design system (#C9A961) : profil radar et barre client sur fond sombre.
/// Accent premium, jamais en aplat large (voir DESIGN_SYSTEM.md).
const GOLD: RGBColor = RGBColor(0xC9, 0xA9, 0x61);

/// Grille et axes du mode sombre : clair desature derive du texte clair, pose
/// en faible opacite via `.mix(0.5)` dans le rendu (discret sur l'encre).
const GRID_COLOR_DARK: RGBColor = RGBColor(0xA9, 0xAB, 0xA3);

/// Texte clair du design system (#F4F4EF) pour les libellés sur fond encre.
const TEXT_COLOR_DARK: RGBColor = RGBColor(0xF4, 0xF4, 0xEF);

/// Médiane sectorielle en gris clair desature sur fond sombre : neutre, lisible,
/// sans confusion avec l'alerte jaune ni avec le profil or.
const MEDIAN_COLOR_DARK: RGBColor = RGBColor(0x8C, 0x8E, 0x88);

// --- Palette claire ivoire et bordeaux (theme par defaut, spec 08) ---
// Source de verite : specs/00-foundations/DESIGN_SYSTEM.md, miroir des constantes
// sombres ci-dessus. Branchee dans le handler du rapport par T-08-10.

/// Fond papier ivoire du design system (#F4EEE4). Fond par defaut des SVG, en
/// coherence avec la page papier du PDF clair.
const PAPER_BACKGROUND: RGBColor = RGBColor(0xF4, 0xEE, 0xE4);

/// Bordeaux signature du design system (#7A2436) : profil radar et barre client
/// sur fond clair. Accent maitrise, jamais en aplat criard (voir DESIGN_SYSTEM.md).
const BORDEAUX: RGBColor = RGBColor(0x7A, 0x24, 0x36);

/// Grille et axes sur fond clair : hairline #D6CABB, pose en faible opacite via
/// `.mix(0.5)` dans le rendu (filet discret sur le papier).
const GRID_COLOR_PAPER: RGBColor = RGBColor(0xD6, 0xCA, 0xBB);

/// Encre du design system (#1E1815) pour les libellés sur fond papier.
const TEXT_COLOR_PAPER: RGBColor = RGBColor(0x1E, 0x18, 0x15);

/// Médiane sectorielle en gris legende du design system (#8C7E73) : neutre et
/// lisible sur papier, sans confusion avec le profil bordeaux.
const MEDIAN_COLOR_PAPER: RGBColor = RGBColor(0x8C, 0x7E, 0x73);

/// Thème graphique portant les couleurs des SVG (mode clair de marque ou mode
/// sombre du design system).
///
/// Construit depuis `AppConfig` via [`ChartTheme::from_config`] (mode clair
/// pilotable) ou via [`ChartTheme::dark`] (theme luxe sombre, palette du design
/// system). Les couleurs sont converties une fois en `RGBColor` pour être
/// réutilisées par les fonctions de dessin sans reparser le hexadécimal.
#[derive(Debug, Clone)]
pub struct ChartTheme {
    /// Couleur primaire (barres et polygone client).
    pub primary: RGBColor,
    /// Couleur secondaire (barre de la médiane sectorielle).
    pub secondary: RGBColor,
    /// Couleur de grille et d'axes.
    pub grid: RGBColor,
    /// Couleur de texte des libellés.
    pub text: RGBColor,
    /// Couleur de fond du SVG (blanc en mode clair, encre en mode sombre).
    pub background: RGBColor,
}

impl ChartTheme {
    /// Construit le thème clair à partir de la configuration applicative.
    ///
    /// Parse `company_primary_color` et `company_secondary_color` (format
    /// `#RRGGBB`). Un hexadécimal invalide remonte une [`AppError::Chart`] avec un
    /// message en français, sans panic ni `unwrap`. Fond blanc opaque : variante
    /// claire pilotable par la marque.
    ///
    /// Non active aujourd'hui : le PDF utilise [`ChartTheme::light_paper`].
    #[allow(dead_code)]
    pub fn from_config(config: &AppConfig) -> Result<ChartTheme, AppError> {
        Ok(ChartTheme {
            primary: parse_hex_color(&config.company_primary_color)?,
            secondary: parse_hex_color(&config.company_secondary_color)?,
            grid: GRID_COLOR,
            text: TEXT_COLOR,
            background: WHITE_BACKGROUND,
        })
    }

    /// Construit le thème clair "Editorial ivoire et bordeaux" (theme par defaut
    /// de la spec 08).
    ///
    /// Palette claire imposée par le design system, lisible sur fond papier : fond
    /// papier #F4EEE4, grille et axes en hairline #D6CABB discret, libellés en
    /// encre #1E1815, profil radar et barre client en bordeaux #7A2436, médiane
    /// sectorielle en gris legende #8C7E73 (neutre). Constructeur pur et
    /// déterministe, sans configuration.
    pub fn light_paper() -> ChartTheme {
        ChartTheme {
            primary: BORDEAUX,
            secondary: MEDIAN_COLOR_PAPER,
            grid: GRID_COLOR_PAPER,
            text: TEXT_COLOR_PAPER,
            background: PAPER_BACKGROUND,
        }
    }

    /// Construit le thème sombre du theme luxe "Editorial sombre et or".
    ///
    /// Couleurs imposées par le design system, lisibles sur fond encre : fond
    /// encre #0E0F13, grille claire discrète, texte clair #F4F4EF, profil radar
    /// et barre client en or #C9A961, médiane sectorielle en gris clair desature
    /// (neutre). Constructeur pur et déterministe, sans configuration.
    ///
    /// Conserve pour d'eventuels blocs sombres du PDF portant un graphique ; le
    /// chemin de production utilise désormais [`ChartTheme::light_paper`]. Reste
    /// référencé par ses tests.
    #[allow(dead_code)]
    pub fn dark() -> ChartTheme {
        ChartTheme {
            primary: GOLD,
            secondary: MEDIAN_COLOR_DARK,
            grid: GRID_COLOR_DARK,
            text: TEXT_COLOR_DARK,
            background: INK_BACKGROUND,
        }
    }
}

/// Parse une couleur hexadécimale `#RRGGBB` (le `#` initial est optionnel) en
/// `RGBColor`. Exactement 6 chiffres hexadécimaux sont attendus.
///
/// Utilisé par [`ChartTheme::from_config`] (chemin mode clair conserve pour la
/// variante ivoire du plan v1.1, non active aujourd'hui).
#[allow(dead_code)]
fn parse_hex_color(hex: &str) -> Result<RGBColor, AppError> {
    let cleaned = hex.strip_prefix('#').unwrap_or(hex);

    if cleaned.len() != 6 || !cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Chart(format!(
            "couleur hexadécimale invalide : {hex}, format attendu #RRGGBB"
        )));
    }

    let parse_channel = |start: usize| -> Result<u8, AppError> {
        u8::from_str_radix(&cleaned[start..start + 2], 16)
            .map_err(|e| AppError::Chart(format!("couleur hexadécimale invalide : {hex} ({e})")))
    };

    let r = parse_channel(0)?;
    let g = parse_channel(2)?;
    let b = parse_channel(4)?;

    Ok(RGBColor(r, g, b))
}

/// Retourne les 6 scores dans l'ordre des dimensions Cisco, bornés à [0, 100].
fn ordered_scores(scores: &DimensionScores) -> [f32; 6] {
    [
        scores.strategy,
        scores.data,
        scores.infrastructure,
        scores.talent,
        scores.governance,
        scores.culture,
    ]
    .map(|v| v.clamp(0.0, 100.0))
}

/// Dessine le radar des 6 dimensions Cisco AI Readiness Index (scores client).
///
/// Le radar n'est pas un type natif de plotters : il est tracé manuellement. Les 6
/// axes sont répartis tous les 60 degrés, la grille de fond aux niveaux 25, 50, 75
/// et 100, et le polygone des scores client est rempli en couleur primaire. Les
/// libellés FR sont placés à l'extérieur de chaque axe.
///
/// Le SVG est écrit dans un `String` en mémoire (pas de fichier). La fonction est
/// pure et déterministe : même entrée, même sortie octet pour octet.
///
/// Les 6 libellés d'axe sont fournis par `labels`, construits depuis le catalogue
/// de la locale du rendu (FR par defaut). Aucun lookup runtime dans la boucle.
pub fn radar_svg(
    scores: &DimensionScores,
    theme: &ChartTheme,
    labels: &DimensionLabels,
) -> Result<String, AppError> {
    const WIDTH: u32 = 480;
    const HEIGHT: u32 = 480;
    let cx = WIDTH as f64 / 2.0;
    let cy = HEIGHT as f64 / 2.0;
    let radius = 150.0_f64;

    let values = ordered_scores(scores);

    // Angles des 6 axes : on part du haut (-90 degrés) et on tourne dans le sens
    // horaire, un axe tous les 60 degrés.
    let angle_for = |i: usize| -> f64 {
        let step = std::f64::consts::TAU / 6.0;
        -std::f64::consts::FRAC_PI_2 + step * i as f64
    };

    let point_at = |i: usize, ratio: f64| -> (i32, i32) {
        let a = angle_for(i);
        let x = cx + radius * ratio * a.cos();
        let y = cy + radius * ratio * a.sin();
        (x.round() as i32, y.round() as i32)
    };

    let mut buffer = String::new();
    {
        let backend = SVGBackend::with_string(&mut buffer, (WIDTH, HEIGHT));
        let area = backend.into_drawing_area();
        area.fill(&theme.background)
            .map_err(|e| AppError::Chart(format!("échec du remplissage du fond : {e}")))?;

        // Grille de fond : un hexagone par niveau 25 / 50 / 75 / 100.
        for level in [25u32, 50, 75, 100] {
            let ratio = level as f64 / 100.0;
            let ring: Vec<(i32, i32)> = (0..=6).map(|i| point_at(i % 6, ratio)).collect();
            area.draw(&PathElement::new(ring, theme.grid.mix(0.5)))
                .map_err(|e| AppError::Chart(format!("échec du tracé de la grille : {e}")))?;
        }

        // Axes radiaux du centre vers chaque sommet.
        for i in 0..6 {
            let outer = point_at(i, 1.0);
            area.draw(&PathElement::new(
                vec![(cx.round() as i32, cy.round() as i32), outer],
                theme.grid.mix(0.5),
            ))
            .map_err(|e| AppError::Chart(format!("échec du tracé d'un axe : {e}")))?;
        }

        // Polygone des scores client, fermé, en couleur primaire.
        let mut polygon: Vec<(i32, i32)> = (0..6)
            .map(|i| point_at(i, values[i] as f64 / 100.0))
            .collect();
        if let Some(&first) = polygon.first() {
            polygon.push(first);
        }
        area.draw(&Polygon::new(
            polygon.clone(),
            theme.primary.mix(0.25).filled(),
        ))
        .map_err(|e| AppError::Chart(format!("échec du remplissage du polygone : {e}")))?;
        area.draw(&PathElement::new(polygon, theme.primary.stroke_width(2)))
            .map_err(|e| AppError::Chart(format!("échec du contour du polygone : {e}")))?;

        // Sommets du polygone.
        for i in 0..6 {
            let p = point_at(i, values[i] as f64 / 100.0);
            area.draw(&Circle::new(p, 3, theme.primary.filled()))
                .map_err(|e| AppError::Chart(format!("échec d'un sommet : {e}")))?;
        }

        // Libellés (locale du rendu) à l'extérieur de chaque axe.
        let label_style = (FONT_FAMILY, 14).into_font().color(&theme.text);
        for i in 0..6 {
            let (lx, ly) = point_at(i, 1.18);
            // Ancrage horizontal selon la position de l'axe pour éviter le débord.
            let a = angle_for(i);
            let anchor = if a.cos().abs() < 0.2 {
                plotters::style::text_anchor::HPos::Center
            } else if a.cos() > 0.0 {
                plotters::style::text_anchor::HPos::Left
            } else {
                plotters::style::text_anchor::HPos::Right
            };
            let style = label_style
                .clone()
                .pos(plotters::style::text_anchor::Pos::new(
                    anchor,
                    plotters::style::text_anchor::VPos::Center,
                ));
            area.draw_text(labels.ordered[i], &style, (lx, ly))
                .map_err(|e| AppError::Chart(format!("échec d'un libellé : {e}")))?;
        }

        area.present()
            .map_err(|e| AppError::Chart(format!("échec de la finalisation du SVG : {e}")))?;
    }

    Ok(buffer)
}

/// Dessine les barres horizontales comparant le score client à la médiane
/// sectorielle (p50) pour chacune des 6 dimensions.
///
/// Chaque dimension a une paire de barres : le client en couleur primaire, la
/// médiane en couleur secondaire. Quand `medians` est `None` (benchmark absent,
/// dégradation gracieuse), seules les barres client sont dessinées, sans planter.
///
/// Le SVG est écrit dans un `String` en mémoire. La fonction est pure et
/// déterministe.
///
/// Les 6 libellés de ligne sont fournis par `labels`, construits depuis le
/// catalogue de la locale du rendu (FR par defaut). Aucun lookup runtime.
pub fn comparison_bars_svg(
    scores: &DimensionScores,
    medians: Option<&DimensionScores>,
    theme: &ChartTheme,
    labels: &DimensionLabels,
) -> Result<String, AppError> {
    const WIDTH: u32 = 520;
    const HEIGHT: u32 = 360;
    const MARGIN_LEFT: i32 = 130;
    const MARGIN_RIGHT: i32 = 30;
    const MARGIN_TOP: i32 = 20;
    const MARGIN_BOTTOM: i32 = 20;

    let client = ordered_scores(scores);
    let median = medians.map(ordered_scores);

    let plot_width = (WIDTH as i32 - MARGIN_LEFT - MARGIN_RIGHT) as f64;
    let row_height = (HEIGHT as i32 - MARGIN_TOP - MARGIN_BOTTOM) / 6;
    // Hauteur d'une barre : si médiane présente, deux barres par ligne.
    let bar_height = if median.is_some() {
        (row_height as f64 * 0.32) as i32
    } else {
        (row_height as f64 * 0.5) as i32
    };

    let x_for = |value: f32| -> i32 { MARGIN_LEFT + (plot_width * value as f64 / 100.0) as i32 };

    let mut buffer = String::new();
    {
        let backend = SVGBackend::with_string(&mut buffer, (WIDTH, HEIGHT));
        let area = backend.into_drawing_area();
        area.fill(&theme.background)
            .map_err(|e| AppError::Chart(format!("échec du remplissage du fond : {e}")))?;

        let label_style = (FONT_FAMILY, 13).into_font().color(&theme.text);
        let axis_style = theme.grid.mix(0.5);

        // Ligne de base de l'axe vertical (à 0).
        area.draw(&PathElement::new(
            vec![
                (MARGIN_LEFT, MARGIN_TOP),
                (MARGIN_LEFT, HEIGHT as i32 - MARGIN_BOTTOM),
            ],
            axis_style,
        ))
        .map_err(|e| AppError::Chart(format!("échec de l'axe vertical : {e}")))?;

        for i in 0..6 {
            let row_top = MARGIN_TOP + row_height * i as i32;
            let row_center = row_top + row_height / 2;

            // Libellé de la dimension (locale du rendu), à gauche.
            let style = label_style
                .clone()
                .pos(plotters::style::text_anchor::Pos::new(
                    plotters::style::text_anchor::HPos::Left,
                    plotters::style::text_anchor::VPos::Center,
                ));
            area.draw_text(labels.ordered[i], &style, (8, row_center))
                .map_err(|e| AppError::Chart(format!("échec d'un libellé : {e}")))?;

            match median {
                Some(med) => {
                    // Barre client au-dessus, barre médiane en dessous.
                    let gap = 2;
                    let client_top = row_center - bar_height - gap / 2;
                    let median_top = row_center + gap / 2;

                    area.draw(&Rectangle::new(
                        [
                            (MARGIN_LEFT, client_top),
                            (x_for(client[i]), client_top + bar_height),
                        ],
                        theme.primary.filled(),
                    ))
                    .map_err(|e| AppError::Chart(format!("échec d'une barre client : {e}")))?;

                    area.draw(&Rectangle::new(
                        [
                            (MARGIN_LEFT, median_top),
                            (x_for(med[i]), median_top + bar_height),
                        ],
                        theme.secondary.filled(),
                    ))
                    .map_err(|e| AppError::Chart(format!("échec d'une barre médiane : {e}")))?;
                }
                None => {
                    let top = row_center - bar_height / 2;
                    area.draw(&Rectangle::new(
                        [(MARGIN_LEFT, top), (x_for(client[i]), top + bar_height)],
                        theme.primary.filled(),
                    ))
                    .map_err(|e| AppError::Chart(format!("échec d'une barre client : {e}")))?;
                }
            }
        }

        area.present()
            .map_err(|e| AppError::Chart(format!("échec de la finalisation du SVG : {e}")))?;
    }

    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Catalog, Locale};

    /// Libellés de dimensions FR issus du catalogue (ordre canonique), pour les
    /// tests qui verifient la presence des 6 libellés FR dans les SVG.
    const FR_LABELS: [&str; 6] = [
        "Stratégie",
        "Données",
        "Infrastructure",
        "Talents",
        "Gouvernance",
        "Culture",
    ];

    /// Construit les libellés d'axe FR depuis le catalogue global (locale FR).
    fn fr_labels() -> DimensionLabels<'static> {
        DimensionLabels::from_catalog(&Catalog::global().get(Locale::Fr).report.dimensions)
    }

    fn theme() -> ChartTheme {
        ChartTheme {
            primary: RGBColor(11, 95, 255),
            secondary: RGBColor(255, 212, 59),
            grid: GRID_COLOR,
            text: TEXT_COLOR,
            background: WHITE_BACKGROUND,
        }
    }

    fn sample_scores() -> DimensionScores {
        DimensionScores {
            strategy: 40.0,
            data: 65.0,
            infrastructure: 30.0,
            talent: 55.0,
            governance: 20.0,
            culture: 70.0,
        }
    }

    fn config_with(primary: &str, secondary: &str) -> AppConfig {
        AppConfig {
            company_primary_color: primary.into(),
            company_secondary_color: secondary.into(),
            ..AppConfig::for_tests()
        }
    }

    fn contains_all_labels(svg: &str) -> bool {
        FR_LABELS.iter().all(|l| svg.contains(l))
    }

    /// Vrai si le code couleur hexadécimal apparait dans le SVG, sans tenir
    /// compte de la casse (plotters écrit les couleurs en majuscules, mais on ne
    /// veut pas que le test casse si cette convention change).
    fn contains_color(svg: &str, hex: &str) -> bool {
        svg.to_ascii_lowercase().contains(&hex.to_ascii_lowercase())
    }

    #[test]
    fn radar_svg_non_vide_avec_libelles_fr() {
        let svg = radar_svg(&sample_scores(), &theme(), &fr_labels()).expect("radar");
        assert!(!svg.is_empty());
        assert!(svg.contains("<svg"));
        assert!(
            contains_all_labels(&svg),
            "les 6 libellés FR doivent être présents"
        );
    }

    #[test]
    fn radar_svg_libelles_en_quand_locale_en() {
        // T-03-11 : avec les libellés du catalogue EN, le radar porte les axes EN
        // (Strategy, Data, Governance) et aucun libellé FR accentue.
        let en =
            DimensionLabels::from_catalog(&Catalog::global().get(Locale::En).report.dimensions);
        let svg = radar_svg(&sample_scores(), &theme(), &en).expect("radar EN");
        for label in ["Strategy", "Data", "Governance", "Talent", "Culture"] {
            assert!(svg.contains(label), "libellé EN attendu : {label}");
        }
        assert!(
            !svg.contains("Stratégie") && !svg.contains("Données"),
            "aucun libellé FR ne doit subsister dans le radar EN"
        );
    }

    #[test]
    fn comparison_bars_svg_non_vide_avec_libelles_fr() {
        let medians = DimensionScores {
            strategy: 50.0,
            data: 50.0,
            infrastructure: 45.0,
            talent: 48.0,
            governance: 40.0,
            culture: 52.0,
        };
        let svg = comparison_bars_svg(&sample_scores(), Some(&medians), &theme(), &fr_labels())
            .expect("barres");
        assert!(!svg.is_empty());
        assert!(svg.contains("<svg"));
        assert!(contains_all_labels(&svg));
    }

    #[test]
    fn radar_svg_deterministe() {
        let a = radar_svg(&sample_scores(), &theme(), &fr_labels()).expect("a");
        let b = radar_svg(&sample_scores(), &theme(), &fr_labels()).expect("b");
        assert_eq!(
            a, b,
            "même entrée doit donner la même sortie octet pour octet"
        );
    }

    #[test]
    fn comparison_bars_svg_deterministe() {
        let medians = sample_scores();
        let a = comparison_bars_svg(&sample_scores(), Some(&medians), &theme(), &fr_labels())
            .expect("a");
        let b = comparison_bars_svg(&sample_scores(), Some(&medians), &theme(), &fr_labels())
            .expect("b");
        assert_eq!(a, b);
    }

    #[test]
    fn radar_svg_cas_limites_sans_panic() {
        let zeros = DimensionScores::default();
        let hundreds = DimensionScores {
            strategy: 100.0,
            data: 100.0,
            infrastructure: 100.0,
            talent: 100.0,
            governance: 100.0,
            culture: 100.0,
        };
        assert!(!radar_svg(&zeros, &theme(), &fr_labels())
            .expect("zeros")
            .is_empty());
        assert!(!radar_svg(&hundreds, &theme(), &fr_labels())
            .expect("hundreds")
            .is_empty());
    }

    #[test]
    fn comparison_bars_svg_mediane_absente_sans_panic() {
        let svg = comparison_bars_svg(&sample_scores(), None, &theme(), &fr_labels())
            .expect("sans médiane");
        assert!(!svg.is_empty());
        assert!(contains_all_labels(&svg));
    }

    #[test]
    fn comparison_bars_svg_cas_limites_sans_panic() {
        let zeros = DimensionScores::default();
        let hundreds = DimensionScores {
            strategy: 100.0,
            data: 100.0,
            infrastructure: 100.0,
            talent: 100.0,
            governance: 100.0,
            culture: 100.0,
        };
        assert!(
            !comparison_bars_svg(&zeros, Some(&hundreds), &theme(), &fr_labels())
                .expect("limites")
                .is_empty()
        );
    }

    #[test]
    fn from_config_couleurs_par_defaut_ok() {
        let config = config_with("#0B5FFF", "#FFD43B");
        let theme = ChartTheme::from_config(&config).expect("thème par défaut");
        assert_eq!(theme.primary, RGBColor(11, 95, 255));
        assert_eq!(theme.secondary, RGBColor(255, 212, 59));
    }

    #[test]
    fn from_config_sans_diese_ok() {
        let config = config_with("0B5FFF", "FFD43B");
        let theme = ChartTheme::from_config(&config).expect("sans dièse");
        assert_eq!(theme.primary, RGBColor(11, 95, 255));
    }

    #[test]
    fn from_config_hex_invalide_renvoie_erreur() {
        let config = config_with("#XYZ123", "#FFD43B");
        let err = ChartTheme::from_config(&config).expect_err("doit échouer");
        assert!(matches!(err, AppError::Chart(_)));
    }

    #[test]
    fn from_config_longueur_invalide_renvoie_erreur() {
        let config = config_with("#FFF", "#FFD43B");
        let err = ChartTheme::from_config(&config).expect_err("doit échouer");
        assert!(matches!(err, AppError::Chart(_)));
    }

    // --- Validité structurelle du SVG (décodable par Typst en aval, T-01-09) ---

    #[test]
    fn radar_svg_bien_forme() {
        let svg = radar_svg(&sample_scores(), &theme(), &fr_labels()).expect("radar");
        let trimmed = svg.trim();
        assert!(
            trimmed.contains("<svg"),
            "le SVG radar doit contenir une balise d'ouverture <svg"
        );
        assert!(
            trimmed.ends_with("</svg>"),
            "le SVG radar doit se terminer par </svg>, fin observée : {}",
            &trimmed[trimmed.len().saturating_sub(40)..]
        );
    }

    #[test]
    fn comparison_bars_svg_bien_forme() {
        let medians = sample_scores();
        let svg = comparison_bars_svg(&sample_scores(), Some(&medians), &theme(), &fr_labels())
            .expect("barres");
        let trimmed = svg.trim();
        assert!(
            trimmed.contains("<svg"),
            "le SVG barres doit contenir une balise d'ouverture <svg"
        );
        assert!(
            trimmed.ends_with("</svg>"),
            "le SVG barres doit se terminer par </svg>"
        );
    }

    #[test]
    fn comparison_bars_svg_sans_mediane_bien_forme() {
        let svg = comparison_bars_svg(&sample_scores(), None, &theme(), &fr_labels())
            .expect("sans médiane");
        let trimmed = svg.trim();
        assert!(trimmed.contains("<svg"));
        assert!(trimmed.ends_with("</svg>"));
    }

    // --- Robustesse du parsing hex de from_config ---

    #[test]
    fn parse_hex_valeurs_rgb_attendues() {
        // Vérifie le décodage canal par canal sur un hex connu.
        let theme = ChartTheme::from_config(&config_with("#0B5FFF", "#000000")).expect("hex connu");
        assert_eq!(theme.primary, RGBColor(0x0B, 0x5F, 0xFF));
        assert_eq!(theme.secondary, RGBColor(0, 0, 0));
    }

    #[test]
    fn parse_hex_casse_mixte_acceptee() {
        // La casse mixte doit décoder vers la même valeur que la casse haute.
        let mixte =
            ChartTheme::from_config(&config_with("#aAbBcC", "#FfFfFf")).expect("casse mixte");
        assert_eq!(mixte.primary, RGBColor(0xAA, 0xBB, 0xCC));
        assert_eq!(mixte.secondary, RGBColor(255, 255, 255));
    }

    #[test]
    fn parse_hex_sept_chiffres_rejete() {
        let err = ChartTheme::from_config(&config_with("#0B5FFFF", "#FFD43B"))
            .expect_err("7 chiffres doit échouer");
        assert!(matches!(err, AppError::Chart(_)));
    }

    #[test]
    fn parse_hex_cinq_chiffres_rejete() {
        let err = ChartTheme::from_config(&config_with("#0B5FF", "#FFD43B"))
            .expect_err("5 chiffres doit échouer");
        assert!(matches!(err, AppError::Chart(_)));
    }

    #[test]
    fn parse_hex_chaine_vide_rejetee() {
        let err = ChartTheme::from_config(&config_with("", "#FFD43B"))
            .expect_err("chaîne vide doit échouer");
        assert!(matches!(err, AppError::Chart(_)));
    }

    #[test]
    fn parse_hex_caracteres_non_hex_rejetes() {
        // Bonne longueur mais 'G' et 'Z' ne sont pas hexadécimaux.
        let err = ChartTheme::from_config(&config_with("#0G5FFZ", "#FFD43B"))
            .expect_err("caractères non hex doivent échouer");
        assert!(matches!(err, AppError::Chart(_)));
    }

    // --- Le thème est réellement utilisé dans le rendu ---

    #[test]
    fn radar_svg_utilise_couleur_primaire() {
        // Le contour, les sommets et le remplissage du polygone client utilisent la
        // couleur primaire : son code hex doit apparaître dans la sortie.
        let svg = radar_svg(&sample_scores(), &theme(), &fr_labels()).expect("radar");
        assert!(
            contains_color(&svg, "#0B5FFF"),
            "la couleur primaire du thème doit apparaître dans le SVG radar"
        );
    }

    #[test]
    fn comparison_bars_svg_utilise_couleurs_du_theme() {
        let medians = sample_scores();
        let svg = comparison_bars_svg(&sample_scores(), Some(&medians), &theme(), &fr_labels())
            .expect("barres");
        assert!(
            contains_color(&svg, "#0B5FFF"),
            "la couleur primaire (barre client) doit apparaître"
        );
        assert!(
            contains_color(&svg, "#FFD43B"),
            "la couleur secondaire (barre médiane) doit apparaître quand la médiane existe"
        );
    }

    // --- La barre médiane est réellement dessinée quand le benchmark existe ---

    #[test]
    fn comparison_bars_svg_avec_mediane_differe_de_sans() {
        // Prouve que la médiane modifie le rendu (barre supplémentaire dessinée),
        // pas seulement qu'aucun panic ne survient.
        let medians = DimensionScores {
            strategy: 50.0,
            data: 50.0,
            infrastructure: 45.0,
            talent: 48.0,
            governance: 40.0,
            culture: 52.0,
        };
        let avec = comparison_bars_svg(&sample_scores(), Some(&medians), &theme(), &fr_labels())
            .expect("avec");
        let sans =
            comparison_bars_svg(&sample_scores(), None, &theme(), &fr_labels()).expect("sans");
        assert_ne!(
            avec, sans,
            "le SVG avec médiane doit différer du SVG sans médiane"
        );
        // La couleur secondaire ne doit apparaître que dans la version avec médiane.
        assert!(contains_color(&avec, "#FFD43B"));
        assert!(!contains_color(&sans, "#FFD43B"));
    }

    // --- Clamp des scores hors bornes (le code fait .clamp(0.0, 100.0)) ---

    #[test]
    fn radar_svg_clamp_scores_hors_bornes() {
        // Valeurs négatives et au-delà de 100 : le code clamp à [0, 100], donc le
        // rendu doit être identique aux bornes correspondantes, sans panic.
        let hors_bornes = DimensionScores {
            strategy: -50.0,
            data: 250.0,
            infrastructure: -1.0,
            talent: 100.0,
            governance: 0.0,
            culture: 1000.0,
        };
        let bornes = DimensionScores {
            strategy: 0.0,
            data: 100.0,
            infrastructure: 0.0,
            talent: 100.0,
            governance: 0.0,
            culture: 100.0,
        };
        let svg_hors = radar_svg(&hors_bornes, &theme(), &fr_labels()).expect("hors bornes");
        let svg_bornes = radar_svg(&bornes, &theme(), &fr_labels()).expect("bornes");
        assert!(!svg_hors.is_empty());
        assert_eq!(
            svg_hors, svg_bornes,
            "les scores hors bornes doivent être clampés et rendre comme les bornes"
        );
    }

    #[test]
    fn comparison_bars_svg_clamp_scores_hors_bornes() {
        let hors_bornes = DimensionScores {
            strategy: -10.0,
            data: 500.0,
            infrastructure: -100.0,
            talent: 100.0,
            governance: 0.0,
            culture: 120.0,
        };
        let bornes = DimensionScores {
            strategy: 0.0,
            data: 100.0,
            infrastructure: 0.0,
            talent: 100.0,
            governance: 0.0,
            culture: 100.0,
        };
        let svg_hors = comparison_bars_svg(&hors_bornes, Some(&bornes), &theme(), &fr_labels())
            .expect("hors bornes");
        let svg_bornes =
            comparison_bars_svg(&bornes, Some(&bornes), &theme(), &fr_labels()).expect("bornes");
        assert!(!svg_hors.is_empty());
        assert_eq!(svg_hors, svg_bornes);
    }

    // --- Theme clair ivoire et bordeaux (spec 08) : palette claire sur papier ---

    #[test]
    fn light_paper_expose_palette_design_system() {
        let clair = ChartTheme::light_paper();
        assert_eq!(
            clair.primary,
            RGBColor(0x7A, 0x24, 0x36),
            "profil et barre client en bordeaux"
        );
        assert_eq!(
            clair.background,
            RGBColor(0xF4, 0xEE, 0xE4),
            "fond papier ivoire"
        );
        assert_eq!(clair.text, RGBColor(0x1E, 0x18, 0x15), "libelles en encre");
        assert_eq!(
            clair.grid,
            RGBColor(0xD6, 0xCA, 0xBB),
            "grille en hairline discret"
        );
        assert_eq!(
            clair.secondary,
            RGBColor(0x8C, 0x7E, 0x73),
            "mediane en gris legende neutre"
        );
    }

    #[test]
    fn radar_svg_clair_utilise_bordeaux_et_encre() {
        let svg = radar_svg(&sample_scores(), &ChartTheme::light_paper(), &fr_labels())
            .expect("radar clair");
        assert!(
            contains_color(&svg, "#7A2436"),
            "le bordeaux du design system doit apparaitre dans le radar clair"
        );
        assert!(
            contains_color(&svg, "#1E1815"),
            "l'encre des libelles doit apparaitre dans le radar clair"
        );
    }

    #[test]
    fn radar_svg_clair_a_un_fond_papier_et_pas_d_encre_pleine() {
        let svg = radar_svg(&sample_scores(), &ChartTheme::light_paper(), &fr_labels())
            .expect("radar clair");
        assert!(
            contains_color(&svg, "#F4EEE4"),
            "le fond papier doit etre present dans le radar clair"
        );
        assert!(
            !contains_color(&svg, "#0E0F13"),
            "aucun fond encre opaque ne doit apparaitre sur fond clair"
        );
    }

    #[test]
    fn comparison_bars_svg_clair_utilise_bordeaux_et_mediane_grise() {
        let medians = DimensionScores {
            strategy: 50.0,
            data: 50.0,
            infrastructure: 45.0,
            talent: 48.0,
            governance: 40.0,
            culture: 52.0,
        };
        let svg = comparison_bars_svg(
            &sample_scores(),
            Some(&medians),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("barres claires");
        assert!(
            contains_color(&svg, "#7A2436"),
            "la barre client doit etre en bordeaux"
        );
        assert!(
            contains_color(&svg, "#8C7E73"),
            "la barre mediane doit etre en gris legende neutre"
        );
        assert!(contains_color(&svg, "#F4EEE4"), "fond papier attendu");
        assert!(
            !contains_color(&svg, "#0E0F13"),
            "aucun fond encre opaque sur fond clair"
        );
    }

    #[test]
    fn rendus_clairs_deterministes() {
        let medians = sample_scores();
        let radar_a =
            radar_svg(&sample_scores(), &ChartTheme::light_paper(), &fr_labels()).expect("radar a");
        let radar_b =
            radar_svg(&sample_scores(), &ChartTheme::light_paper(), &fr_labels()).expect("radar b");
        assert_eq!(
            radar_a, radar_b,
            "radar clair deterministe octet pour octet"
        );

        let barres_a = comparison_bars_svg(
            &sample_scores(),
            Some(&medians),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("barres a");
        let barres_b = comparison_bars_svg(
            &sample_scores(),
            Some(&medians),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("barres b");
        assert_eq!(
            barres_a, barres_b,
            "barres claires deterministes octet pour octet"
        );
    }

    #[test]
    fn rendus_clairs_cas_limites_sans_panic() {
        let zeros = DimensionScores::default();
        let hundreds = DimensionScores {
            strategy: 100.0,
            data: 100.0,
            infrastructure: 100.0,
            talent: 100.0,
            governance: 100.0,
            culture: 100.0,
        };
        assert!(!radar_svg(&zeros, &ChartTheme::light_paper(), &fr_labels())
            .expect("zeros")
            .is_empty());
        assert!(
            !radar_svg(&hundreds, &ChartTheme::light_paper(), &fr_labels())
                .expect("hundreds")
                .is_empty()
        );
        // Mediane absente : seules les barres client, sans panic.
        assert!(
            !comparison_bars_svg(&zeros, None, &ChartTheme::light_paper(), &fr_labels())
                .expect("sans mediane")
                .is_empty()
        );
        assert!(!comparison_bars_svg(
            &hundreds,
            Some(&zeros),
            &ChartTheme::light_paper(),
            &fr_labels()
        )
        .expect("limites")
        .is_empty());
    }

    #[test]
    fn rendus_clairs_conservent_les_libelles_fr() {
        let medians = sample_scores();
        let radar =
            radar_svg(&sample_scores(), &ChartTheme::light_paper(), &fr_labels()).expect("radar");
        let barres = comparison_bars_svg(
            &sample_scores(),
            Some(&medians),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("barres");
        assert!(contains_all_labels(&radar), "libelles FR du radar clair");
        assert!(
            contains_all_labels(&barres),
            "libelles FR des barres claires"
        );
    }
}
