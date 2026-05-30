//! Lookup percentile dans le benchmark sectoriel.
//!
//! Charge data/benchmarks.json au démarrage et expose une fonction `percentile(naf, size, score)`.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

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

static BENCHMARKS: OnceLock<HashMap<String, Benchmark>> = OnceLock::new();

pub fn load() -> &'static HashMap<String, Benchmark> {
    BENCHMARKS.get_or_init(|| {
        let raw = std::fs::read_to_string("data/benchmarks.json")
            .expect("data/benchmarks.json introuvable");
        let file: BenchmarkFile = serde_json::from_str(&raw).expect("benchmarks.json invalide");
        file.benchmarks
            .into_iter()
            .map(|b| (format!("{}|{}", b.naf_section, b.size_bucket), b))
            .collect()
    })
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
