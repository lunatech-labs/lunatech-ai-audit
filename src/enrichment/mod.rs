//! Clients pour les APIs publiques d'enrichissement.
//!
//! Tous les modules suivent le même pattern :
//!   - une fonction async qui prend `&reqwest::Client`, `&AppConfig` et le paramètre métier
//!   - retourne `AppResult<T>` où T est un type sérialisable
//!   - timeout, dégradation gracieuse, logs structurés
//!
//! Voir docs/PUBLIC_DATA_SOURCES.md pour le détail des endpoints.

pub mod insee_sirene;
pub mod recherche_entreprises;
pub mod france_travail;
pub mod github;
pub mod bodacc;
pub mod website_scraper;
