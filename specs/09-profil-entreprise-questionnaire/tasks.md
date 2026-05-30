# Tasks : Profil entreprise a l'etape de confirmation du questionnaire

**Spec** : `specs/09-profil-entreprise-questionnaire/spec.md`
**Plan** : `specs/09-profil-entreprise-questionnaire/plan.md`
**Total** : 6 taches, estimees ~4 a 6 heures.

## Legende

- [ ] tache a faire
- [x] tache completee

Cette spec reutilise `crate::models::company_profile::derive` (livre par la spec 10) sans le modifier. Aucun nouvel appel reseau, aucune migration. Le crate est un binaire : tests in-crate.

---

### T-09-01 Type et lecture des signaux secondaires

**Description** : Dans `src/routes/questionnaire.rs`, definir un type local `QuestionnaireSignals { github_org: Option<String>, website_url: Option<String> }` et `fn read_signals(enrichment: &serde_json::Value) -> QuestionnaireSignals` qui lit DEFENSIVEMENT `enrichment.github.org_login` et `enrichment.website.url` (via `Value::get`/`as_str`, jamais de unwrap ni de from_value). Cle absente, `null`, chaine vide ou type inattendu => `None`. On n'expose QUE ces deux signaux factuels (pas de langages, repos, tech). Doc-comment `///` FR.
**Fichiers** : `src/routes/questionnaire.rs`
**Depend de** : aucune
**Critere d'acceptation** : tests unitaires verts : org_login et url presents non vides exposes ; cles absentes / null / chaines vides / types inattendus / blob scalaire => `None` sans panic.
**Effort estime** : ~30 min

---

- [x] Realisee

---

### T-09-02 Table de correspondance taille INSEE vers option

**Description** : Dans `src/routes/questionnaire.rs`, ajouter une fonction pure `fn size_bucket_to_option(bucket: &str) -> Option<&'static str>` mappant les codes de tranche simplifies vers les options du formulaire : TPE=><10, PE=>10-49, ME=>50-249, ETI=>250-999 (defaut conservateur documente par un commentaire citant l'INSEE, l'ETI couvrant 250 a 4999), GE=>5000+, autre/absent=>None. Ajouter aussi un helper qui resout le `size_bucket` brut par la meme cascade que `company_profile` : colonne `assessment.size_bucket` puis `enrichment.sirene.size_bucket` puis `enrichment.company.size_bucket`.
**Fichiers** : `src/routes/questionnaire.rs`
**Depend de** : aucune
**Critere d'acceptation** : tests unitaires verts : chaque code connu mappe vers l'option attendue (ETI vers `250-999` avec assertion documentant le choix), code inconnu et chaine vide => `None` ; la cascade de resolution du bucket privilegie la colonne puis l'enrichment.
**Effort estime** : ~30 min

---

- [x] Realisee

---

### T-09-03 Struct de template etendue et fonction d'assemblage

**Description** : Etendre la struct Askama du questionnaire (`StepTemplate` ou equivalent) avec les champs optionnels `profile: Option<CompanyProfile>`, `github_org: Option<String>`, `website_url: Option<String>`, `prefilled_size: Option<String>` (plus `total_steps`/`progress_pct` s'ils n'existent pas deja, sinon ne pas dupliquer). Extraire une fonction pure testable `fn build_confirm_template(assessment: &Assessment, current_year: u16, primary_color: String) -> StepTemplate` qui assemble le template de l'etape de confirmation : `company_profile::derive`, `read_signals`, resolution du bucket + `size_bucket_to_option` pour `prefilled_size`. Aux autres etapes, ces champs restent `None`.
**Fichiers** : `src/routes/questionnaire.rs`
**Depend de** : T-09-01, T-09-02
**Critere d'acceptation** : `cargo build` passe ; un test unitaire sur `build_confirm_template` avec un `Assessment` enrichi verifie que `profile` est `Some`, que `prefilled_size` correspond a la taille, et que les signaux sont remplis quand presents.
**Effort estime** : ~40 min

---

- [x] Realisee

---

### T-09-04 Cablage dans show_step

**Description** : Dans `show_step`, remplacer la requete partielle (qui ne lit que `company_name`) par `Assessment::load(&state.db, &id)`. A l'etape de confirmation (`step == 1`), calculer `current_year` via `chrono` et construire le template via `build_confirm_template`. Aux autres etapes, conserver le comportement actuel (champs profil a `None`). `submit_step` et `parse_answers` NE sont PAS modifies. Conserver le mapping d'erreur audit introuvable (`NotFound`).
**Fichiers** : `src/routes/questionnaire.rs`
**Depend de** : T-09-03
**Critere d'acceptation** : `cargo build` et `cargo test --bin lunatech-ai-audit` passent ; GET /audit/:id/step/1 sur un audit enrichi rend le profil ; un id inconnu renvoie toujours NotFound ; aucune modification de la soumission.
**Effort estime** : ~40 min

---

- [x] Realisee

---

### T-09-05 Encart profil et pre-selection dans le template

**Description** : Dans `templates/questionnaire.html`, a l'interieur du bloc de l'etape de confirmation (`step == 1`), ajouter sous le titre un encart "profil entreprise" sobre conforme au design system : raison sociale, SIREN, secteur (`naf_label`), taille (`size_label`), anciennete (`age_context` ou age), adresse, plus mentions discretes GitHub (`github_org`) et site web (`website_url`). Chaque champ optionnel sous garde Askama (`{% if ... %}`), aucun bloc vide. Une phrase d'intro courte signale la provenance ("Informations trouvees a partir des sources publiques"). Ajouter l'attribut `selected` sur l'option de `q1_size` dont la `value` egale `prefilled_size` (aucune pre-selection si `None`). Pas de couleur en dur, pas d'em dash, pas d'emoji, FR.
**Fichiers** : `templates/questionnaire.html`
**Depend de** : T-09-03
**Critere d'acceptation** : `cargo build` (compilation Askama) passe ; l'encart s'affiche a l'etape de confirmation avec les champs presents ; l'option de taille pre-remplie porte `selected` quand connue ; aucun em dash ni couleur en dur dans l'encart.
**Effort estime** : ~40 min

---

- [x] Realisee

---

### T-09-06 Tests degrades, non regression et validation

**Description** : Completer les tests : cas degrade (blob `enrichment` vide => `profile` ne porte que `company_name`/`siren`, signaux et `prefilled_size` a `None`, etape construisible) ; pre-remplissage absent (taille absente partout => `prefilled_size == None`) ; NON REGRESSION du typage (spec 05) : verrouiller que `q1_size` reste une chaine apres `parse_answers` (ex `q1_size=50-249` et `q1_size=<10` ne sont pas coerces en entier). Generer / ouvrir l'etape de confirmation de l'audit de demonstration (cargo run) et verifier visuellement l'encart et la pre-selection, sans regression de la soumission.
**Fichiers** : `src/routes/questionnaire.rs`
**Depend de** : T-09-04, T-09-05
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit` complet vert ; cas degrade et pre-remplissage absent couverts ; test de non regression `q1_size` reste chaine ; verification visuelle de l'etape de confirmation OK.
**Effort estime** : ~40 min

---

- [x] Realisee

---

## Suite

Pour demarrer l'implementation, lancer `/implement T-09-01` dans Claude Code.
