# Tasks : Champs entreprise enrichis dans le rapport PDF

**Spec** : `specs/10-champs-entreprise-rapport/spec.md`
**Plan** : `specs/10-champs-entreprise-rapport/plan.md`
**Total** : 7 taches, estimees ~3 a 5 heures.

## Legende

- [ ] tache a faire
- [x] tache completee

Ordre global : module et struct, migration des helpers de libelle, derivation avec repli, age, cablage rapport, couverture Typst, tests et pagination. La spec 10 est a implementer AVANT la spec 06 (voir plan, coordination).

---

### T-10-01 Module company_profile : struct et squelette de derivation

**Description** : Creer `src/models/company_profile.rs` avec la struct publique `CompanyProfile` (company_name, siren, naf_label: Option, size_label: Option, created_year: Option<u16>, age_years: Option<u16>, age_context: Option<String>, address: Option<String>), serialisable (`#[derive(Debug, Clone, Serialize)]`). Ajouter `pub fn derive(assessment: &Assessment, current_year: u16) -> CompanyProfile` qui, pour cette tache, remplit seulement `company_name` et `siren` depuis les colonnes obligatoires de l'Assessment et laisse tout le reste a `None`. Doc-comment `///` FR sur les items publics. Declarer `pub mod company_profile;` dans `src/models/mod.rs`.
**Fichiers** : `src/models/company_profile.rs`, `src/models/mod.rs`
**Depend de** : aucune
**Critere d'acceptation** : `cargo build` passe ; un test minimal verifie que `derive` renvoie `company_name` et `siren` corrects et tous les autres champs a `None`.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-10-02 Migration des helpers naf_label et size_label

**Description** : Deplacer les fonctions `naf_label()` et `size_label()` depuis `src/report/data.rs` vers `src/models/company_profile.rs`, en `pub(crate)`, sans changer leur comportement (nomenclature NAF rev. 2 et libelles de tranche d'effectif identiques). Faire en sorte que `src/report/data.rs` les reimporte depuis le module pour ne pas dupliquer la nomenclature. `today_fr` reste dans `data.rs`.
**Fichiers** : `src/models/company_profile.rs`, `src/report/data.rs`
**Depend de** : T-10-01
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit` passe ; les tests existants de libelles (NAF section, tranche d'effectif) restent verts ; aucune duplication de la table NAF.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-10-03 Derivation avec repli defensif sur l'enrichment

**Description** : Implementer la logique de priorite dans `derive` : pour `naf_label` et `size_label`, priorite a la colonne (`assessment.naf_code` / `assessment.size_bucket`), repli en cascade sur `enrichment.sirene` puis `enrichment.company` ; pour `created_year`, repli `enrichment.sirene.created_year` puis `enrichment.company.created_year` ; pour `address`, `enrichment.company.address` puis `enrichment.sirene.address`. Lecture defensive du JSON via `Value::get` / `as_str` / `as_u64`, jamais `from_value` sur la struct complete, jamais de unwrap. Cle absente, `null` ou type inattendu retombent en `None` sans panic.
**Fichiers** : `src/models/company_profile.rs`
**Depend de** : T-10-02
**Critere d'acceptation** : tests unitaires verts pour : colonne prioritaire sur enrichment, repli quand la colonne est absente, repli en cascade sirene puis company, omission (None) si absent partout, types inattendus sans panic, enrichment vide.
**Effort estime** : ~50 min

- [x] Realisee

---

### T-10-04 Calcul de l'age et libelle de contexte

**Description** : Dans `derive`, calculer `age_years = current_year - created_year` uniquement si `created_year <= current_year` ; sinon (annee absente ou future, donnee incoherente) `age_years = None`, pas d'age negatif. Produire `age_context` court et sobre (ex "Entreprise creee il y a {age} ans.") seulement si `age_years` est present. Commentaire Rust citant `specs/00-foundations/PUBLIC_DATA_SOURCES.md` (age entreprise influence la maturite organisationnelle). Pas d'em dash, pas d'emoji. Le contexte est purement descriptif, sans impact scoring.
**Fichiers** : `src/models/company_profile.rs`
**Depend de** : T-10-03
**Critere d'acceptation** : tests unitaires verts : annee presente donne `age_years` correct et `age_context` non vide ; annee dans le futur donne `age_years` et `age_context` a `None` ; aucun age negatif ; aucun em dash dans `age_context`.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-10-05 Cablage dans ReportData

**Description** : Ajouter le champ racine `pub company: CompanyProfile` a `ReportData` dans `src/report/data.rs`. Dans `build`, apres la construction de `meta`, calculer `current_year` via `chrono::Utc::now().year()` (comme `today_fr`) et appeler `crate::models::company_profile::derive(assessment, current_year)`, poser le resultat dans `data.company`. Laisser `ReportMeta` inchange (zero regression). Etendre le test `serialisation_typst_champs_stables` pour verrouiller `"company"` dans la liste des champs racine et verifier la presence de `company_name`, `siren`, et des champs Option.
**Fichiers** : `src/report/data.rs`
**Depend de** : T-10-03, T-10-04
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit report::data` passe ; le JSON serialise de `ReportData` contient le bloc `company` ; un test de bout en bout montre que, colonnes `naf_code`/`size_bucket` a None mais enrichment riche, `data.company.naf_label` et `data.company.size_label` sont `Some` (preuve du repli).
**Effort estime** : ~30 min

- [x] Realisee

---

### T-10-06 Couverture Typst enrichie

**Description** : Dans `templates/report/sections/cover.typ`, afficher les champs enrichis via le helper `field(label, value)` existant, en lisant `data.company` : SIREN, Secteur (si `naf_label`), Effectif (si `size_label`), Anciennete (si `age_years`, forme "X ans, creee en AAAA" ou `age_context`), Siege (si `address`, forme compacte si longue), Date de l'audit. Garder les gardes `if ... != none`. Aucune couleur en dur (jetons de theme uniquement), FR, pas d'em dash, pas d'emoji.
**Fichiers** : `templates/report/sections/cover.typ`
**Depend de** : T-10-05
**Critere d'acceptation** : le rapport complet compile via le World ; la couverture affiche anciennete et siege quand l'enrichment les contient ; `templates_report_sans_em_dash` reste vert ; pas de couleur en dur.
**Effort estime** : ~40 min

- [x] Realisee

---

### T-10-07 Tests d'integration, pagination et validation

**Description** : Completer la couverture de tests : presence de l'adresse et de l'anciennete dans le texte rendu d'un rapport enrichi ; cas degrade (enrichment vide ou partiel : seuls les champs disponibles apparaissent, aucun bloc vide) ; non regression de la pagination 8 a 12 pages (`rapport_complet`, `rapport_riche_ne_depasse_pas_douze_pages`, `rapport_partiel_sans_use_case_compile`) avec la couverture enrichie ; garde anti em dash. Generer le PDF de l'audit de demonstration (seed) et controler visuellement la couverture (secteur, effectif, anciennete, siege, theme respecte, pas de debordement, pas de regression).
**Fichiers** : `src/report/typst_env.rs`, ajustements eventuels de `templates/report/sections/cover.typ`, `src/models/company_profile.rs` (tests complementaires)
**Depend de** : T-10-05, T-10-06
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit` complet vert ; rapport complet et partiel dans 8 a 12 pages ; couverture sans em dash ; PDF de demo affichant la couverture enrichie sans debordement ni regression.
**Effort estime** : ~50 min

- [x] Realisee

---

## Suite

Pour demarrer l'implementation, lancer `/implement T-10-01` dans Claude Code. Implementer la spec 10 avant de re-generer `/tasks 06` et d'implementer la spec 06 (voir coordination dans les plans 10 et 06).
