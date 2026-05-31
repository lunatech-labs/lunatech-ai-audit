//! Internationalisation FR + EN.
//!
//! Le francais est la langue par defaut, l'anglais est explicitement supporte.
//! Toute la pile (templates Typst, libelles plotters, emails Askama, page de
//! resultats, headers HTTP) consomme la `Locale` resolue par requete.
//!
//! Voir `specs/03-rapport-pdf-client/plan.md`, section "Internationalisation FR + EN".

use crate::error::AppError;

mod catalog;
mod extractor;

// Re-exports de l'API publique i18n. Certains types ne sont pas encore
// consommes hors du module (taches suivantes de la spec 03).
#[allow(unused_imports)]
pub use catalog::{
    AicamStrings, Catalog, CompanyStrings, CtaStrings, DateStrings, DimensionStrings,
    DisambiguationStrings, EffortStrings, EmailStrings, ErrorStrings, ExtendedStrings, NafStrings,
    PerceptionStrings, ProvenanceStrings, RecommendationStrings, ReportStrings, ResultsPageStrings,
    SizeStrings, Strings,
};
#[allow(unused_imports)]
pub use extractor::{resolve_from_accept_language, LocaleExt};

/// Langue d'affichage du rapport, de l'email et de l'UI.
///
/// FR par defaut. EN ajoutee en V1. Autres langues (NL, DE, ES) reportees V2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    Fr,
    En,
}

impl Locale {
    /// Code ISO court de la locale, tel qu'attendu par Typst et les cookies.
    pub fn as_str(&self) -> &'static str {
        match self {
            Locale::Fr => "fr",
            Locale::En => "en",
        }
    }

    /// Locale par defaut de l'application (francais).
    pub fn default() -> Self {
        Locale::Fr
    }
}

impl std::fmt::Display for Locale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Locale {
    type Err = AppError;

    /// Accepte les variantes regionales courantes (insensible a la casse) et
    /// rejette tout le reste via `AppError::LocaleInvalid`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "fr" | "fr-fr" | "fr-be" | "fr-ca" => Ok(Locale::Fr),
            "en" | "en-us" | "en-gb" => Ok(Locale::En),
            _ => Err(AppError::LocaleInvalid(s.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn from_str_table() {
        // (entree, attendu : Some(locale) accepte, None rejete)
        let cases: &[(&str, Option<Locale>)] = &[
            ("fr", Some(Locale::Fr)),
            ("FR", Some(Locale::Fr)),
            ("fr-FR", Some(Locale::Fr)),
            ("fr-BE", Some(Locale::Fr)),
            ("fr-CA", Some(Locale::Fr)),
            ("en", Some(Locale::En)),
            ("EN", Some(Locale::En)),
            ("en-US", Some(Locale::En)),
            ("en-GB", Some(Locale::En)),
            ("de", None),
            ("nl-NL", None),
            ("", None),
        ];
        for (input, expected) in cases {
            let got = Locale::from_str(input).ok();
            assert_eq!(got, *expected, "entree inattendue : {input:?}");
        }
    }

    #[test]
    fn as_str_and_display() {
        assert_eq!(Locale::Fr.as_str(), "fr");
        assert_eq!(Locale::En.as_str(), "en");
        assert_eq!(Locale::Fr.to_string(), "fr");
        assert_eq!(Locale::En.to_string(), "en");
    }

    #[test]
    fn default_is_fr() {
        assert_eq!(Locale::default(), Locale::Fr);
    }
}
