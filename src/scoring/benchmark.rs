//! Lookup percentile et médiane sectorielle dans le benchmark.
//!
//! Le benchmark est embarqué dans le binaire via `include_str!` (cohérent avec
//! l'approche "un seul binaire, zéro ops" du projet) et parsé une seule fois
//! dans un `OnceLock`. En cas de JSON invalide, on dégrade vers une map vide
//! plutôt que de paniquer : aucun chemin de requête ne peut alors paniquer.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

use crate::models::{Assessment, DimensionScores};

#[derive(Debug, Deserialize)]
pub struct Benchmark {
    pub naf_section: String,
    pub size_bucket: String,
    pub sample_size: u32,
    pub scores: BenchmarkScores,
}

#[derive(Debug, Deserialize)]
pub struct BenchmarkScores {
    pub global: Percentiles,
    pub strategy: Percentiles,
    pub data: Percentiles,
    pub infrastructure: Percentiles,
    pub talent: Percentiles,
    pub governance: Percentiles,
    pub culture: Percentiles,
}

#[derive(Debug, Deserialize, Copy, Clone)]
pub struct Percentiles {
    pub p25: f32,
    pub p50: f32,
    pub p75: f32,
}

#[derive(Debug, Deserialize)]
pub struct BenchmarkFile {
    pub version: String,
    pub sources: Vec<String>,
    pub benchmarks: Vec<Benchmark>,
}

/// JSON du benchmark embarqué dans le binaire au moment de la compilation.
const BENCHMARKS_JSON: &str = include_str!("../../data/benchmarks.json");

static BENCHMARKS: OnceLock<HashMap<String, Benchmark>> = OnceLock::new();

/// Charge le benchmark embarqué, parsé une seule fois.
///
/// Ne panique jamais : si le JSON est invalide, on log un avertissement et on
/// renvoie une map vide (les lookups dégraderont alors vers la valeur neutre).
pub fn load() -> &'static HashMap<String, Benchmark> {
    BENCHMARKS.get_or_init(
        || match serde_json::from_str::<BenchmarkFile>(BENCHMARKS_JSON) {
            Ok(file) => file
                .benchmarks
                .into_iter()
                .map(|b| (format!("{}|{}", b.naf_section, b.size_bucket), b))
                .collect(),
            Err(e) => {
                tracing::warn!("benchmarks.json invalide, benchmark sectoriel désactivé: {e}");
                HashMap::new()
            }
        },
    )
}

/// Retourne le percentile estimé d'un score, ou 50 par défaut si pas de benchmark.
pub fn percentile(naf_section: &str, size_bucket: &str, score_global: f32) -> u8 {
    let map = load();
    let key = format!("{}|{}", naf_section, size_bucket);
    let bm = match map.get(&key) {
        Some(b) => b,
        None => return 50,
    };

    let p = &bm.scores.global;
    if score_global < p.p25 {
        15
    } else if score_global < p.p50 {
        40
    } else if score_global < p.p75 {
        65
    } else {
        90
    }
}

/// Médiane sectorielle (p50) des 6 dimensions pour un couple (section NAF, tranche).
/// Renvoie None si aucun benchmark ne correspond (graceful degradation).
pub fn median_scores(naf_section: &str, size_bucket: &str) -> Option<DimensionScores> {
    let map = load();
    let key = format!("{}|{}", naf_section, size_bucket);
    let bm = map.get(&key)?;
    let s = &bm.scores;
    Some(DimensionScores {
        strategy: s.strategy.p50,
        data: s.data.p50,
        infrastructure: s.infrastructure.p50,
        talent: s.talent.p50,
        governance: s.governance.p50,
        culture: s.culture.p50,
    })
}

/// Médiane sectorielle p50 pour un assessment : derive la section NAF depuis
/// naf_code, puis lookup. None si naf_code/size_bucket absents ou sans match.
pub fn median_scores_for(assessment: &Assessment) -> Option<DimensionScores> {
    let naf_code = assessment.naf_code.as_deref()?;
    let size_bucket = assessment.size_bucket.as_deref()?;
    let section = naf_section_from_code(naf_code)?;
    median_scores(&section.to_string(), size_bucket)
}

/// Section NAF (lettre A a U) deduite d'un code NAF complet (ex "62.01Z" -> 'J').
/// Mapping division -> section, nomenclature INSEE NAF rev. 2.
pub fn naf_section_from_code(naf_code: &str) -> Option<char> {
    // On extrait les 2 premiers chiffres (la division), en ignorant un point eventuel.
    let digits: String = naf_code
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .filter(|c| c.is_ascii_digit())
        .take(2)
        .collect();
    if digits.len() < 2 {
        return None;
    }
    let division: u8 = digits.parse().ok()?;

    // Table division -> section, nomenclature INSEE NAF rev. 2.
    let section = match division {
        1..=3 => 'A',
        5..=9 => 'B',
        10..=33 => 'C',
        35 => 'D',
        36..=39 => 'E',
        41..=43 => 'F',
        45..=47 => 'G',
        49..=53 => 'H',
        55..=56 => 'I',
        58..=63 => 'J',
        64..=66 => 'K',
        68 => 'L',
        69..=75 => 'M',
        77..=82 => 'N',
        84 => 'O',
        85 => 'P',
        86..=88 => 'Q',
        90..=93 => 'R',
        94..=96 => 'S',
        97..=98 => 'T',
        99 => 'U',
        _ => return None,
    };
    Some(section)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_assessment(naf_code: Option<&str>, size_bucket: Option<&str>) -> Assessment {
        Assessment {
            id: "test".to_string(),
            siren: "123456789".to_string(),
            company_name: "Acme".to_string(),
            naf_code: naf_code.map(str::to_string),
            size_bucket: size_bucket.map(str::to_string),
            answers: serde_json::json!({}),
            enrichment: serde_json::json!({}),
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    #[test]
    fn load_ne_panique_pas_et_contient_les_entrees() {
        let map = load();
        assert_eq!(map.len(), 45, "45 croisements NAF x tranche attendus");
        assert!(map.contains_key("J|ME"));
    }

    #[test]
    fn median_scores_j_me_coherent_avec_le_doc() {
        let m = median_scores("J", "ME").expect("J/ME doit exister");
        assert_eq!(m.strategy, 50.0);
        assert_eq!(m.data, 55.0);
        assert_eq!(m.infrastructure, 60.0);
        assert_eq!(m.talent, 50.0);
        assert_eq!(m.governance, 40.0);
        assert_eq!(m.culture, 55.0);
    }

    #[test]
    fn median_scores_section_inconnue_renvoie_none() {
        assert!(median_scores("ZZ", "ME").is_none());
    }

    #[test]
    fn naf_section_from_code_mappe_la_division() {
        assert_eq!(naf_section_from_code("62.01Z"), Some('J'));
        assert_eq!(naf_section_from_code("4321A"), Some('F'));
        assert_eq!(naf_section_from_code("64.19Z"), Some('K'));
        assert_eq!(naf_section_from_code("abc"), None);
        assert_eq!(naf_section_from_code(""), None);
    }

    #[test]
    fn median_scores_for_match_et_degradation() {
        let a = sample_assessment(Some("62.01Z"), Some("ME"));
        assert!(median_scores_for(&a).is_some());

        let sans_naf = sample_assessment(None, Some("ME"));
        assert!(median_scores_for(&sans_naf).is_none());

        let sans_taille = sample_assessment(Some("62.01Z"), None);
        assert!(median_scores_for(&sans_taille).is_none());
    }

    // --- Integrite du seed (donnee hand-authored) ---------------------------

    /// Les 5 tranches d'effectif INSEE attendues dans le benchmark V1.
    const EXPECTED_BUCKETS: [&str; 5] = ["TPE", "PE", "ME", "ETI", "GE"];

    /// Les 9 sections NAF "focus" documentees dans BENCHMARK_DATA.md.
    const EXPECTED_SECTIONS: [&str; 9] = ["C", "F", "G", "H", "J", "K", "M", "N", "Q"];

    /// Pour chaque entree et chaque dimension (global + 6 piliers), on verifie
    /// que les percentiles sont strictement croissants p25 < p50 < p75 et
    /// bornes dans [0, 100]. Ce test attrape une faute de frappe dans le JSON.
    #[test]
    fn seed_percentiles_strictement_monotones_et_bornes() {
        let map = load();
        for (key, bm) in map.iter() {
            let s = &bm.scores;
            let dims: [(&str, &Percentiles); 7] = [
                ("global", &s.global),
                ("strategy", &s.strategy),
                ("data", &s.data),
                ("infrastructure", &s.infrastructure),
                ("talent", &s.talent),
                ("governance", &s.governance),
                ("culture", &s.culture),
            ];
            for (dim, p) in dims {
                assert!(
                    p.p25 >= 0.0 && p.p75 <= 100.0,
                    "{key}/{dim}: percentiles hors bornes [0,100] (p25={}, p75={})",
                    p.p25,
                    p.p75
                );
                assert!(
                    p.p25 < p.p50,
                    "{key}/{dim}: p25 ({}) doit etre strictement inferieur a p50 ({})",
                    p.p25,
                    p.p50
                );
                assert!(
                    p.p50 < p.p75,
                    "{key}/{dim}: p50 ({}) doit etre strictement inferieur a p75 ({})",
                    p.p50,
                    p.p75
                );
            }
        }
    }

    /// On verifie qu'on a exactement les 9 sections focus x 5 tranches = 45
    /// cles uniques, sans doublon ni trou. Le champ interne naf_section /
    /// size_bucket de chaque entree doit aussi correspondre a sa cle.
    #[test]
    fn seed_couvre_les_45_croisements_attendus_sans_trou() {
        let map = load();
        assert_eq!(map.len(), 45, "45 croisements attendus");

        for section in EXPECTED_SECTIONS {
            for bucket in EXPECTED_BUCKETS {
                let key = format!("{section}|{bucket}");
                let bm = map
                    .get(&key)
                    .unwrap_or_else(|| panic!("cle manquante dans le seed: {key}"));
                // La cle est derivee des champs internes: ils doivent concorder,
                // sinon un lookup correct pointerait vers la mauvaise entree.
                assert_eq!(bm.naf_section, section, "naf_section incoherent pour {key}");
                assert_eq!(bm.size_bucket, bucket, "size_bucket incoherent pour {key}");
            }
        }
    }

    /// Le sample_size de chaque entree doit etre strictement positif: une
    /// valeur a zero trahirait une entree fantome ou une faute de frappe.
    #[test]
    fn seed_sample_size_strictement_positif() {
        let map = load();
        for (key, bm) in map.iter() {
            assert!(
                bm.sample_size > 0,
                "{key}: sample_size doit etre strictement positif"
            );
        }
    }

    // --- naf_section_from_code: divisions limites et formes de code ---------

    #[test]
    fn naf_section_from_code_couvre_les_divisions_limites() {
        // Bornes basses/hautes de plusieurs sections du mapping INSEE rev. 2.
        assert_eq!(
            naf_section_from_code("01.11Z"),
            Some('A'),
            "division 01 -> A"
        );
        assert_eq!(
            naf_section_from_code("33.20A"),
            Some('C'),
            "division 33 -> C (borne haute industrie)"
        );
        assert_eq!(
            naf_section_from_code("35.11Z"),
            Some('D'),
            "division 35 -> D"
        );
        assert_eq!(
            naf_section_from_code("47.11F"),
            Some('G'),
            "division 47 -> G"
        );
        assert_eq!(
            naf_section_from_code("99.00Z"),
            Some('U'),
            "division 99 -> U"
        );
        assert_eq!(
            naf_section_from_code("84.11Z"),
            Some('O'),
            "division 84 -> O"
        );
        assert_eq!(
            naf_section_from_code("68.20B"),
            Some('L'),
            "division 68 -> L"
        );

        // Division 34 n'existe pas en NAF rev. 2: doit retourner None.
        assert_eq!(
            naf_section_from_code("34.00Z"),
            None,
            "division 34 inexistante -> None"
        );
        // Division 04 n'existe pas (trou entre A et B).
        assert_eq!(
            naf_section_from_code("04.00Z"),
            None,
            "division 04 inexistante -> None"
        );
        // Division 00 invalide.
        assert_eq!(naf_section_from_code("00.00Z"), None, "division 00 -> None");
    }

    #[test]
    fn naf_section_from_code_accepte_plusieurs_formes() {
        // Avec point et suffixe lettre.
        assert_eq!(naf_section_from_code("62.01Z"), Some('J'));
        // Sans point.
        assert_eq!(naf_section_from_code("6201Z"), Some('J'));
        // Division seule, deux chiffres.
        assert_eq!(naf_section_from_code("62"), Some('J'));
        // Un seul chiffre: insuffisant pour identifier une division -> None.
        assert_eq!(naf_section_from_code("6"), None);
    }

    // --- median_scores: distinction global vs piliers, 2e point, determinisme

    /// Le retour de median_scores doit etre les 6 piliers, pas la dimension
    /// global. A J/ME, global.p50 = 52 n'apparait dans aucun pilier retourne,
    /// ce qui garantit qu'on ne confond pas les deux.
    #[test]
    fn median_scores_retourne_les_piliers_pas_le_global() {
        let m = median_scores("J", "ME").expect("J/ME doit exister");
        let p50_global = 52.0_f32;
        assert_ne!(m.strategy, p50_global);
        assert_ne!(m.data, p50_global);
        assert_ne!(m.infrastructure, p50_global);
        assert_ne!(m.talent, p50_global);
        assert_ne!(m.governance, p50_global);
        assert_ne!(m.culture, p50_global);
    }

    /// Deuxieme point connu, distinct de J/ME, pour ne pas dependre d'une
    /// seule entree. Valeurs lues dans data/benchmarks.json (C / TPE).
    #[test]
    fn median_scores_c_tpe_coherent_avec_le_seed() {
        let m = median_scores("C", "TPE").expect("C/TPE doit exister");
        assert_eq!(m.strategy, 36.0);
        assert_eq!(m.data, 41.0);
        assert_eq!(m.infrastructure, 46.0);
        assert_eq!(m.talent, 36.0);
        assert_eq!(m.governance, 26.0);
        assert_eq!(m.culture, 41.0);
    }

    /// Le cache OnceLock doit rendre median_scores deterministe entre appels.
    #[test]
    fn median_scores_est_deterministe() {
        let a = median_scores("M", "ETI").expect("M/ETI doit exister");
        let b = median_scores("M", "ETI").expect("M/ETI doit exister");
        assert_eq!(a.strategy, b.strategy);
        assert_eq!(a.data, b.data);
        assert_eq!(a.infrastructure, b.infrastructure);
        assert_eq!(a.talent, b.talent);
        assert_eq!(a.governance, b.governance);
        assert_eq!(a.culture, b.culture);
    }

    /// Contrat de casse: les cles du seed sont en majuscules. Un lookup en
    /// minuscules ne matche pas et renvoie None (graceful degradation), il n'y
    /// a pas de normalisation cote prod. Ce test documente ce contrat reel.
    #[test]
    fn median_scores_est_sensible_a_la_casse() {
        assert!(
            median_scores("j", "me").is_none(),
            "les cles sont en majuscules, le lookup est sensible a la casse"
        );
        assert!(median_scores("J", "me").is_none());
        assert!(median_scores("j", "ME").is_none());
        // La forme canonique en majuscules matche bien.
        assert!(median_scores("J", "ME").is_some());
    }
}
