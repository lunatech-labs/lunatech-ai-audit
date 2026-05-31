-- Audit etendu multi-repondants (spec 02).
-- Trois tables : campaign, invitation, extended_response.
-- Decision RGPD structurelle : extended_response ne reference NI invitation NI
-- token. Une reponse n'est liee qu'a campaign_id et role, donc anonyme par
-- construction. La purge des emails et tokens dans invitation/campaign
-- n'affecte pas l'exploitabilite des reponses agregees.

CREATE TABLE campaign (
    id                   TEXT PRIMARY KEY,          -- UUID v4
    assessment_id        TEXT NOT NULL,             -- audit solo d'origine
    siren                TEXT NOT NULL,             -- denormalise pour l'anti-abus
    commissioner_email   TEXT,                      -- purge a J+30 (mis a NULL)
    locale               TEXT NOT NULL DEFAULT 'fr' CHECK (locale IN ('fr','en')),
    state                TEXT NOT NULL DEFAULT 'open'
                         CHECK (state IN ('open','closed','report_sent','purged')),
    opened_at            DATETIME NOT NULL,
    closed_at            DATETIME,
    report_sent_at       DATETIME,                  -- ancre de la purge RGPD
    purged_at            DATETIME,
    FOREIGN KEY (assessment_id) REFERENCES assessment(id)
);

CREATE INDEX idx_campaign_assessment ON campaign(assessment_id);
CREATE INDEX idx_campaign_siren_opened ON campaign(siren, opened_at);
-- Echeances a scanner par le scheduler : campagnes ouvertes a clore,
-- et campagnes a purger.
CREATE INDEX idx_campaign_state_opened ON campaign(state, opened_at);
CREATE INDEX idx_campaign_state_sent ON campaign(state, report_sent_at);

CREATE TABLE invitation (
    id                TEXT PRIMARY KEY,             -- UUID v4
    campaign_id       TEXT NOT NULL,
    token             TEXT,                         -- UUID v4 non devinable, purge a J+30 (mis a NULL)
    expected_role     TEXT NOT NULL
                      CHECK (expected_role IN ('decideur','manager','technique','operationnel')),
    invitee_email     TEXT,                         -- purge a J+30 (mis a NULL)
    responded_at      DATETIME,                     -- anti double-soumission
    FOREIGN KEY (campaign_id) REFERENCES campaign(id)
);

CREATE UNIQUE INDEX idx_invitation_token ON invitation(token);
CREATE INDEX idx_invitation_campaign ON invitation(campaign_id);

CREATE TABLE extended_response (
    id            TEXT PRIMARY KEY,                 -- UUID v4
    campaign_id   TEXT NOT NULL,
    role          TEXT NOT NULL
                  CHECK (role IN ('decideur','manager','technique','operationnel')),
    answers       TEXT NOT NULL,                    -- JSON des 6 reponses
    free_text     TEXT,                             -- champ libre pour verbatim
    submitted_at  DATETIME NOT NULL,
    -- Aucune reference a invitation_id ni a un token : dissociation RGPD.
    FOREIGN KEY (campaign_id) REFERENCES campaign(id)
);

CREATE INDEX idx_response_campaign_role ON extended_response(campaign_id, role);
