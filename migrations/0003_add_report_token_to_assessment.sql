-- Token de partage du rapport et date de finalisation de l'audit (spec 03).
-- Colonnes nullables : les audits historiques n'ont ni token ni completed_at.
-- Dates stockees en TEXT pour rester coherent avec created_at (migration 0001).
-- SQLite : une seule operation par instruction ALTER TABLE.
ALTER TABLE assessment ADD COLUMN report_token TEXT;
ALTER TABLE assessment ADD COLUMN report_token_expires_at TEXT;
ALTER TABLE assessment ADD COLUMN report_token_locale TEXT CHECK (report_token_locale IN ('fr', 'en'));
ALTER TABLE assessment ADD COLUMN completed_at TEXT;
CREATE UNIQUE INDEX idx_assessment_report_token ON assessment(report_token);
