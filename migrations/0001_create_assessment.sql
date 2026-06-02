-- Table principale d'un audit AI-Readiness (PostgreSQL).
-- Schema final : la creation et les ajouts de la spec 03 (token de partage,
-- completed_at) sont replies ici puisque la base est vierge (pas d'historique a
-- preserver). Colonnes alignees sur Assessment::load (SELECT), routes/enrich.rs
-- (INSERT) et routes/questionnaire.rs (UPDATE answers).
-- siren et company_name sont NOT NULL : Assessment::load les desérialise en
-- String (non Option). Les autres champs peuvent etre NULL (degradation).
-- Les dates sont des timestamptz : SQLx (de)serialise directement DateTime<Utc>.
CREATE TABLE assessment (
    id                       text PRIMARY KEY,
    siren                    text NOT NULL,
    company_name             text NOT NULL,
    naf_code                 text,
    size_bucket              text,
    created_at               timestamptz,
    answers                  text,
    enrichment               text,
    email                    text,
    consent_recontact        boolean NOT NULL DEFAULT false,
    report_token             text,
    report_token_expires_at  timestamptz,
    report_token_locale      text CHECK (report_token_locale IN ('fr', 'en')),
    completed_at             timestamptz
);

-- Token de partage du rapport solo : unique. PostgreSQL autorise plusieurs NULL
-- dans un index unique (comme SQLite), donc les audits sans token coexistent.
CREATE UNIQUE INDEX idx_assessment_report_token ON assessment(report_token);
