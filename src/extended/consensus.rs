//! Scoring de consensus multi-repondants.
//!
//! A partir des reponses d'une campagne (chacune rattachee a un `Role`), on
//! calcule, par dimension Cisco couverte par le questionnaire invite raccourci
//! (Strategie, Talent, Culture, voir `questionnaire.rs`) :
//!
//! - la moyenne des scores des repondants (echelle 0 a 100, alignee sur le solo
//!   via `scoring::dimensions::from_answers`, donc directement comparable),
//! - l'ecart-type entre repondants, indicateur de consensus,
//! - l'agregat par role (moyenne par dimension de chaque profil present), pour
//!   la carte de chaleur et les zones de friction,
//! - le top 3 des zones de friction = dimensions ou l'ecart entre profils
//!   (max moins min des moyennes par role) est le plus eleve.
//!
//! Choix de l'ecart-type : ECART-TYPE D'ECHANTILLON (correction de Bessel, n-1)
//! des que n > 1, sinon 0. Justification : les repondants d'une campagne sont un
//! echantillon de la population de l'entreprise, pas la population entiere ;
//! n-1 corrige le biais d'estimation a faible effectif. A n=1 il n'y a aucune
//! dispersion observable, on renvoie 0.
//!
//! Faible n assume : une campagne demarre a 3 repondants (AC #7). On expose
//! `sample_size` et `low_sample_warning` (vrai sous `MIN_ROBUST_SAMPLE`) pour
//! que le rapport signale que l'ecart-type est indicatif, pas inferentiel.
//!
//! Fonctions PURES (entree `&[ExtendedResponse]`, sortie `ConsensusScores`),
//! testables sans base. Voir `specs/02-multi-respondent/plan.md`, section
//! "Scoring de consensus", et `specs/00-foundations/SCORING.md` (gap perception
//! transpose entre profils, Sopra Steria 2025 : 21 points dirigeants vs managers).

use std::collections::HashMap;

use crate::extended::invitation::Role;
use crate::extended::questionnaire::Dimension;
use crate::extended::response::ExtendedResponse;
use crate::scoring::dimensions::from_answers;

/// Seuil en deca duquel l'ecart-type est juge peu robuste statistiquement.
///
/// A 3 repondants ou moins, la dispersion observee est indicative, pas
/// inferentielle. Le rapport affiche un avertissement (voir le risque qualite
/// de la spec). Documente dans le plan, section "Scoring de consensus".
pub const MIN_ROBUST_SAMPLE: usize = 4;

/// Dimensions effectivement couvertes par le questionnaire invite raccourci.
///
/// Le questionnaire invite ne porte que Strategie, Talent et Culture (AC #4).
/// Les autres piliers (Donnees, Infrastructure, Gouvernance) ne sont pas notes
/// par les invites : on ne fabrique pas de score de consensus pour eux.
const COVERED_DIMENSIONS: [Dimension; 3] =
    [Dimension::Strategy, Dimension::Talent, Dimension::Culture];

/// Consensus d'une dimension couverte : moyenne et ecart-type entre repondants.
#[derive(Debug, Clone, PartialEq)]
pub struct DimensionConsensus {
    pub dimension: Dimension,
    /// Moyenne des scores des repondants sur cette dimension (0 a 100).
    pub mean: f32,
    /// Ecart-type d'echantillon (n-1) entre repondants. 0 si un seul repondant.
    pub ecart_type: f32,
}

/// Score moyen d'un role sur une dimension donnee, pour la heatmap.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleDimensionScore {
    pub role: Role,
    pub dimension: Dimension,
    /// Moyenne du score des repondants de ce role sur cette dimension (0 a 100).
    pub mean: f32,
}

/// Zone de friction : dimension ou les profils divergent le plus.
///
/// L'ecart est `max moins min` des moyennes par role presentes sur la
/// dimension. C'est la transposition multi-repondant du gap perception du solo
/// (`SCORING.md`), appliquee entre profils plutot qu'entre declaratif et
/// signaux externes.
#[derive(Debug, Clone, PartialEq)]
pub struct Friction {
    pub dimension: Dimension,
    /// Ecart absolu entre le role le plus haut et le role le plus bas.
    pub gap: f32,
    /// Role notant le plus haut sur cette dimension.
    pub highest_role: Role,
    /// Role notant le plus bas sur cette dimension.
    pub lowest_role: Role,
}

/// Resultat complet du scoring de consensus d'une campagne.
#[derive(Debug, Clone, PartialEq)]
pub struct ConsensusScores {
    /// Moyenne et ecart-type par dimension couverte.
    pub par_dimension: Vec<DimensionConsensus>,
    /// Agregat par (role, dimension) : moyenne du role sur la dimension.
    pub par_role: Vec<RoleDimensionScore>,
    /// Top 3 des zones de friction (les 3 plus grands ecarts inter-roles).
    /// Peut contenir moins de 3 entrees si moins de dimensions exploitables.
    pub frictions: Vec<Friction>,
    /// Nombre total de repondants pris en compte.
    pub sample_size: usize,
    /// Vrai si l'echantillon est trop faible pour un ecart-type robuste.
    pub low_sample_warning: bool,
}

/// Calcule les scores de consensus a partir des reponses d'une campagne.
///
/// Fonction pure : meme entree, meme sortie. Aucun acces base. Le score d'un
/// repondant est calcule par `scoring::dimensions::from_answers` sur son JSON
/// de reponses, ce qui garantit l'alignement d'echelle avec le solo. Seules les
/// dimensions reellement couvertes (Strategie, Talent, Culture) sont retournees.
/// Une campagne vide renvoie un resultat de taille zero, sans panic.
pub fn compute_consensus(responses: &[ExtendedResponse]) -> ConsensusScores {
    let sample_size = responses.len();

    // Score par dimension et par repondant, calcule une seule fois.
    let scored: Vec<(Role, HashMap<Dimension, f32>)> = responses
        .iter()
        .map(|r| (r.role, dimension_scores(r)))
        .collect();

    let mut par_dimension = Vec::with_capacity(COVERED_DIMENSIONS.len());
    let mut par_role = Vec::new();
    let mut frictions = Vec::new();

    for dim in COVERED_DIMENSIONS {
        // Tous les scores de cette dimension, tous roles confondus.
        let valeurs: Vec<f32> = scored.iter().map(|(_, s)| s[&dim]).collect();
        if valeurs.is_empty() {
            continue;
        }
        let mean = moyenne(&valeurs);
        let ecart_type = ecart_type_echantillon(&valeurs);
        par_dimension.push(DimensionConsensus {
            dimension: dim,
            mean,
            ecart_type,
        });

        // Moyenne par role present sur la dimension (pour la heatmap).
        let moyennes_role = moyennes_par_role(&scored, dim);
        for (role, m) in &moyennes_role {
            par_role.push(RoleDimensionScore {
                role: *role,
                dimension: dim,
                mean: *m,
            });
        }

        // Friction : ecart max moins min des moyennes par role.
        if let Some(friction) = friction_de_dimension(dim, &moyennes_role) {
            frictions.push(friction);
        }
    }

    // Top 3 frictions par ecart decroissant.
    frictions.sort_by(|a, b| {
        b.gap
            .partial_cmp(&a.gap)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    frictions.truncate(3);

    ConsensusScores {
        par_dimension,
        par_role,
        frictions,
        sample_size,
        low_sample_warning: sample_size < MIN_ROBUST_SAMPLE,
    }
}

/// Score des dimensions couvertes pour une reponse, via le scoring solo.
///
/// On reutilise `from_answers` (meme bareme que le solo) puis on ne retient que
/// les dimensions reellement notees par le questionnaire invite. Les dimensions
/// non couvertes sont absentes de la map (et donc jamais agregees).
fn dimension_scores(response: &ExtendedResponse) -> HashMap<Dimension, f32> {
    let d = from_answers(&response.answers);
    let mut map = HashMap::with_capacity(COVERED_DIMENSIONS.len());
    map.insert(Dimension::Strategy, d.strategy);
    map.insert(Dimension::Talent, d.talent);
    map.insert(Dimension::Culture, d.culture);
    map
}

/// Moyenne arithmetique. Renvoie 0 sur une tranche vide (jamais appele ainsi
/// ici, mais defensif).
fn moyenne(valeurs: &[f32]) -> f32 {
    if valeurs.is_empty() {
        0.0
    } else {
        valeurs.iter().sum::<f32>() / valeurs.len() as f32
    }
}

/// Ecart-type d'echantillon (correction de Bessel, denominateur n-1).
///
/// Renvoie 0 si n <= 1 : aucune dispersion observable a un seul point. Pour
/// n > 1, racine de la somme des carres des ecarts a la moyenne divisee par
/// n-1. Calcul a la main, sans crate de stats (operation triviale).
fn ecart_type_echantillon(valeurs: &[f32]) -> f32 {
    let n = valeurs.len();
    if n <= 1 {
        return 0.0;
    }
    let m = moyenne(valeurs);
    let somme_carres: f32 = valeurs.iter().map(|v| (v - m).powi(2)).sum();
    (somme_carres / (n as f32 - 1.0)).sqrt()
}

/// Moyenne par role present sur une dimension donnee.
///
/// Un role sans repondant est absent de la map renvoyee (pas de neutre force).
fn moyennes_par_role(
    scored: &[(Role, HashMap<Dimension, f32>)],
    dim: Dimension,
) -> HashMap<Role, f32> {
    let mut sommes: HashMap<Role, (f32, u32)> = HashMap::new();
    for (role, scores) in scored {
        if let Some(v) = scores.get(&dim) {
            let entry = sommes.entry(*role).or_insert((0.0, 0));
            entry.0 += *v;
            entry.1 += 1;
        }
    }
    sommes
        .into_iter()
        .map(|(role, (somme, n))| (role, somme / n as f32))
        .collect()
}

/// Friction d'une dimension : ecart entre le role le plus haut et le plus bas.
///
/// Renvoie `None` si moins de deux roles sont presents (pas d'ecart possible).
fn friction_de_dimension(dim: Dimension, moyennes_role: &HashMap<Role, f32>) -> Option<Friction> {
    if moyennes_role.len() < 2 {
        return None;
    }
    let mut entries: Vec<(Role, f32)> = moyennes_role.iter().map(|(r, m)| (*r, *m)).collect();
    // Ordre stable et deterministe : par score puis par libelle de role.
    entries.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.as_str().cmp(b.0.as_str()))
    });
    let (lowest_role, lowest) = entries[0];
    let (highest_role, highest) = entries[entries.len() - 1];
    Some(Friction {
        dimension: dim,
        gap: (highest - lowest).abs(),
        highest_role,
        lowest_role,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;

    /// Construit une reponse de test rattachee a un role, avec un JSON answers
    /// minimal. Le champ libre et les ids ne servent pas au scoring ici.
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

    /// Reponse dont le score Culture vaut exactement `culture` (slider q9 pur),
    /// les autres dimensions restant neutres faute de cles. Utile pour piloter
    /// une seule dimension dans un test. q9=1 donne 0, 3 donne 50, 5 donne 100.
    fn culture(role: Role, slider: i64) -> ExtendedResponse {
        reponse(role, json!({ "q9_culture": slider }))
    }

    #[test]
    fn trois_scores_identiques_donnent_un_ecart_type_nul() {
        // Trois repondants avec q9_culture=4 -> culture=75 pour chacun.
        let responses = vec![
            culture(Role::Decideur, 4),
            culture(Role::Manager, 4),
            culture(Role::Technique, 4),
        ];
        let c = compute_consensus(&responses);
        let dim = c
            .par_dimension
            .iter()
            .find(|d| d.dimension == Dimension::Culture)
            .expect("culture presente");
        assert_eq!(dim.mean, 75.0);
        assert_eq!(dim.ecart_type, 0.0, "trois scores egaux -> ecart-type nul");
    }

    #[test]
    fn ecart_type_echantillon_sur_jeu_connu_60_80_100() {
        // q9_culture 3/4/5 -> scores 50/75/100. Moyenne 75.
        // Ecarts: -25, 0, +25. Somme carres = 625 + 0 + 625 = 1250.
        // Variance echantillon = 1250 / (3 - 1) = 625. Ecart-type = 25.0.
        let responses = vec![
            culture(Role::Decideur, 3),
            culture(Role::Manager, 4),
            culture(Role::Technique, 5),
        ];
        let c = compute_consensus(&responses);
        let dim = c
            .par_dimension
            .iter()
            .find(|d| d.dimension == Dimension::Culture)
            .expect("culture");
        assert_eq!(dim.mean, 75.0);
        assert!(
            (dim.ecart_type - 25.0).abs() < 0.001,
            "ecart-type echantillon attendu 25.0, obtenu {}",
            dim.ecart_type
        );
    }

    #[test]
    fn moyenne_par_role_distincte() {
        // Deux decideurs (culture 0 et 50 -> moyenne 25) et un manager (100).
        let responses = vec![
            culture(Role::Decideur, 1), // 0
            culture(Role::Decideur, 3), // 50
            culture(Role::Manager, 5),  // 100
        ];
        let c = compute_consensus(&responses);
        let dec = c
            .par_role
            .iter()
            .find(|r| r.role == Role::Decideur && r.dimension == Dimension::Culture)
            .expect("decideur culture");
        let man = c
            .par_role
            .iter()
            .find(|r| r.role == Role::Manager && r.dimension == Dimension::Culture)
            .expect("manager culture");
        assert_eq!(dec.mean, 25.0, "moyenne des deux decideurs");
        assert_eq!(man.mean, 100.0);
    }

    #[test]
    fn friction_top_quand_un_role_diverge_nettement() {
        // Sur Culture : Decideur tres haut (100), terrain tres bas (0).
        // Sur Strategie et Talent les valeurs restent neutres et alignees.
        let responses = vec![
            reponse(
                Role::Decideur,
                json!({ "q9_culture": 5, "q3_stage": 3, "q7_talents": 3 }),
            ),
            reponse(
                Role::Manager,
                json!({ "q9_culture": 1, "q3_stage": 3, "q7_talents": 3 }),
            ),
            reponse(
                Role::Operationnel,
                json!({ "q9_culture": 1, "q3_stage": 3, "q7_talents": 3 }),
            ),
        ];
        let c = compute_consensus(&responses);
        assert!(!c.frictions.is_empty());
        let top = &c.frictions[0];
        assert_eq!(
            top.dimension,
            Dimension::Culture,
            "la dimension divergente doit etre en tete des frictions"
        );
        assert_eq!(top.highest_role, Role::Decideur);
        assert!(
            top.gap >= 99.0,
            "ecart attendu proche de 100, obtenu {}",
            top.gap
        );
    }

    #[test]
    fn low_sample_warning_vrai_a_trois_repondants() {
        let responses = vec![
            culture(Role::Decideur, 4),
            culture(Role::Manager, 4),
            culture(Role::Technique, 4),
        ];
        let c = compute_consensus(&responses);
        assert_eq!(c.sample_size, 3);
        assert!(c.low_sample_warning, "3 <= MIN_ROBUST_SAMPLE doit alerter");
    }

    #[test]
    fn low_sample_warning_faux_a_quatre_repondants() {
        let responses = vec![
            culture(Role::Decideur, 4),
            culture(Role::Manager, 4),
            culture(Role::Technique, 4),
            culture(Role::Operationnel, 4),
        ];
        let c = compute_consensus(&responses);
        assert_eq!(c.sample_size, 4);
        assert!(!c.low_sample_warning, "4 >= MIN_ROBUST_SAMPLE n'alerte pas");
    }

    #[test]
    fn frictions_bornees_a_trois() {
        // Cas riche : ecarts sur les trois dimensions couvertes, on garde 3 au plus.
        let responses = vec![
            reponse(
                Role::Decideur,
                json!({ "q9_culture": 5, "q3_stage": 5, "q7_talents": 5 }),
            ),
            reponse(
                Role::Operationnel,
                json!({ "q9_culture": 1, "q3_stage": 1, "q7_talents": 1 }),
            ),
        ];
        let c = compute_consensus(&responses);
        assert!(c.frictions.len() <= 3);
        // Frictions triees par ecart decroissant.
        for w in c.frictions.windows(2) {
            assert!(w[0].gap >= w[1].gap, "frictions triees decroissant");
        }
    }

    #[test]
    fn campagne_vide_ne_panique_pas() {
        let c = compute_consensus(&[]);
        assert_eq!(c.sample_size, 0);
        assert!(c.par_dimension.is_empty());
        assert!(c.frictions.is_empty());
        assert!(c.low_sample_warning);
    }
}
