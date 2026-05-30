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
}
