-- DONNEES DE DEMO (a retirer avant la mise en production).
-- Audit complet d'exemple, accessible directement sur :
--   GET /audit/demo/result
--   GET /audit/demo/report.pdf
-- sans passer par l'enrichissement ni le questionnaire. INSERT OR IGNORE :
-- idempotent, ne reecrit pas une ligne demo existante.
-- Reponses au format attendu par scoring/dimensions.rs (sliders 1 a 5,
-- checkboxes en tableaux) et scoring/mod.rs (cas d'usage en chaines).
INSERT OR IGNORE INTO assessment
    (id, siren, company_name, naf_code, size_bucket, created_at, answers, enrichment, email, consent_recontact)
VALUES (
    'demo',
    '552081317',
    'Demonstration SAS',
    '62.01Z',
    'ME',
    '2026-05-30T10:00:00Z',
    '{"q3_stage":4,"q4_roadmap":3,"q5_data":3,"q6_stack":["python","cloud","api"],"q7_talents":3,"q8_governance":["charte","dpo"],"q9_culture":4,"q10_budget":3,"q12_usecase":"Automatiser le traitement des demandes clients par un assistant IA interne.","q13_data":"a_nettoyer","q14_sponsor":"comex","q15_horizon":"3_6"}',
    '{"github":{"repos_count":12,"recent_commits":true,"ai_related_repos":2},"france_travail":{"ai_offers_count":3},"website":{"mentions_ai":true,"has_tech_blog":true},"inpi_ai_patents":1}',
    NULL,
    0
);
