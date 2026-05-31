//! Carte de chaleur 6 dimensions par 4 profils pour le rapport etendu (spec 02).
//!
//! Reutilise le backend SVG de `plotters` et la palette claire du theme ivoire
//! et bordeaux (`ChartTheme::light_paper`, spec 08), exactement comme le radar
//! et les barres de `charts.rs`. La grille a 6 lignes (les 6 dimensions Cisco)
//! et 4 colonnes (les 4 profils : decideur, manager, technique, operationnel).
//!
//! Chaque cellule est coloree selon le score moyen du profil sur la dimension,
//! par un degrade de bordeaux : du papier pale pour un score faible vers le
//! bordeaux profond pour un score eleve, sur l'accent signature #7A2436. Une
//! cellule sans repondant (profil absent, ou dimension non couverte par le
//! questionnaire invite raccourci) est rendue en gris neutre, sans panic.
//!
//! Le SVG est ecrit en memoire (pas de fichier), de facon pure et deterministe.
//! Aucune couleur en dur hors de la palette du design system, pas de gold/blue.
//!
//! Voir `specs/02-multi-respondent/plan.md` (section "Scoring de consensus" et
//! "Generation du rapport etendu") et la tache T-02-14.

use plotters::backend::SVGBackend;
use plotters::prelude::*;
use plotters::style::RGBColor;

use crate::error::AppError;
use crate::extended::consensus::ConsensusScores;
use crate::extended::invitation::Role;
use crate::extended::questionnaire::Dimension;
use crate::report::charts::{ChartTheme, DimensionLabels};

/// Famille de police des libelles SVG (cohérence avec le PDF Typst, DM Sans
/// reellement embarquee). Identique a celle de `charts.rs`.
const FONT_FAMILY: &str = "DM Sans";

/// Bordeaux profond du design system (#4E1722), borne haute du degrade
/// d'intensite (score eleve). Voir DESIGN_SYSTEM.md.
const BORDEAUX_DEEP: RGBColor = RGBColor(0x4E, 0x17, 0x22);

/// Bordeaux clair du design system (#D89AA6), borne basse du degrade pour les
/// scores faibles (au-dessus du papier, pour rester visible sur fond ivoire).
const BORDEAUX_LIGHT: RGBColor = RGBColor(0xD8, 0x9A, 0xA6);

/// Gris neutre des cellules sans repondant (#C8BEB0, hairline desaturee). Aucune
/// donnee : la cellule ne doit pas suggerer un score.
const NEUTRAL_CELL: RGBColor = RGBColor(0xC8, 0xBE, 0xB0);

/// Ordre canonique des 6 dimensions, aligne sur `DimensionLabels::ordered` et
/// sur `charts::ordered_scores` (Strategie, Donnees, Infrastructure, Talents,
/// Gouvernance, Culture).
const DIMENSIONS: [Dimension; 6] = [
    Dimension::Strategy,
    Dimension::Data,
    Dimension::Infrastructure,
    Dimension::Talent,
    Dimension::Governance,
    Dimension::Culture,
];

/// Ordre des 4 colonnes de profil.
const ROLES: [Role; 4] = [
    Role::Decideur,
    Role::Manager,
    Role::Technique,
    Role::Operationnel,
];

/// Libelles FR des 4 profils, dans l'ordre de `ROLES`.
///
/// Les libelles de dimension viennent du catalogue via `DimensionLabels`
/// (bilingue), mais les libelles de role sont figes ici en FR : le rendu est
/// epingle FR (decision d'alignement 2026-05-31). Aucun em dash ni emoji.
const ROLE_LABELS: [&str; 4] = ["Decideur", "Manager", "Technique", "Operationnel"];

/// Dessine la carte de chaleur 6x4 (dimensions x profils) en SVG.
///
/// Les libelles de dimension (lignes) sont fournis par `labels`, dans l'ordre
/// canonique Cisco. Les libelles de profil (colonnes) sont en FR. La couleur
/// d'une cellule est interpolee entre bordeaux clair et bordeaux profond selon
/// le score moyen du profil sur la dimension ; une cellule sans donnee est
/// grise. Fonction pure et deterministe.
pub fn heatmap_svg(
    consensus: &ConsensusScores,
    theme: &ChartTheme,
    labels: &DimensionLabels,
) -> Result<String, AppError> {
    const WIDTH: u32 = 560;
    const HEIGHT: u32 = 420;
    const MARGIN_LEFT: i32 = 130;
    const MARGIN_TOP: i32 = 40;
    const MARGIN_RIGHT: i32 = 20;
    const MARGIN_BOTTOM: i32 = 20;

    let grid_width = WIDTH as i32 - MARGIN_LEFT - MARGIN_RIGHT;
    let grid_height = HEIGHT as i32 - MARGIN_TOP - MARGIN_BOTTOM;
    let col_width = grid_width / ROLES.len() as i32;
    let row_height = grid_height / DIMENSIONS.len() as i32;

    let mut buffer = String::new();
    {
        let backend = SVGBackend::with_string(&mut buffer, (WIDTH, HEIGHT));
        let area = backend.into_drawing_area();
        area.fill(&theme.background)
            .map_err(|e| AppError::Chart(format!("echec du remplissage du fond : {e}")))?;

        let label_style = (FONT_FAMILY, 13).into_font().color(&theme.text);

        // En-tetes de colonnes (profils), centres au-dessus de chaque colonne.
        for (col, role_label) in ROLE_LABELS.iter().enumerate() {
            let cx = MARGIN_LEFT + col as i32 * col_width + col_width / 2;
            let style = label_style
                .clone()
                .pos(plotters::style::text_anchor::Pos::new(
                    plotters::style::text_anchor::HPos::Center,
                    plotters::style::text_anchor::VPos::Center,
                ));
            area.draw_text(role_label, &style, (cx, MARGIN_TOP - 18))
                .map_err(|e| AppError::Chart(format!("echec d'un libelle de profil : {e}")))?;
        }

        // Lignes : une par dimension. Libelle a gauche, 4 cellules colorees.
        for (row, dim) in DIMENSIONS.iter().enumerate() {
            let row_top = MARGIN_TOP + row as i32 * row_height;
            let row_center = row_top + row_height / 2;

            let style = label_style
                .clone()
                .pos(plotters::style::text_anchor::Pos::new(
                    plotters::style::text_anchor::HPos::Left,
                    plotters::style::text_anchor::VPos::Center,
                ));
            area.draw_text(labels.ordered()[row], &style, (8, row_center))
                .map_err(|e| AppError::Chart(format!("echec d'un libelle de dimension : {e}")))?;

            for (col, role) in ROLES.iter().enumerate() {
                let col_left = MARGIN_LEFT + col as i32 * col_width;
                let cell = [
                    (col_left + 1, row_top + 1),
                    (col_left + col_width - 1, row_top + row_height - 1),
                ];

                let couleur = match cell_score(consensus, *role, *dim) {
                    Some(score) => degrade_bordeaux(score),
                    None => NEUTRAL_CELL,
                };

                area.draw(&Rectangle::new(cell, couleur.filled()))
                    .map_err(|e| AppError::Chart(format!("echec d'une cellule : {e}")))?;
                // Filet de separation discret, palette du theme.
                area.draw(&Rectangle::new(cell, theme.grid.mix(0.5)))
                    .map_err(|e| AppError::Chart(format!("echec d'un filet de cellule : {e}")))?;
            }
        }

        area.present()
            .map_err(|e| AppError::Chart(format!("echec de la finalisation du SVG : {e}")))?;
    }

    Ok(buffer)
}

/// Score moyen d'un profil sur une dimension, depuis l'agregat de consensus.
///
/// Renvoie `None` quand aucune moyenne n'existe : profil sans repondant, ou
/// dimension non couverte par le questionnaire invite raccourci (Donnees,
/// Infrastructure, Gouvernance n'ont aucune entree dans `par_role`).
fn cell_score(consensus: &ConsensusScores, role: Role, dimension: Dimension) -> Option<f32> {
    consensus
        .par_role
        .iter()
        .find(|r| r.role == role && r.dimension == dimension)
        .map(|r| r.mean)
}

/// Interpole une couleur du degrade de bordeaux selon un score 0 a 100.
///
/// 0 donne le bordeaux clair (#D89AA6), 100 le bordeaux profond (#4E1722),
/// lineairement canal par canal. Le score est borne a [0, 100]. Plus l'intensite
/// est forte, plus la cellule est foncee : lecture immediate de la maturite.
fn degrade_bordeaux(score: f32) -> RGBColor {
    let t = (score.clamp(0.0, 100.0) / 100.0) as f64;
    let lerp = |a: u8, b: u8| -> u8 { (a as f64 + (b as f64 - a as f64) * t).round() as u8 };
    RGBColor(
        lerp(BORDEAUX_LIGHT.0, BORDEAUX_DEEP.0),
        lerp(BORDEAUX_LIGHT.1, BORDEAUX_DEEP.1),
        lerp(BORDEAUX_LIGHT.2, BORDEAUX_DEEP.2),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extended::consensus::compute_consensus;
    use crate::extended::response::ExtendedResponse;
    use crate::i18n::{Catalog, Locale};
    use chrono::Utc;
    use serde_json::json;

    const FR_DIMENSIONS: [&str; 6] = [
        "Stratégie",
        "Données",
        "Infrastructure",
        "Talents",
        "Gouvernance",
        "Culture",
    ];

    fn fr_labels() -> DimensionLabels<'static> {
        DimensionLabels::from_catalog(&Catalog::global().get(Locale::Fr).report.dimensions)
    }

    fn reponse(role: Role, answers: serde_json::Value) -> ExtendedResponse {
        ExtendedResponse {
            id: "r".to_string(),
            campaign_id: "c".to_string(),
            role,
            answers,
            free_text: None,
            submitted_at: Utc::now(),
        }
    }

    fn consensus_de_test() -> ConsensusScores {
        compute_consensus(&[
            reponse(
                Role::Decideur,
                json!({ "q3_stage": 5, "q7_talents": 4, "q9_culture": 5 }),
            ),
            reponse(
                Role::Manager,
                json!({ "q3_stage": 2, "q7_talents": 3, "q9_culture": 1 }),
            ),
            reponse(
                Role::Technique,
                json!({ "q3_stage": 3, "q7_talents": 5, "q9_culture": 3 }),
            ),
        ])
    }

    fn contains_color(svg: &str, hex: &str) -> bool {
        svg.to_ascii_lowercase().contains(&hex.to_ascii_lowercase())
    }

    #[test]
    fn heatmap_svg_bien_formee_et_non_vide() {
        let svg = heatmap_svg(
            &consensus_de_test(),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("heatmap");
        assert!(!svg.is_empty());
        let trimmed = svg.trim();
        assert!(trimmed.contains("<svg"));
        assert!(trimmed.ends_with("</svg>"));
    }

    #[test]
    fn heatmap_svg_contient_les_six_libelles_de_dimension() {
        let svg = heatmap_svg(
            &consensus_de_test(),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("heatmap");
        for label in FR_DIMENSIONS {
            assert!(
                svg.contains(label),
                "libelle de dimension attendu : {label}"
            );
        }
    }

    #[test]
    fn heatmap_svg_contient_les_quatre_libelles_de_profil() {
        let svg = heatmap_svg(
            &consensus_de_test(),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("heatmap");
        for label in ROLE_LABELS {
            assert!(svg.contains(label), "libelle de profil attendu : {label}");
        }
    }

    #[test]
    fn heatmap_svg_utilise_le_fond_papier_et_du_bordeaux() {
        let svg = heatmap_svg(
            &consensus_de_test(),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("heatmap");
        assert!(contains_color(&svg, "#F4EEE4"), "fond papier attendu");
        // Au moins une teinte de bordeaux dans le degrade des cellules.
        let bordeaux_present = contains_color(&svg, "#4E1722")
            || contains_color(&svg, "#D89AA6")
            || contains_color(&svg, "#7A2436");
        assert!(
            bordeaux_present,
            "au moins une teinte de bordeaux attendue dans les cellules"
        );
    }

    #[test]
    fn heatmap_svg_pas_d_ancien_theme_sombre_ni_or() {
        let svg = heatmap_svg(
            &consensus_de_test(),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("heatmap");
        assert!(
            !contains_color(&svg, "#C9A961"),
            "pas d'or de l'ancien theme"
        );
        assert!(
            !contains_color(&svg, "#0E0F13"),
            "pas de fond encre opaque sur fond clair"
        );
    }

    #[test]
    fn heatmap_svg_role_absent_rend_une_cellule_neutre_sans_panic() {
        // Operationnel n'a aucun repondant : ses cellules sont neutres, pas de panic.
        let svg = heatmap_svg(
            &consensus_de_test(),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("heatmap");
        assert!(
            contains_color(&svg, "#C8BEB0"),
            "une cellule neutre attendue pour un profil ou une dimension sans donnee"
        );
    }

    #[test]
    fn heatmap_svg_campagne_vide_sans_panic() {
        // Aucun repondant : toutes les cellules sont neutres.
        let svg = heatmap_svg(
            &compute_consensus(&[]),
            &ChartTheme::light_paper(),
            &fr_labels(),
        )
        .expect("heatmap vide");
        assert!(!svg.is_empty());
        assert!(
            contains_color(&svg, "#C8BEB0"),
            "cellules neutres attendues"
        );
    }

    #[test]
    fn heatmap_svg_deterministe() {
        let c = consensus_de_test();
        let a = heatmap_svg(&c, &ChartTheme::light_paper(), &fr_labels()).expect("a");
        let b = heatmap_svg(&c, &ChartTheme::light_paper(), &fr_labels()).expect("b");
        assert_eq!(a, b, "meme entree, meme sortie octet pour octet");
    }

    #[test]
    fn degrade_bordeaux_borne_et_monotone() {
        // Score faible plus clair, score fort plus fonce (composantes decroissantes).
        let bas = degrade_bordeaux(0.0);
        let haut = degrade_bordeaux(100.0);
        assert_eq!(bas, BORDEAUX_LIGHT);
        assert_eq!(haut, BORDEAUX_DEEP);
        // Le clamp protege des scores hors bornes.
        assert_eq!(degrade_bordeaux(-50.0), BORDEAUX_LIGHT);
        assert_eq!(degrade_bordeaux(500.0), BORDEAUX_DEEP);
    }
}
