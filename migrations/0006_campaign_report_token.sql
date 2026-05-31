-- Audit etendu multi-repondants (spec 02), Lot G.
-- La migration 0005 (figee) n'a pas de colonne de token de partage sur campaign.
-- Le scheduler genere le rapport etendu, persiste un token de partage opaque
-- (report::token, base64url 43 caracteres) et envoie au commanditaire un lien
-- GET /rapport-etendu/{token}. On ajoute donc ici le token et son expiration,
-- distincts des colonnes report_token de la table assessment (qui servent le
-- rapport SOLO via GET /rapport/{token}).
--
-- Le token est purge a J+30 par la purge RGPD (il n'est pas nominatif au sens
-- d'une personne physique, mais il ouvre l'acces au rapport : on l'efface avec
-- le reste des donnees de campagne).

ALTER TABLE campaign ADD COLUMN report_token TEXT;
ALTER TABLE campaign ADD COLUMN report_token_expires_at DATETIME;

CREATE UNIQUE INDEX idx_campaign_report_token ON campaign(report_token);
