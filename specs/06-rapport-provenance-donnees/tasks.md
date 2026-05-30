# Tasks : Section provenance des donnees dans le rapport PDF

**Spec** : `specs/06-rapport-provenance-donnees/spec.md`
**Plan** : `specs/06-rapport-provenance-donnees/plan.md`
**Total** : 7 taches, estimees ~4 a 6 heures.

## Legende

- [ ] tache a faire
- [x] tache completee

Ordre global : modele de donnees, puis derivation et resumes, puis cablage, puis template, puis tests et pagination.

---

### T-06-01 Module provenance.rs : structs, enum et squelette

**Description** : Creer `src/report/provenance.rs` avec l'enum `SourceState` (Contributive, SansResultat, NonInterrogee, serialise en snake_case) et la struct `DataSource` (label, contribution, state, state_label, summary: Option). Ajouter une fonction publique `derive(config: &AppConfig, enrichment: &serde_json::Value) -> Vec<DataSource>` qui, pour cette tache, renvoie les 5 sources dans l'ordre canonique toutes en `NonInterrogee`. Doc-comment `///` sur les items publics. Declarer le module dans `src/report/mod.rs`.
**Fichiers** : `src/report/provenance.rs`, `src/report/mod.rs`
**Depend de** : aucune
**Critere d'acceptation** : `cargo build` passe, `derive` renvoie un `Vec` de 5 `DataSource` dans l'ordre INSEE Sirene, France Travail, GitHub, BODACC, Site web, toutes en `NonInterrogee`. Un test minimal verifie l'ordre et la longueur.
**Effort estime** : ~30 min

- [ ] Realisee

---

### T-06-02 Derivation des trois etats

**Description** : Implementer la regle des trois etats dans `derive` : cle absente ou null => `NonInterrogee` ; objet present mais vide => `SansResultat` ; objet present avec signal porteur => `Contributive`. Cas particulier France Travail : si `config.france_travail_client_id.is_none()`, forcer `NonInterrogee` quel que soit le contenu (piege du stub a zeros, AC 5). Parse defensif sans `unwrap` (via `Value::get`/`as_*` ou `serde_json::from_value::<T>(...).ok()`). Precalculer `state_label` FR cote Rust. Pas encore de resume detaille (summary peut rester None a ce stade).
**Fichiers** : `src/report/provenance.rs`
**Depend de** : T-06-01
**Critere d'acceptation** : tests unitaires verts pour : enrichment vide (tout NonInterrogee), France Travail sans credentials (NonInterrogee meme avec objet a zeros), France Travail avec credentials et 0 offre (SansResultat), une source avec signal (Contributive). Aucune panique sur types inattendus.
**Effort estime** : ~50 min

- [ ] Realisee

---

### T-06-03 Predicat de signal porteur et resumes factuels par source

**Description** : Pour chaque source, definir le predicat "porteur" et le `summary` factuel borne aux champs structures (jamais de contenu brut scrape), conformement au tableau du plan : INSEE (naf_code/size_bucket/created_year), France Travail (total_offers et offres data/AI), GitHub (org_login, depots), BODACC (annonces recentes plus drapeaux), Site web (mentions_ai, has_tech_blog, has_careers_page, detected_tech normalise). Remplir `summary` uniquement quand l'etat est `Contributive`.
**Fichiers** : `src/report/provenance.rs`
**Depend de** : T-06-02
**Critere d'acceptation** : tests unitaires verts : une source `Contributive` expose un `summary` non vide et factuel ; une source `SansResultat` ou `NonInterrogee` a `summary == None` ; le resume du site web ne contient aucun extrait de page libre, seulement des constats bornes.
**Effort estime** : ~45 min

- [ ] Realisee

---

### T-06-04 Cablage dans ReportData::build

**Description** : Ajouter le champ `data_sources: Vec<DataSource>` a `ReportData` dans `src/report/data.rs`, et le remplir dans `build` via `provenance::derive(config, &assessment.enrichment)`. Etendre le test `serialisation_typst_champs_stables` pour verrouiller `"data_sources"` dans la liste des champs racine et verifier que chaque entree expose `label`, `contribution`, `state`, `state_label`.
**Fichiers** : `src/report/data.rs`
**Depend de** : T-06-03
**Critere d'acceptation** : `cargo test --lib report::data` passe, le JSON serialise de `ReportData` contient le tableau `data_sources`, et la garde anti em dash existante reste verte.
**Effort estime** : ~30 min

- [ ] Realisee

---

### T-06-05 Template data_provenance.typ et cablage report.typ

**Description** : Creer `templates/report/sections/data_provenance.typ` calque sur `methodology.typ` : titre de section, phrase d'intro FR, boucle sur `data.data_sources` rendant label, contribution, un `pill` d'etat colore par un jeton de theme (jamais un hex) et le `summary` seulement s'il est present. N'utiliser que les helpers et jetons existants (`section-title`, `rule-gold`, `pill`, `body-fill`, `text-muted`, tailles). Enregistrer la section dans `REPORT_TEMPLATE_SOURCES` de `src/report/typst_env.rs`. Importer et appeler `#data-provenance(data, brand)` dans `templates/report/report.typ`, place APRES le plan d'action et AVANT la methodologie, avec le `#pagebreak()` adequat.
**Fichiers** : `templates/report/sections/data_provenance.typ`, `src/report/typst_env.rs`, `templates/report/report.typ`
**Depend de** : T-06-04
**Critere d'acceptation** : le rapport complet compile via le World, le texte rendu contient "Provenance des donnees" et au moins un libelle de source (ex "Sirene"). Aucun hex en dur dans la section, pas d'em dash.
**Effort estime** : ~40 min

- [ ] Realisee

---

### T-06-06 Tests unitaires de derivation (couverture complete)

**Description** : Completer les tests unitaires de `provenance.rs` pour couvrir tous les cas du plan : les trois etats dans un meme appel (triplet exact verifie), enrichment partiel (`github: {}` => SansResultat sans summary), types inattendus (`github: 42`, `sirene: "texte"` => pas de panique), et garde anti em dash et anti emoji sur tout texte genere (labels, contributions, state_label, summaries).
**Fichiers** : `src/report/provenance.rs`
**Depend de** : T-06-03
**Critere d'acceptation** : `cargo test --lib report::provenance` passe avec tous les cas listes, aucune panique sur entrees malformees, aucun em dash ni emoji dans les chaines produites.
**Effort estime** : ~50 min

- [ ] Realisee

---

### T-06-07 Tests d'integration, pagination et validation

**Description** : Dans `src/report/typst_env.rs`, verifier que le rapport complet compile toujours avec la section ajoutee et que les bornes 8 a 12 pages tiennent (`rapport_complet`, `rapport_riche_ne_depasse_pas_douze_pages`, `rapport_partiel_sans_use_case_compile`). Etendre `templates_report_sans_em_dash` a `data_provenance.typ`. Ajouter un test du cas degrade (enrichment vide : section en NonInterrogee, pas de page vide, document dans 8 a 12 pages). Si la borne 12 saute, densifier la section (tailles caption, espacements reduits) plutot qu'elargir la fourchette. Generer le PDF de l'audit de demonstration (seed) et controler visuellement les trois etats et la non regression des autres sections.
**Fichiers** : `src/report/typst_env.rs`, ajustements eventuels de `templates/report/sections/data_provenance.typ`
**Depend de** : T-06-05, T-06-06
**Critere d'acceptation** : `cargo test` complet vert, rapport complet et partiel dans 8 a 12 pages, `data_provenance.typ` sans em dash, PDF de demo affichant la section avec ses trois etats sans debordement ni regression.
**Effort estime** : ~40 min

- [ ] Realisee

---

## Suite

Pour demarrer l'implementation, lancer `/implement T-06-01` dans Claude Code.
