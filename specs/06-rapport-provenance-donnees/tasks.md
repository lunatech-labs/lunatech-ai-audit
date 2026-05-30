# Tasks : Section provenance des donnees dans le rapport PDF

**Spec** : `specs/06-rapport-provenance-donnees/spec.md`
**Plan** : `specs/06-rapport-provenance-donnees/plan.md` (V1.1)
**Total** : 7 taches, estimees ~4 a 6 heures.

## Legende

- [ ] tache a faire
- [x] tache completee

Ordre global : modele, etats generiques, etat France Travail (lecture de outcome), resumes, cablage, template, tests et pagination.

IMPORTANT (coordination, voir plans 06 et 10) : implementer la spec 10 AVANT la spec 06. La spec 10 introduit la premiere lecture de `enrichment` dans `ReportData::build` et le champ racine `company`. La spec 06 ajoute son champ `data_sources` a cote. La tache T-06-05 suppose donc le champ `company` deja en place (spec 10 livree).

---

### T-06-01 Module provenance : enum, struct et squelette

**Description** : Creer `src/report/provenance.rs` avec l'enum `SourceState` (Contributive, SansResultat, NonInterrogee, serialise snake_case) et la struct `DataSource` (label, contribution, state, state_label, summary: Option). Ajouter `pub fn derive(config: &AppConfig, enrichment: &serde_json::Value) -> Vec<DataSource>` qui, pour cette tache, renvoie les 5 sources dans l'ordre canonique (INSEE Sirene, France Travail, GitHub, BODACC, Site web) toutes en `NonInterrogee` avec `state_label` FR precalcule. Doc-comment `///` FR. Declarer le module dans `src/report/mod.rs`.
**Fichiers** : `src/report/provenance.rs`, `src/report/mod.rs`
**Depend de** : aucune
**Critere d'acceptation** : `cargo build` passe ; un test minimal verifie l'ordre et la longueur (5 sources) et que chaque entree a un `state_label` non vide.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-06-02 Etats des sources generiques

**Description** : Implementer la regle des trois etats pour les sources GENERIQUES (sirene, github, bodacc, website, hors France Travail traite en T-06-03) : cle absente ou null => `NonInterrogee` ; objet present mais vide => `SansResultat` ; objet present avec signal porteur => `Contributive`. Parse defensif via `Value::get` / `as_*` ou `serde_json::from_value::<T>(...).ok()`, jamais de unwrap, aucun panic sur type inattendu. `state_label` precalcule cote Rust.
**Fichiers** : `src/report/provenance.rs`
**Depend de** : T-06-01
**Critere d'acceptation** : tests unitaires verts : enrichment vide (toutes NonInterrogee) ; une source generique avec signal => Contributive ; une source presente mais vide (ex `github: {}`) => SansResultat ; types inattendus (`github: 42`, `sirene: "texte"`) sans panic.
**Effort estime** : ~50 min

- [x] Realisee

---

### T-06-03 Etat France Travail via outcome et repli legacy

**Description** : Deriver l'etat de la source France Travail en lisant directement `enrichment.france_travail.outcome` (champ produit par la spec 07, serialise snake_case) et le mapper : `not_queried` => NonInterrogee, `no_match` => SansResultat, `matched` => Contributive. Repli de compatibilite ascendante pour les audits legacy sans champ `outcome` : si `outcome` n'est pas lisible, retomber sur l'ancienne heuristique (`config.france_travail_client_id.is_none()` ou objet absent/vide => NonInterrogee, sinon SansResultat). C'est l'unique usage du parametre `config`.
**Fichiers** : `src/report/provenance.rs`
**Depend de** : T-06-02
**Critere d'acceptation** : tests unitaires verts : `outcome: not_queried` => NonInterrogee ; `outcome: no_match` => SansResultat ; `outcome: matched` => Contributive ; audit legacy sans `outcome` et `client_id` absent => NonInterrogee ; `outcome` de type inattendu sans panic.
**Effort estime** : ~40 min

- [x] Realisee

---

### T-06-04 Predicats de signal porteur et resumes factuels

**Description** : Definir le predicat porteur et le `summary` factuel borne par source, rempli seulement quand l'etat est `Contributive`, derive de champs structures (jamais de contenu brut scrape). France Travail : citer `matched_offers`, `ai_offers_count`, `data_offers_count`. GitHub : org_login et depots. BODACC : annonces recentes plus drapeaux. Site web : constats booleens et `detected_tech` normalise. INSEE Sirene : resume MINIMAL de provenance ("Donnees structurelles INSEE recuperees") qui NE recopie PAS le secteur, la taille ni l'annee de creation (deja affiches par le bloc `company` de la spec 10, non-redondance exigee par le plan).
**Fichiers** : `src/report/provenance.rs`
**Depend de** : T-06-02, T-06-03
**Critere d'acceptation** : tests unitaires verts : une source Contributive expose un `summary` non vide et factuel ; SansResultat et NonInterrogee ont `summary == None` ; le resume INSEE ne contient ni code NAF ni annee de creation en clair (verrouille la non-redondance avec la spec 10) ; le resume site web ne contient aucun extrait de page libre.
**Effort estime** : ~45 min

- [x] Realisee

---

### T-06-05 Cablage dans ReportData

**Description** : Ajouter le champ racine `pub data_sources: Vec<DataSource>` a `ReportData` dans `src/report/data.rs`, A COTE du champ `company` deja pose par la spec 10. Dans `build`, appeler `provenance::derive(config, &assessment.enrichment)` (apres l'appel `company_profile::derive` de la spec 10) et poser le resultat. Etendre le test `serialisation_typst_champs_stables` pour verrouiller `"data_sources"` (en plus de `"company"` deja present) et verifier que chaque entree expose `label`, `contribution`, `state`, `state_label`.
**Fichiers** : `src/report/data.rs`
**Depend de** : T-06-04, et spec 10 livree (champ `company` en place)
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit report::data` passe ; le JSON serialise de `ReportData` contient `data_sources` (tableau) a cote de `company` ; garde anti em dash existante verte.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-06-06 Template data_provenance.typ et cablage report.typ

**Description** : Creer `templates/report/sections/data_provenance.typ` calque sur `methodology.typ` : titre de section, phrase d'intro FR sur la triangulation, boucle sur `data.data_sources` rendant label, contribution, un `pill` d'etat colore par un jeton de theme (jamais un hex) et le `summary` seulement s'il est present. N'utiliser que les helpers et jetons existants. Enregistrer la section dans `REPORT_TEMPLATE_SOURCES` de `src/report/typst_env.rs`. Importer et appeler `#data-provenance(data, brand)` dans `templates/report/report.typ`, place APRES le plan d'action et AVANT la methodologie, avec le `#pagebreak()` adequat.
**Fichiers** : `templates/report/sections/data_provenance.typ`, `src/report/typst_env.rs`, `templates/report/report.typ`
**Depend de** : T-06-05
**Critere d'acceptation** : le rapport complet compile via le World ; le texte rendu contient "Provenance des donnees" et au moins un libelle de source (ex "Sirene") ; aucun hex en dur dans la section ; pas d'em dash.
**Effort estime** : ~40 min

- [x] Realisee

---

### T-06-07 Tests d'integration, pagination conjointe et validation

**Description** : Completer les tests unitaires de `provenance.rs` (triplet des trois etats dans un meme appel, enrichment partiel, garde anti em dash et anti emoji sur tout texte genere). Etendre `templates_report_sans_em_dash` a `data_provenance.typ`. Verifier la pagination 8 a 12 pages SUR LE CUMUL 06 plus 10 (`rapport_complet`, `rapport_riche_ne_depasse_pas_douze_pages`, `rapport_partiel_sans_use_case_compile`) ; si la borne 12 saute apres l'ajout combine, densifier la section provenance plutot qu'elargir la fourchette. Cas degrade (enrichment vide : sources en NonInterrogee, pas de page vide). Generer le PDF de l'audit de demonstration (seed) et controler visuellement les trois etats, sans regression.
**Fichiers** : `src/report/typst_env.rs`, `src/report/provenance.rs`, ajustements eventuels de `templates/report/sections/data_provenance.typ`
**Depend de** : T-06-05, T-06-06
**Critere d'acceptation** : `cargo test --bin lunatech-ai-audit` complet vert ; rapport complet et partiel dans 8 a 12 pages avec 06 plus 10 ; `data_provenance.typ` sans em dash ; PDF de demo affichant la section avec ses trois etats sans debordement ni regression.
**Effort estime** : ~50 min

- [x] Realisee

---

## Suite

Pour demarrer l'implementation, lancer `/implement T-06-01` dans Claude Code. Rappel : implementer la spec 10 avant la spec 06 (la tache T-06-05 suppose le champ `company` de 10 deja en place).
