//! Génération du rapport PDF via Typst.
//!
//! V1 : stub minimal qui retourne un PDF vide.
//! V1.1 : embed un template Typst (templates/report.typ) avec données injectées via JSON.
//! V1.2 : embed les charts SVG (charts::radar_svg) en backgrounds dans le template.

use crate::config::AppConfig;
use crate::models::{Assessment, Score};
use crate::scoring::Recommendations;
use anyhow::Result;

pub fn build(
    _config: &AppConfig,
    _assessment: &Assessment,
    _score: &Score,
    _recs: &Recommendations,
) -> Result<Vec<u8>> {
    // V1 : PDF minimal valide (1 page blanche) pour permettre de tester le flow.
    // V1.1 : remplacer par compilation Typst depuis templates/report.typ.
    Ok(MINIMAL_PDF.to_vec())
}

/// Un PDF 1.4 valide minimal d'une page A4 vide, hardcodé pour le stub V1.
const MINIMAL_PDF: &[u8] = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R>>endobj\n\
4 0 obj<</Length 0>>stream\nendstream\nendobj\n\
xref\n0 5\n0000000000 65535 f \n0000000009 00000 n \n\
0000000052 00000 n \n0000000098 00000 n \n0000000157 00000 n \n\
trailer<</Size 5/Root 1 0 R>>\nstartxref\n198\n%%EOF\n";
