//! Identité d'entreprise issue de l'enrichissement.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Company {
    pub siren: String,
    pub name: String,
    pub naf_code: Option<String>,
    pub size_bucket: Option<String>,
    pub website: Option<String>,
    pub address: Option<String>,
    pub created_year: Option<u16>,
    /// SIRET de l'etablissement de contexte choisi ou deduit (spec 12).
    ///
    /// L'audit reste evalue au niveau du SIREN ; ce SIRET ne sert qu'a fixer
    /// l'etablissement et l'adresse de contexte (en-tete de rapport). `None`
    /// quand seul le siege est connu sans choix explicite, et pour les anciens
    /// enregistrements anterieurs a la spec 12 : `#[serde(default)]` lit
    /// l'absence du champ comme `None`, garantissant la retrocompatibilite.
    #[serde(default)]
    pub context_siret: Option<String>,
    /// `true` si l'etablissement de contexte est le siege (cas par defaut).
    /// `None` quand l'etablissement de contexte n'est pas determine.
    #[serde(default)]
    pub context_is_siege: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::Company;

    /// Un blob `enrichment.company` anterieur a la spec 12 (sans les champs de
    /// contexte) doit rester desérialisable, les nouveaux champs valant `None`.
    #[test]
    fn deserialise_un_company_sans_contexte_etablissement() {
        let json = r#"{
            "siren": "552081317",
            "name": "Acme",
            "naf_code": "62.01Z",
            "size_bucket": "ETI",
            "website": null,
            "address": "1 rue de la Paix, Paris",
            "created_year": 1998
        }"#;

        let company: Company = serde_json::from_str(json).expect("ancien blob lisible");
        assert_eq!(company.siren, "552081317");
        assert_eq!(company.context_siret, None);
        assert_eq!(company.context_is_siege, None);
    }

    /// Aller-retour de sérialisation : les champs de contexte renseignes sont
    /// preserves.
    #[test]
    fn aller_retour_preserve_le_contexte_etablissement() {
        let company = Company {
            siren: "552081317".to_string(),
            name: "Acme".to_string(),
            naf_code: None,
            size_bucket: None,
            website: None,
            address: Some("1 rue de la Paix".to_string()),
            created_year: None,
            context_siret: Some("55208131700024".to_string()),
            context_is_siege: Some(true),
        };

        let json = serde_json::to_string(&company).expect("serialisation");
        let round: Company = serde_json::from_str(&json).expect("deserialisation");
        assert_eq!(round.context_siret.as_deref(), Some("55208131700024"));
        assert_eq!(round.context_is_siege, Some(true));
    }
}
