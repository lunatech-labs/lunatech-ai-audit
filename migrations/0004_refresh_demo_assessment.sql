-- RAFRAICHISSEMENT DES DONNEES DE DEMO (a retirer avant la mise en production,
-- comme le seed 0002).
-- Objectif : que /audit/demo/result illustre le comportement corrige des
-- recommandations (pilotees par les reponses, paliers faible/moyen/fort, action
-- de stade). Le seed 0002 avait une gouvernance faible (2/5) qui declenchait la
-- reco gouvernance, ce qui pretait a confusion. On met ici un profil mixte et
-- coherent :
--   strategie 66.7 (moyen -> consolidation), donnees 25 (faible -> corrective),
--   infrastructure 80 (fort -> rien), talents 50 (moyen -> consolidation),
--   gouvernance 80 (fort -> AUCUNE reco, preuve que la reco suit les reponses),
--   culture 75 (fort -> rien), stade 4 -> action "Passer a l'echelle".
-- UPDATE (et non INSERT) : la ligne demo existe deja (seed 0002). Idempotent au
-- sens ou rejouer la migration repose les memes valeurs.
UPDATE assessment
SET answers = '{"q3_stage":4,"q4_roadmap":4,"q5_data":2,"q5b_data_gov":2,"q6_stack":["python","cloud","api","data"],"q7_talents":3,"q7b_talent_training":3,"q8_governance":["charte","dpo","comite","registre"],"q9_culture":4,"q9b_culture_exec":4,"q10_budget":3,"q12_usecase":"Automatiser le traitement des demandes clients par un assistant IA interne.","q13_data":"a_nettoyer","q14_sponsor":"comex","q15_horizon":"3_6"}',
    completed_at = '2026-05-30T10:00:00Z'
WHERE id = 'demo';
