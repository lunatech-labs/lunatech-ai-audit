-- Table principale d'un audit AI-Readiness.
-- Colonnes alignees sur Assessment::load (SELECT), routes/enrich.rs (INSERT)
-- et routes/questionnaire.rs (UPDATE answers).
-- siren et company_name sont NOT NULL : Assessment::load les desérialise en
-- String (non Option). Les autres champs peuvent etre NULL (degradation).
CREATE TABLE IF NOT EXISTS assessment (
    id                TEXT PRIMARY KEY,
    siren             TEXT NOT NULL,
    company_name      TEXT NOT NULL,
    naf_code          TEXT,
    size_bucket       TEXT,
    created_at        TEXT,
    answers           TEXT,
    enrichment        TEXT,
    email             TEXT,
    consent_recontact INTEGER NOT NULL DEFAULT 0
);
