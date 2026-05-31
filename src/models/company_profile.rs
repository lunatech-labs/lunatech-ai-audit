//! Faits entreprise consolides, derives de l'Assessment.
//!
//! Module pur (aucun I/O, aucune dependance Typst ni Axum), place sous `models`
//! pour etre partage par le rapport (spec 10) et le questionnaire (spec 09).

use serde::Serialize;
use serde_json::Value;

use crate::models::Assessment;

/// Bornes de plausibilite pour une annee de creation lue dans l'enrichment.
/// Filtre les valeurs aberrantes (annee nulle ou hors de toute realite INSEE)
/// avant tout cast en `u16` et tout calcul d'age (graceful degradation).
const MIN_PLAUSIBLE_YEAR: u64 = 1700;
const MAX_PLAUSIBLE_YEAR: u64 = 2200;

/// Longueur maximale (en CARACTERES, pas en octets) de l'adresse exposee.
/// Au-dela, l'adresse est tronquee proprement cote Rust avant d'arriver au
/// template Typst, dont `str.slice`/`str.len` operent sur des octets UTF-8 et
/// paniqueraient au milieu d'un caractere accentue (frequent en adresse FR).
/// La troncature Rust passe par `chars()`, donc jamais de panic de frontiere.
const MAX_ADDRESS_CHARS: usize = 70;

/// Faits entreprise consolides, derives des colonnes persistees en priorite
/// puis du blob `enrichment` en repli. Pure, sans I/O, partageable entre le
/// rapport (spec 10) et le questionnaire (spec 09).
#[derive(Debug, Clone, Serialize)]
pub struct CompanyProfile {
    /// Raison sociale, toujours presente (colonne `company_name` obligatoire).
    pub company_name: String,
    /// SIREN, toujours present (colonne obligatoire).
    pub siren: String,
    /// Libelle lisible du secteur NAF, `None` si code absent partout.
    pub naf_label: Option<String>,
    /// Libelle lisible de la tranche d'effectif, `None` si absent partout.
    pub size_label: Option<String>,
    /// Annee de creation (enrichment uniquement, pas de colonne dediee).
    pub created_year: Option<u16>,
    /// Age en annees, calcule depuis `created_year`, `None` si annee absente.
    pub age_years: Option<u16>,
    /// Phrase de contexte courte reliant l'age a la maturite, `None` si age absent.
    pub age_context: Option<String>,
    /// Adresse du siege (enrichment uniquement), `None` si absente.
    pub address: Option<String>,
}

/// Derive le profil entreprise depuis l'`Assessment`.
///
/// Priorite stricte par champ (voir plan, section "Ordre de priorite par
/// champ") : colonnes persistees de l'`Assessment`, puis repli en cascade sur le
/// blob `enrichment` (sous-objets `sirene` puis `company`). `company_name` et
/// `siren` (colonnes obligatoires) sont toujours remplis ; tout le reste est
/// optionnel et omis proprement si la donnee manque partout.
///
/// Lecture STRICTEMENT defensive du JSON : `serde_json::Value::get` / `as_str` /
/// `as_u64`, jamais `from_value` sur la struct complete, jamais de unwrap. Une
/// cle absente, un `null` ou un type inattendu retombe en `None` sans panic
/// (graceful degradation, conventions CLAUDE.md).
///
/// `current_year` est injecte en parametre pour garder la fonction pure et
/// deterministe (testable sans dependre de l'horloge). Il sert au calcul de
/// `age_years` et `age_context`.
pub fn derive(assessment: &Assessment, current_year: u16) -> CompanyProfile {
    let enrichment = &assessment.enrichment;

    // naf_label : colonne prioritaire, repli enrichment.sirene puis .company.
    let naf_code = assessment
        .naf_code
        .clone()
        .or_else(|| read_str(enrichment, "sirene", "naf_code"))
        .or_else(|| read_str(enrichment, "company", "naf_code"));
    let naf_label = naf_code.as_deref().map(naf_label);

    // size_label : colonne prioritaire, repli enrichment.sirene puis .company.
    let size_bucket = assessment
        .size_bucket
        .clone()
        .or_else(|| read_str(enrichment, "sirene", "size_bucket"))
        .or_else(|| read_str(enrichment, "company", "size_bucket"));
    let size_label = size_bucket.as_deref().map(size_label);

    // created_year : pas de colonne, repli enrichment.sirene puis .company.
    let created_year = read_year(enrichment, "sirene", "created_year")
        .or_else(|| read_year(enrichment, "company", "created_year"));

    // address : pas de colonne, repli enrichment.company puis .sirene. Bornee
    // sur les caracteres avant exposition pour que la couverture Typst puisse
    // l'afficher telle quelle, sans aucune troncature octet (cf. BLOCK-01).
    let address = read_str(enrichment, "company", "address")
        .or_else(|| read_str(enrichment, "sirene", "address"))
        .map(|a| truncate_address(&a));

    // age_years : difference positive uniquement, sinon None (cf. PUBLIC_DATA_SOURCES.md,
    // section 1 : l'age entreprise influence la maturite organisationnelle).
    // Une annee future (donnee publique incoherente) est traitee comme absente :
    // pas d'age negatif, omission propre.
    let age_years = created_year.and_then(|year| current_year.checked_sub(year));
    let age_context = age_years.map(age_context_label);

    CompanyProfile {
        company_name: assessment.company_name.clone(),
        siren: assessment.siren.clone(),
        naf_label,
        size_label,
        created_year,
        age_years,
        age_context,
        address,
    }
}

/// Lit une chaine non vide a un chemin (sous-objet, champ) du blob `enrichment`.
/// Cle absente, `null` ou type non chaine retombent en `None` (lecture defensive).
fn read_str(enrichment: &Value, source: &str, field: &str) -> Option<String> {
    enrichment
        .get(source)?
        .get(field)?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Lit une annee de creation a un chemin (sous-objet, champ) du blob `enrichment`.
/// Lit comme `u64` puis caste en `u16` apres controle de plausibilite ; toute
/// valeur absente, non numerique ou hors plage retombe en `None`.
fn read_year(enrichment: &Value, source: &str, field: &str) -> Option<u16> {
    let year = enrichment.get(source)?.get(field)?.as_u64()?;
    if (MIN_PLAUSIBLE_YEAR..=MAX_PLAUSIBLE_YEAR).contains(&year) {
        Some(year as u16)
    } else {
        None
    }
}

/// Borne une adresse a `MAX_ADDRESS_CHARS` caracteres, en suffixant " ..." si
/// elle depasse. Decoupe sur les `char` (jamais au milieu d'un codepoint UTF-8),
/// donc sans panic possible, contrairement a un `slice` sur octets cote Typst.
/// Une adresse deja courte est retournee inchangee (pas de suffixe).
fn truncate_address(address: &str) -> String {
    if address.chars().count() <= MAX_ADDRESS_CHARS {
        return address.to_string();
    }
    let mut truncated = address.chars().take(MAX_ADDRESS_CHARS).collect::<String>();
    truncated.push_str(" ...");
    truncated
}

/// Phrase de contexte courte et sobre reliant l'age a la maturite organisationnelle
/// (source : `specs/00-foundations/PUBLIC_DATA_SOURCES.md`, section 1). Purement
/// descriptive, aucun impact sur le scoring. Cas `0` an formule proprement.
fn age_context_label(age_years: u16) -> String {
    match age_years {
        0 => "Entreprise creee cette annee.".to_string(),
        1 => "Entreprise creee il y a 1 an.".to_string(),
        n => format!("Entreprise creee il y a {} ans.", n),
    }
}

/// Libellé FR du secteur déduit du code NAF, via sa section (lettre A a U).
/// Noms des sections selon la nomenclature INSEE NAF rev. 2. Repli sur le code
/// brut si la section ne peut pas être déterminée (graceful degradation).
pub(crate) fn naf_label(naf_code: &str) -> String {
    let section = match crate::scoring::benchmark::naf_section_from_code(naf_code) {
        Some(s) => s,
        None => return naf_code.to_string(),
    };
    let label = match section {
        'A' => "Agriculture, sylviculture et pêche",
        'B' => "Industries extractives",
        'C' => "Industrie manufacturière",
        'D' => "Production et distribution d'électricité et de gaz",
        'E' => "Eau, assainissement et gestion des déchets",
        'F' => "Construction",
        'G' => "Commerce et réparation d'automobiles",
        'H' => "Transports et entreposage",
        'I' => "Hébergement et restauration",
        'J' => "Information et communication",
        'K' => "Activités financières et d'assurance",
        'L' => "Activités immobilières",
        'M' => "Activités spécialisées, scientifiques et techniques",
        'N' => "Activités de services administratifs et de soutien",
        'O' => "Administration publique",
        'P' => "Enseignement",
        'Q' => "Santé humaine et action sociale",
        'R' => "Arts, spectacles et activités récréatives",
        'S' => "Autres activités de services",
        'T' => "Activités des ménages en tant qu'employeurs",
        'U' => "Activités extra-territoriales",
        _ => return naf_code.to_string(),
    };
    label.to_string()
}

/// Libellé FR lisible d'une tranche d'effectif (codes INSEE simplifiés).
/// Repli sur le code brut si la tranche est inconnue (graceful degradation).
pub(crate) fn size_label(bucket: &str) -> String {
    match bucket {
        "TPE" => "Très petite entreprise".to_string(),
        "PE" => "Petite entreprise".to_string(),
        "ME" => "Moyenne entreprise".to_string(),
        "ETI" => "Entreprise de taille intermédiaire".to_string(),
        "GE" => "Grande entreprise".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construit un `Assessment` minimal pour les tests de derivation.
    fn minimal_assessment() -> Assessment {
        Assessment {
            id: "test-id".to_string(),
            siren: "123456789".to_string(),
            company_name: "Acme SARL".to_string(),
            naf_code: None,
            size_bucket: None,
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
    fn derive_remplit_les_colonnes_obligatoires_et_le_reste_a_none() {
        let assessment = minimal_assessment();

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.company_name, "Acme SARL");
        assert_eq!(profile.siren, "123456789");
        assert_eq!(profile.naf_label, None);
        assert_eq!(profile.size_label, None);
        assert_eq!(profile.created_year, None);
        assert_eq!(profile.age_years, None);
        assert_eq!(profile.age_context, None);
        assert_eq!(profile.address, None);
    }

    #[test]
    fn naf_label_mappe_la_section_vers_le_libelle_fr() {
        assert_eq!(naf_label("6201Z"), "Information et communication");
        assert_eq!(naf_label("01.11Z"), "Agriculture, sylviculture et pêche");
    }

    #[test]
    fn naf_label_replie_sur_le_code_brut_si_section_inconnue() {
        assert_eq!(naf_label("ZZZ"), "ZZZ");
    }

    #[test]
    fn size_label_mappe_les_tranches_connues() {
        assert_eq!(size_label("TPE"), "Très petite entreprise");
        assert_eq!(size_label("PE"), "Petite entreprise");
        assert_eq!(size_label("ME"), "Moyenne entreprise");
        assert_eq!(size_label("ETI"), "Entreprise de taille intermédiaire");
        assert_eq!(size_label("GE"), "Grande entreprise");
    }

    #[test]
    fn size_label_replie_sur_le_code_brut_si_inconnu() {
        assert_eq!(size_label("XYZ"), "XYZ");
    }

    /// Construit un `Assessment` avec colonnes et enrichment personnalises.
    fn assessment_with(
        naf_code: Option<&str>,
        size_bucket: Option<&str>,
        enrichment: serde_json::Value,
    ) -> Assessment {
        Assessment {
            naf_code: naf_code.map(String::from),
            size_bucket: size_bucket.map(String::from),
            enrichment,
            ..minimal_assessment()
        }
    }

    // --- T-10-03 : derivation avec repli defensif ---

    #[test]
    fn colonne_prime_sur_enrichment_pour_naf_et_taille() {
        let enrichment = serde_json::json!({
            "sirene": { "naf_code": "0111Z", "size_bucket": "GE" }
        });
        let assessment = assessment_with(Some("6201Z"), Some("PE"), enrichment);

        let profile = derive(&assessment, 2026);

        // La colonne (6201Z / PE) doit gagner sur l'enrichment (0111Z / GE).
        assert_eq!(
            profile.naf_label.as_deref(),
            Some("Information et communication")
        );
        assert_eq!(profile.size_label.as_deref(), Some("Petite entreprise"));
    }

    #[test]
    fn repli_enrichment_quand_colonne_absente() {
        let enrichment = serde_json::json!({
            "sirene": { "naf_code": "6201Z", "size_bucket": "PE" }
        });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(
            profile.naf_label.as_deref(),
            Some("Information et communication")
        );
        assert_eq!(profile.size_label.as_deref(), Some("Petite entreprise"));
    }

    #[test]
    fn repli_en_cascade_sirene_puis_company() {
        // sirene n'a pas les champs, company les porte : on descend au second repli.
        let enrichment = serde_json::json!({
            "sirene": {},
            "company": { "naf_code": "6201Z", "size_bucket": "PE" }
        });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(
            profile.naf_label.as_deref(),
            Some("Information et communication")
        );
        assert_eq!(profile.size_label.as_deref(), Some("Petite entreprise"));
    }

    #[test]
    fn omission_none_si_absent_partout() {
        let assessment = assessment_with(None, None, serde_json::json!({}));

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.naf_label, None);
        assert_eq!(profile.size_label, None);
        assert_eq!(profile.created_year, None);
        assert_eq!(profile.address, None);
    }

    #[test]
    fn created_year_repli_cascade_sirene_puis_company() {
        let enrichment = serde_json::json!({
            "sirene": {},
            "company": { "created_year": 2015 }
        });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.created_year, Some(2015));
    }

    #[test]
    fn address_priorite_company_puis_sirene() {
        let enrichment = serde_json::json!({
            "company": { "address": "1 rue de la Paix, 75002 Paris" },
            "sirene": { "address": "autre adresse" }
        });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(
            profile.address.as_deref(),
            Some("1 rue de la Paix, 75002 Paris")
        );
    }

    #[test]
    fn adresse_longue_accentuee_est_tronquee_sans_panic() {
        // Adresse > 70 caracteres truffee d'accents : la troncature octet cote
        // Typst paniquerait, la troncature char cote Rust doit etre sure.
        let longue = "Rue de l'Hotel de Ville é ".repeat(4);
        assert!(longue.chars().count() > MAX_ADDRESS_CHARS);
        let enrichment = serde_json::json!({ "company": { "address": longue } });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        let address = profile.address.expect("adresse presente");
        // Bornee aux N premiers caracteres plus le suffixe " ...".
        assert!(address.chars().count() <= MAX_ADDRESS_CHARS + 4);
        assert!(address.ends_with(" ..."));
        // La chaine reste un UTF-8 valide (garanti par le type String en Rust).
        assert!(address.is_char_boundary(address.len()));
    }

    #[test]
    fn adresse_courte_n_est_pas_tronquee() {
        let enrichment =
            serde_json::json!({ "company": { "address": "1 rue de la Paix, 75002 Paris" } });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(
            profile.address.as_deref(),
            Some("1 rue de la Paix, 75002 Paris")
        );
        assert!(!profile.address.unwrap().ends_with("..."));
    }

    #[test]
    fn types_inattendus_ne_paniquent_pas() {
        // sirene est une chaine, company.created_year n'est pas un nombre.
        let enrichment = serde_json::json!({
            "sirene": "texte",
            "company": { "created_year": "abc", "naf_code": 42 }
        });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.naf_label, None);
        assert_eq!(profile.size_label, None);
        assert_eq!(profile.created_year, None);
        assert_eq!(profile.age_years, None);
    }

    #[test]
    fn enrichment_scalaire_ne_panique_pas() {
        let assessment = assessment_with(None, None, serde_json::json!(42));

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.company_name, "Acme SARL");
        assert_eq!(profile.naf_label, None);
        assert_eq!(profile.created_year, None);
        assert_eq!(profile.address, None);
    }

    #[test]
    fn enrichment_vide_ne_remplit_que_colonnes_obligatoires() {
        let assessment = assessment_with(None, None, serde_json::json!({}));

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.company_name, "Acme SARL");
        assert_eq!(profile.siren, "123456789");
        assert_eq!(profile.naf_label, None);
        assert_eq!(profile.size_label, None);
        assert_eq!(profile.created_year, None);
        assert_eq!(profile.age_years, None);
        assert_eq!(profile.age_context, None);
        assert_eq!(profile.address, None);
    }

    // --- T-10-04 : age et contexte ---

    #[test]
    fn annee_presente_donne_age_et_contexte() {
        let enrichment = serde_json::json!({ "sirene": { "created_year": 2010 } });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.created_year, Some(2010));
        assert_eq!(profile.age_years, Some(16));
        assert_eq!(
            profile.age_context.as_deref(),
            Some("Entreprise creee il y a 16 ans.")
        );
    }

    #[test]
    fn annee_future_donne_age_et_contexte_none() {
        let enrichment = serde_json::json!({ "sirene": { "created_year": 2030 } });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        // created_year reste lisible, mais pas d'age negatif.
        assert_eq!(profile.created_year, Some(2030));
        assert_eq!(profile.age_years, None);
        assert_eq!(profile.age_context, None);
    }

    #[test]
    fn age_zero_est_formule_proprement() {
        let enrichment = serde_json::json!({ "sirene": { "created_year": 2026 } });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(profile.age_years, Some(0));
        assert_eq!(
            profile.age_context.as_deref(),
            Some("Entreprise creee cette annee.")
        );
    }

    #[test]
    fn age_un_an_au_singulier() {
        let enrichment = serde_json::json!({ "sirene": { "created_year": 2025 } });
        let assessment = assessment_with(None, None, enrichment);

        let profile = derive(&assessment, 2026);

        assert_eq!(
            profile.age_context.as_deref(),
            Some("Entreprise creee il y a 1 an.")
        );
    }

    #[test]
    fn age_context_sans_em_dash() {
        for year in [2026u16, 2025, 2010, 1900] {
            let enrichment = serde_json::json!({ "sirene": { "created_year": year } });
            let assessment = assessment_with(None, None, enrichment);

            let profile = derive(&assessment, 2026);

            if let Some(context) = profile.age_context {
                assert!(
                    !context.contains('\u{2014}'),
                    "age_context ne doit pas contenir d'em dash : {}",
                    context
                );
            }
        }
    }
}
