-- Audit etendu multi-repondants (spec 02), schema PostgreSQL.
-- Trois tables : campaign, invitation, extended_response. Le token de partage du
-- rapport etendu (ex-migration 0006) est replie dans campaign puisque la base est
-- vierge.
-- Decision RGPD structurelle : extended_response ne reference NI invitation NI
-- token. Une reponse n'est liee qu'a campaign_id et role, donc anonyme par
-- construction. La purge des emails et tokens dans invitation/campaign
-- n'affecte pas l'exploitabilite des reponses agregees.
-- PostgreSQL applique les FOREIGN KEY (contrairement a SQLite ou elles n'etaient
-- pas activees) : les tests qui creent une campagne doivent seeder l'assessment
-- parent (voir test_support::isolated_pool_with_assessment).

CREATE TABLE campaign (
    id                       text PRIMARY KEY,                 -- UUID v4
    assessment_id            text NOT NULL REFERENCES assessment(id),
    siren                    text NOT NULL,                    -- denormalise pour l'anti-abus
    commissioner_email       text,                             -- purge a J+30 (mis a NULL)
    locale                   text NOT NULL DEFAULT 'fr' CHECK (locale IN ('fr','en')),
    state                    text NOT NULL DEFAULT 'open'
                             CHECK (state IN ('open','closed','report_sent','purged')),
    opened_at                timestamptz NOT NULL,
    closed_at                timestamptz,
    report_sent_at           timestamptz,                      -- ancre de la purge RGPD
    purged_at                timestamptz,
    report_token             text,                             -- partage du rapport etendu, purge a J+30
    report_token_expires_at  timestamptz
);

CREATE INDEX idx_campaign_assessment ON campaign(assessment_id);
CREATE INDEX idx_campaign_siren_opened ON campaign(siren, opened_at);
-- Echeances a scanner par le scheduler : campagnes ouvertes a clore et a purger.
CREATE INDEX idx_campaign_state_opened ON campaign(state, opened_at);
CREATE INDEX idx_campaign_state_sent ON campaign(state, report_sent_at);
CREATE UNIQUE INDEX idx_campaign_report_token ON campaign(report_token);

CREATE TABLE invitation (
    id                text PRIMARY KEY,                         -- UUID v4
    campaign_id       text NOT NULL REFERENCES campaign(id),
    token             text,                                     -- UUID v4 non devinable, purge a J+30 (NULL)
    expected_role     text NOT NULL
                      CHECK (expected_role IN ('decideur','manager','technique','operationnel')),
    invitee_email     text,                                     -- purge a J+30 (mis a NULL)
    responded_at      timestamptz,                              -- anti double-soumission
    -- Ordinal d'insertion : PostgreSQL n'a pas de rowid implicite. Cette colonne
    -- preserve l'ordre de creation pour l'affichage des liens (list_by_campaign).
    ord               bigserial NOT NULL
);

CREATE UNIQUE INDEX idx_invitation_token ON invitation(token);
CREATE INDEX idx_invitation_campaign ON invitation(campaign_id);

CREATE TABLE extended_response (
    id            text PRIMARY KEY,                             -- UUID v4
    campaign_id   text NOT NULL REFERENCES campaign(id),
    role          text NOT NULL
                  CHECK (role IN ('decideur','manager','technique','operationnel')),
    answers       text NOT NULL,                                -- JSON des 6 reponses
    free_text     text,                                         -- champ libre pour verbatim
    submitted_at  timestamptz NOT NULL
    -- Aucune reference a invitation_id ni a un token : dissociation RGPD.
);

CREATE INDEX idx_response_campaign_role ON extended_response(campaign_id, role);
