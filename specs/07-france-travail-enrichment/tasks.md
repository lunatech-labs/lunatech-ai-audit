# Tasks : Enrichissement reel via France Travail

**Spec** : `specs/07-france-travail-enrichment/spec.md`
**Plan** : `specs/07-france-travail-enrichment/plan.md`
**Total** : 9 taches, estimees ~6 a 8 heures.

## Legende

- [ ] tache a faire
- [x] tache completee

Ordre global : types, puis config et etat partage, puis OAuth, recherche, rattachement, signaux, cablage, scoring, tests d'integration.

---

### T-07-01 Types : signaux etendus, outcome et cache de jeton

**Description** : Dans `src/enrichment/france_travail.rs`, ajouter l'enum `FranceTravailOutcome` (NotQueried, NoMatch, Matched, serialise snake_case), etendre `FranceTravailSignals` (outcome, total_offers, matched_offers, ai_offers_count, data_offers_count, keywords_found, match_confidence: Option), et definir `TokenCache` (access_token, expires_at: Instant) avec un `Debug` manuel masquant le jeton (`access_token: "***"`), plus l'alias `SharedTokenCache = Arc<tokio::sync::RwLock<Option<TokenCache>>>`. Doc-comment `///` sur les items publics.
**Fichiers** : `src/enrichment/france_travail.rs`
**Depend de** : aucune
**Critere d'acceptation** : `cargo build` passe. Un test verifie que `format!("{:?}", token_cache)` ne contient pas la valeur du jeton. Les types se serialisent en JSON snake_case.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-07-02 Config host d'authentification et etat partage dans AppState

**Description** : Ajouter `france_travail_auth_base` a `AppConfig` (defaut `https://entreprise.francetravail.fr`, distinct de `france_travail_base` qui reste le host data). Ajouter `token_cache: SharedTokenCache` a `AppState` dans `main.rs` et l'initialiser au demarrage (`Arc::new(RwLock::new(None))`). `AppState` reste `Clone`. Mettre a jour toutes les constructions de `AppConfig` de test pour le nouveau champ.
**Fichiers** : `src/config.rs`, `src/main.rs`
**Depend de** : T-07-01
**Critere d'acceptation** : `cargo build` et `cargo test` (compilation des tests) passent, `AppState` porte `token_cache`, `AppConfig` expose `france_travail_auth_base` avec son defaut.
**Effort estime** : ~30 min

- [x] Realisee

---

### T-07-03 Flux OAuth2 : fetch_token et cache non bloquant

**Description** : Implementer `fetch_token` (POST form-urlencoded vers `france_travail_auth_base` + `/connexion/oauth2/access_token?realm=%2Fpartenaire`, `grant_type=client_credentials`, scope EXACT `api_offresdemploiv2 o2dsoffre`, timeout 3s) et `ensure_token` (read lock si jeton valide, sinon write lock avec re-verification puis fetch, expiration = now + expires_in - 60s). Desérialisation defensive de `TokenResponse`. Ne jamais journaliser `client_secret` ni `access_token`.
**Fichiers** : `src/enrichment/france_travail.rs`
**Depend de** : T-07-01, T-07-02
**Critere d'acceptation** : tests verts : un jeton en cache non expire est reutilise sans nouvel appel ; un jeton expire declenche un renouvellement ; aucun secret n'apparait dans les logs (verifiable par revue + test Debug). Le scope exact est present dans le corps de la requete (test sur la construction).
**Effort estime** : ~50 min

- [x] Realisee

---

### T-07-04 Recherche d'offres : search_offers

**Description** : Implementer `search_offers` (GET `france_travail_base` + `/partenaire/offresdemploi/v2/offres/search?motsCles=<nom>&range=0-149`, header Authorization Bearer, timeout 3s). Traiter 200 ET 206 comme succes. Parser le volume total depuis le header `Content-Range` ("offres 0-149/<TOTAL>") avec repli sur la taille de la liste si absent ou malforme, sans panic. Desérialisation defensive des offres : tous les champs en Option (`entreprise.siret`, `entreprise.nom`, `salaire`, `competences`, `intitule`, `description`).
**Fichiers** : `src/enrichment/france_travail.rs`
**Depend de** : T-07-01
**Critere d'acceptation** : tests verts : un statut 206 avec Content-Range donne le bon total ; un header absent ou malforme retombe proprement ; une reponse avec champs absents se desérialise sans panic.
**Effort estime** : ~50 min

- [ ] Realisee

---

### T-07-05 Rattachement entreprise : normalize_name et attach_to_company

**Description** : Implementer `normalize_name` (minuscules, accents retires, formes juridiques SAS/SARL/SA retirees) et `attach_to_company` : pour chaque offre, match fort si `entreprise.siret[0..9] == siren`, sinon match faible si `normalize_name(entreprise.nom) == normalize_name(name)`, sinon offre ignoree. Retourner les offres rattachees et le `match_confidence` ("siret" ou "name").
**Fichiers** : `src/enrichment/france_travail.rs`
**Depend de** : T-07-01
**Critere d'acceptation** : tests unitaires verts : match fort par SIRET, match faible par nom, offre non rattachee ignoree, SIRET absent gere sans panic, normalisation correcte (accents et formes juridiques).
**Effort estime** : ~40 min

- [ ] Realisee

---

### T-07-06 Derivation des signaux talent et AI

**Description** : Implementer `derive_signals` sur la liste d'offres rattachees : `matched_offers` (volume rattache), `ai_offers_count` (offres dont intitule + description matchent les `AI_KEYWORDS` existants), `data_offers_count`, `keywords_found` (union des mots-cles reperes). Reutiliser `AI_KEYWORDS` et `count_ai_keywords` deja presents.
**Fichiers** : `src/enrichment/france_travail.rs`
**Depend de** : T-07-05
**Critere d'acceptation** : tests unitaires verts sur un jeu d'offres en memoire : comptes AI et data corrects, `keywords_found` deduplique, respect des `AI_KEYWORDS`.
**Effort estime** : ~40 min

- [x] Realisee

---

### T-07-07 Cablage offers_for et orchestration enrich.rs

**Description** : Assembler `offers_for(http, config, cache, company_name, siren)` : court-circuit `NotQueried` si `config.france_travail_client_id.is_none()` (aucun appel reseau), sinon `ensure_token` puis `search_offers` puis `attach_to_company` ; si aucune offre rattachee, `NoMatch` ; sinon `derive_signals` et `Matched`. Toute panne (token, reseau, statut non 200/206) degrade gracieusement sans faire echouer l'audit (pattern de `github.rs`/`bodacc.rs`). Mettre a jour l'appel dans `src/routes/enrich.rs` : `offers_for(&state.http, &state.config, &state.token_cache, &company.name, &company.siren)`. Le `tokio::join!` et le `.ok()` du blob restent inchanges.
**Fichiers** : `src/enrichment/france_travail.rs`, `src/routes/enrich.rs`
**Depend de** : T-07-03, T-07-04, T-07-06
**Critere d'acceptation** : `cargo build` passe. Test sans credentials : `outcome == NotQueried` et aucun appel reseau. La compilation de `enrich.rs` reflete la nouvelle signature.
**Effort estime** : ~40 min

- [ ] Realisee

---

### T-07-08 Integration scoring avec borne d'override 30%

**Description** : Dans `src/scoring/dimensions.rs`, fonction `from_external_signals`, bloc Talent : lire les nouveaux champs en conservant `ai_offers_count` comme entree principale du bareme existant (compatibilite seed), borner la contribution France Travail pour que son ecart effectif sur la dimension finale ne depasse pas 30% d'override (melange avec le neutre 50 par un facteur documente), et ponderer vers le neutre si `match_confidence == "name"`. Commentaire citant `SCORING.md` et `PUBLIC_DATA_SOURCES.md`. Ne toucher ni au mix 60/40, ni a la formule globale, ni aux autres dimensions.
**Fichiers** : `src/scoring/dimensions.rs`
**Depend de** : T-07-07
**Critere d'acceptation** : le test de reference `seed_demo_score_de_reference_inchange` reste vert (score global et externe figes inchanges). Un test ciblé verifie qu'un `outcome == Matched` avec `match_confidence == "name"` ne pousse pas Talent au-dela du plafond 30%.
**Effort estime** : ~50 min

- [ ] Realisee

---

### T-07-09 Tests d'integration avec mock HTTP

**Description** : Mettre en place des tests d'integration sans reseau reel via mock HTTP (verifier `Cargo.toml` : `wiremock` en dev-dependency, sinon petit serveur axum ephemere). Couvrir : reponse token puis search avec offres rattachees -> `Matched` et signaux corrects ; search sans offre rattachee -> `NoMatch` ; statut 206 + Content-Range traite en succes ; statut 400 invalid_client -> degradation gracieuse, audit non interrompu, secret non logue.
**Fichiers** : `src/enrichment/france_travail.rs` (module de tests), `Cargo.toml` (dev-dependency si besoin)
**Depend de** : T-07-07
**Critere d'acceptation** : `cargo test` passe, les quatre scenarios (Matched, NoMatch, 206, 400) sont couverts sans appel reseau reel, et aucun secret n'apparait dans la sortie de test.
**Effort estime** : ~50 min

- [ ] Realisee

---

## Suite

Pour demarrer l'implementation, lancer `/implement T-07-01` dans Claude Code.
