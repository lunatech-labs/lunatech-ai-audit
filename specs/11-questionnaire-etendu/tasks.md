# Tasks : Questionnaire etendu pour mieux couvrir les 6 piliers

**Spec** : `specs/11-questionnaire-etendu/spec.md`
**Plan** : `specs/11-questionnaire-etendu/plan.md`
**Total** : 5 taches, estimees ~3 a 4 heures.

## Legende

- [ ] tache a faire
- [x] tache completee

Decision pivot (plan) : agregation TOLERANTE a l'absence (option b). Une nouvelle cle absente est EXCLUE de la moyenne (pas melangee au neutre), de sorte que le seed sans q5b/q7b/q9b retombe exactement sur l'ancien score et `seed_demo_score_de_reference_inchange` reste vert sans toucher au seed.

---

### T-11-01 Helper d'agregation tolerante

**Description** : Dans `src/scoring/dimensions.rs`, ajouter `fn has_slider(answers: &Value, key: &str) -> bool` (cle presente ET valeur qui parse en entier dans l'echelle 1 a 5) et `fn slider_avg_present(answers: &Value, keys: &[&str]) -> f32` qui fait la moyenne des seules cles presentes (via `slider_to_score`), en IGNORANT les cles absentes ; si AUCUNE cle n'est presente, retombe sur `NEUTRAL_SCORE`. Doc `///` FR expliquant que l'absence exclut la cle de la moyenne (et pourquoi : preservation du seed de reference). Reutilise `slider_to_score` et `avg` existants. Ne pas encore cabler dans `from_answers`.
**Fichiers** : `src/scoring/dimensions.rs`
**Depend de** : aucune
**Critere d'acceptation** : tests unitaires verts : q5=4 seul (q5b absent) donne 75.0 et PAS 62.5 (verrou non-regression) ; q5=4 et q5b=2 donnent 50.0 ; aucune cle presente donne 50.0 ; une valeur en chaine numerique ("4") est acceptee.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-11-02 Cablage de from_answers (dimensions sous-couvertes)

**Description** : Dans `from_answers` (`src/scoring/dimensions.rs`), remplacer le calcul mono-question des dimensions sous-couvertes par l'agregation tolerante :
- `data: slider_avg_present(answers, &["q5_data", "q5b_data_gov"])`
- `talent: slider_avg_present(answers, &["q7_talents", "q7b_talent_training"])`
- `culture: slider_avg_present(answers, &["q9_culture", "q9b_culture_exec"])`
Laisser `strategy` inchangee (q3+q4+q10). Commentaire FR notant que l'agregation tolerante preserve le seed de reference sans recalcul.
**Fichiers** : `src/scoring/dimensions.rs`
**Depend de** : T-11-01
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit -- --test-threads=1` passe, et en particulier `seed_demo_score_de_reference_inchange` reste vert (global 50.988, external 39.05) SANS modification du seed ni des constantes ; `compute_declaratif_plus_haut_donne_global_strictement_superieur` reste vert.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-11-03 Trois nouveaux sliders dans l'etape d'auto-evaluation

**Description** : Dans `templates/questionnaire.html`, etape 2 (auto-evaluation), ajouter trois sliders entiers 1 a 5, homogenes avec les sliders existants (q5/q7/q9), avec libelles FR courts (echelle 1 = inexistant, 5 = mature et generalise) :
- `q5b_data_gov` (Donnees) : gouvernance et documentation des donnees ;
- `q7b_talent_training` (Talents) : formation et montee en competences AI ;
- `q9b_culture_exec` (Culture) : soutien visible de la direction a l'AI.
Respecter le markup/typage des sliders existants pour que `parse_answers` les coerce en entier (spec 05). Bilingue FR par defaut comme le reste du template. Pas d'em dash, pas d'emoji.
**Fichiers** : `templates/questionnaire.html`
**Depend de** : aucune
**Critere d'acceptation** : `cargo build` (compilation Askama) passe ; l'etape 2 affiche les 3 nouveaux sliders ; leur `name` correspond aux cles attendues par T-11-02 ; pas d'em dash.
**Effort estime** : ~40 min

- [x] Realisee

---

### T-11-04 Mise a jour de QUESTIONNAIRE.md

**Description** : Dans `specs/00-foundations/QUESTIONNAIRE.md`, ajouter les 3 nouvelles questions sous leurs dimensions (Donnees, Talents, Culture), avec le mapping (pilier Cisco + reference academique : Sadiq 2021 data governance, organizational learning pour la formation, Hradecky 2023 pour le sponsorship), et corriger le decompte de questions de l'etape d'auto-evaluation. Conserver le ton bilingue, pas d'em dash, pas d'emoji.
**Fichiers** : `specs/00-foundations/QUESTIONNAIRE.md`
**Depend de** : aucune
**Critere d'acceptation** : QUESTIONNAIRE.md liste q5b_data_gov, q7b_talent_training, q9b_culture_exec avec leur dimension et mapping ; le decompte est coherent ; aucun em dash.
**Effort estime** : ~20 min

- [x] Realisee

---

### T-11-05 Tests de non-regression et typage

**Description** : Completer les tests : typage `parse_answers(b"q5b_data_gov=4")` donne un `Number`, pas une chaine (spec 05) ; renforcer `compute_declaratif_plus_haut_donne_global_strictement_superieur` en ajoutant q5b/q7b/q9b hauts dans la branche haute et bas dans la branche basse (prouve que les nouvelles questions participent a la monotonie) ; verifier que `DIMENSION_ANSWER_KEYS` (`src/report/data.rs`) reste a 8 cles donc un audit sans les nouvelles questions n'est PAS marque partiel a tort ; comptage par pilier (q5b ne touche que data, q7b que talent, q9b que culture). Verification e2e manuelle : `GET /audit/demo/result` rend toujours 50.988, et un parcours remplissant les 3 nouveaux sliders reflete la moyenne des deux questions par dimension.
**Fichiers** : `src/scoring/dimensions.rs`, `src/scoring/mod.rs`, `src/routes/questionnaire.rs`, `src/report/data.rs`
**Depend de** : T-11-02, T-11-03
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit -- --test-threads=1` complet vert ; q5b/q7b/q9b types en entier ; monotonie renforcee verte ; audit sans nouvelles cles non marque partiel ; demo a 50.988.
**Effort estime** : ~40 min

- [x] Realisee

---

## Suite

Pour demarrer l'implementation, lancer `/implement T-11-01` dans Claude Code.
