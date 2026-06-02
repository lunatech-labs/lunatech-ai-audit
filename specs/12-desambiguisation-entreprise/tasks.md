# Tâches : Désambiguïsation d'entreprise à la recherche par nom

**Spec** : `specs/12-desambiguisation-entreprise/spec.md`
**Plan** : `specs/12-desambiguisation-entreprise/plan.md`
**Date** : 2026-05-31

Ordre exécutable, dépendances en premier. Chaque tâche est atomique (moins de 60 min) et se termine par un critère observable. Les tâches taggées `[tests]` attendent des tests dédiés.

---

### T-12-01 Détection d'entrée (fonction pure) [tests]

**Description** : Créer le module `src/enrichment/input.rs` avec l'enum `QueryKind { Siren(String), Siret(String), Name(String) }` et `pub fn classify(input: &str) -> QueryKind`. Règle : retirer espaces et séparateurs courants (espace, point, tiret), puis si le reste est purement numérique de longueur 9 -> `Siren`, de longueur 14 -> `Siret`, sinon `Name` (y compris numérique de longueur 10/11/12, ou nom contenant des chiffres). Exposer le module dans `src/enrichment/mod.rs`.
**Fichiers** : `src/enrichment/input.rs` (nouveau), `src/enrichment/mod.rs`
**Dépend de** : aucune
**Critère d'acceptation** : tests unitaires table de cas verts : "552081317" -> Siren ; "55208131700024" -> Siret ; "Carrefour" -> Name ; "Web3 SAS" -> Name ; "123 456 789" -> Siren après nettoyage ; "1234567890" (10 chiffres) -> Name. Couvre AC 1, 2, 3.
**Effort estimé** : ~30 min
- [x] Réalisée

---

### T-12-02 Structs publiques + désérialisation API étendue [tests]

**Description** : Dans `src/enrichment/recherche_entreprises.rs`, étendre les structs serde internes (`ApiResult`, `Siege`, ajout d'un struct `MatchingEtablissement`, des compteurs `nombre_etablissements`, `nombre_etablissements_ouverts`, `total_results`, `etat_administratif`, `code_postal`, `libelle_commune`, `est_siege`, `siret`), tous en `Option` où la diffusion est partielle. Définir les structs publiques d'affichage `EntityChoice`, `EntitySearch`, `EstablishmentChoice` (cf plan). Écrire les conversions depuis les structs serde, en résolvant le libellé NAF via `company_profile::naf_label`. Aucune fonction réseau ici, uniquement parsing et mapping.
**Fichiers** : `src/enrichment/recherche_entreprises.rs`, `src/models/company_profile.rs` (lecture seule, réutilisation de `naf_label`)
**Dépend de** : aucune
**Critère d'acceptation** : tests de désérialisation sur fixtures JSON réelles (extraits de `specs/00-foundations/api-research/recherche-entreprises.md`, ex Carrefour multi-entités) : un `EntityChoice` porte siren, display_name (nom_complet sinon raison_sociale sinon siren), naf_label résolu, siege_address, open_establishments. Compilation verte.
**Effort estimé** : ~45 min
- [x] Réalisée

---

### T-12-03 Champs établissement de contexte sur Company

**Description** : Ajouter à `src/models/company.rs` les deux champs optionnels `context_siret: Option<String>` et `context_is_siege: Option<bool>` (sérialisation rétrocompatible, doc-comments). Vérifier que `company_profile::derive` continue de lire `company.address` sans changement. Adapter les fixtures de test existantes qui construisent `Company` (ajout des deux `Option`, à `None`).
**Fichiers** : `src/models/company.rs`, fichiers de test construisant `Company`
**Dépend de** : aucune
**Critère d'acceptation** : `cargo test` vert, sérialisation/désérialisation d'un `Company` sans ces champs (ancien blob `enrichment`) reste lisible (champs à `None`).
**Effort estimé** : ~20 min
- [x] Réalisée

---

### T-12-04 Variante d'erreur CompanyLookupUnavailable (503)

**Description** : Ajouter à `src/error.rs` la variante `CompanyLookupUnavailable` (sans payload), message FR sobre sans em dash, mappée en `503 Service Unavailable` dans `IntoResponse`. Le détail technique reqwest est tracé serveur, jamais exposé.
**Fichiers** : `src/error.rs`
**Dépend de** : aucune
**Critère d'acceptation** : test unitaire vérifiant que `CompanyLookupUnavailable.into_response()` renvoie 503 ; aucun em dash dans le message.
**Effort estimé** : ~20 min
- [x] Réalisée

---

### T-12-05 resolve_one : résolution SIREN / SIRET [tests]

**Description** : Dans `recherche_entreprises.rs`, implémenter `pub async fn resolve_one(http, config, kind: &QueryKind) -> AppResult<Company>` : appel `GET /search?q=<valeur>` via `config.recherche_entreprises_base`, timeout 3 s, prend la première entité. Pour un `Siret`, fixe `context_siret` sur ce SIRET et `context_is_siege` selon `est_siege`, et `address` sur l'adresse de cet établissement. Convertit tout échec réseau ou timeout en `CompanyLookupUnavailable`. Zéro résultat -> `BadRequest` message clair (AC 7).
**Fichiers** : `src/enrichment/recherche_entreprises.rs`
**Dépend de** : T-12-01, T-12-02, T-12-03, T-12-04
**Critère d'acceptation** : test d'intégration avec mock (`recherche_entreprises_base` pointé sur un wiremock) : SIREN -> Company avec bon siren ; SIRET -> Company avec context_siret renseigné ; serveur muet/timeout -> `CompanyLookupUnavailable`.
**Effort estimé** : ~45 min

- [x] Réalisée

---

### T-12-06 search_entities : recherche par nom + troncature [tests]

**Description** : Implémenter `pub async fn search_entities(http, config, name: &str) -> AppResult<EntitySearch>` : `GET /search?q=<nom>&per_page=12`, timeout 3 s, construit jusqu'à 12 `EntityChoice` dans l'ordre API, remplit `total_results` et `truncated = total_results > entities.len()`. Échec réseau/timeout -> `CompanyLookupUnavailable`.
**Fichiers** : `src/enrichment/recherche_entreprises.rs`
**Dépend de** : T-12-02, T-12-04
**Critère d'acceptation** : tests avec mock : nom ambigu -> plusieurs `EntityChoice`, `truncated` vrai quand `total_results` dépasse la liste ; nom unique -> 1 entité ; nom inconnu -> liste vide (le handler décidera du message). `total_results = 10000` marque `truncated`.
**Effort estimé** : ~40 min
- [x] Réalisée

---

### T-12-07 search_establishments : établissements actifs + dégradation [tests]

**Description** : Implémenter `pub async fn search_establishments(http, config, siren, nom_complet) -> AppResult<Vec<EstablishmentChoice>>` : re-requête `GET /search?q=<nom_complet>&limite_matching_etablissements=100`, garde le `siege` (choix par défaut, `is_siege = true`) plus les `matching_etablissements` filtrés sur `etat_administratif == "A"` ET sur le `siren` de l'entité, dédupliqués par SIRET. Dégradation : si matching vide, renvoyer le siège seul. Échec réseau -> `CompanyLookupUnavailable` (mapper aussi 429).
**Fichiers** : `src/enrichment/recherche_entreprises.rs`
**Dépend de** : T-12-02, T-12-04
**Critère d'acceptation** : tests avec mock/fixtures : entité multi-établissements -> liste siège + établissements actifs, fermés exclus, doublon siège dédupliqué ; matching vide -> liste = siège seul (dégradation, AC 11).
**Effort estimé** : ~45 min
- [x] Réalisée

---

### T-12-08 Extraire create_audit depuis start_audit (refactor, non-régression)

**Description** : Extraire de `start_audit` (dans `src/routes/enrich.rs`) la fonction `async fn create_audit(state: &AppState, company: Company) -> AppResult<Uuid>` portant le `tokio::join!` des enrichissements et l'INSERT. `start_audit` actuel l'appelle après résolution. Aucun changement de comportement pour le chemin SIREN existant.
**Fichiers** : `src/routes/enrich.rs`
**Dépend de** : T-12-03
**Critère d'acceptation** : `cargo test` vert, les tests existants de `start_audit` (chemin SIREN) passent sans modification de comportement (AC 13).
**Effort estimé** : ~30 min
- [x] Réalisée

---

### T-12-09 Dispatch de start_audit selon QueryKind [tests]

**Description** : Modifier `start_audit` pour appeler `input::classify`. `Siren`/`Siret` -> `resolve_one` puis branche établissement (cf T-12-11) ou `create_audit`. `Name` -> `search_entities` : 0 résultat -> rendu message "aucun resultat, reformulez" (BadRequest ou page dédiée, sans créer d'audit, AC 7) ; 1 résultat -> enchaîne (résolution puis suite) ; plusieurs -> redirect 303 vers `GET /audit/select-entity?q=<terme>`.
**Fichiers** : `src/routes/enrich.rs`, `src/routes/mod.rs`
**Dépend de** : T-12-01, T-12-05, T-12-06, T-12-08
**Critère d'acceptation** : tests handler : POST /audit avec SIREN crée l'audit directement (parité actuelle) ; avec nom ambigu renvoie 303 vers select-entity ; avec nom inconnu rend le message sans INSERT.
**Effort estimé** : ~45 min
- [x] Réalisée

---

### T-12-10 i18n : section DisambiguationStrings

**Description** : Ajouter une section `[disambiguation]` à `locales/fr.toml` et `locales/en.toml` (titres des pages de sélection, libellés "Siège", "Choisir cette entreprise", "Choisir cet établissement", message de troncature, message d'absence de résultat, mention de dégradation établissement), et la struct miroir `DisambiguationStrings` dans `src/i18n/catalog.rs` (deny_unknown_fields). FR accentué, sans em dash ni emoji.
**Fichiers** : `locales/fr.toml`, `locales/en.toml`, `src/i18n/catalog.rs`
**Dépend de** : aucune
**Critère d'acceptation** : `cargo test` vert (le test de chargement du catalogue valide la parité FR/EN et l'absence de clé inconnue) ; aucun em dash.
**Effort estimé** : ~30 min
- [x] Réalisée

---

### T-12-11 Page et handlers de sélection d'entité [tests]

**Description** : Ajouter la route `GET /audit/select-entity` (handler qui relit `q`, appelle `search_entities`, rend `templates/select_entity.html`) et `POST /audit/select-entity` (reçoit le SIREN choisi, `resolve_one`, puis si `nombre_etablissements_ouverts > 1` redirige vers la sélection d'établissement sinon `create_audit`). Créer `templates/select_entity.html` (FR épinglé) : cartes accessibles (`<label>` + `<input type="radio">` dans un `<form>`, `<button type="submit">`), affichant nom, SIREN, adresse, libellé NAF ; message de troncature si `truncated`. Réutiliser les classes de cartes/boutons existantes du design system.
**Fichiers** : `src/routes/enrich.rs`, `src/routes/mod.rs`, `templates/select_entity.html` (nouveau)
**Dépend de** : T-12-05, T-12-06, T-12-09, T-12-10
**Critère d'acceptation** : test handler : GET select-entity?q=nom rend 200 avec plusieurs cartes ; POST avec SIREN d'entité mono-établissement crée l'audit et redirige vers /audit/:id/step/1 ; multi-établissements redirige vers select-establishment.
**Effort estimé** : ~50 min
- [x] Réalisée

---

### T-12-12 Page et handler de sélection d'établissement + dégradation [tests]

**Description** : Ajouter `POST /audit/select-establishment` (reçoit le SIRET de contexte choisi ou "siege", fixe `context_siret`/`context_is_siege`/`address` sur la `Company`, puis `create_audit`). Créer `templates/select_establishment.html` (FR épinglé) : siège présélectionné et marqué "Siège", établissements actifs listés (SIRET + adresse), cartes accessibles. Afficher la mention de dégradation sobre quand la liste se réduit au siège (grande entité). La construction de la liste utilise `search_establishments`.
**Fichiers** : `src/routes/enrich.rs`, `src/routes/mod.rs`, `templates/select_establishment.html` (nouveau)
**Dépend de** : T-12-07, T-12-11
**Critère d'acceptation** : test handler : entité multi-établissements affiche la page avec siège + établissements ; POST select-establishment persiste `context_siret` dans `enrichment.company` ; entité mono-établissement ne passe jamais par cette page (siège retenu d'office, AC 11).
**Effort estimé** : ~50 min
- [x] Réalisée

---

### T-12-13 Style CSS des pages de sélection + accessibilité (AC 14)

**Description** : Ajouter dans `static/css/styles.css` les règles des cartes de sélection (entité et établissement) : disposition lisible une colonne, filet hairline, état sélectionné, cible tactile >= 40px, focus visible bordeaux conservé. Réutiliser jetons existants (pas de hex en dur). Ajuster le libellé/placeholder de `templates/home.html` si besoin (sans logique). Incrémenter le cache-busting `?v=N` dans `templates/base.html`. Vérifier le rendu via `@ux-designer` ou un curl du HTML rendu.
**Fichiers** : `static/css/styles.css`, `templates/home.html`, `templates/base.html`
**Dépend de** : T-12-11, T-12-12
**Critère d'acceptation** : les classes utilisées par `select_entity.html` et `select_establishment.html` ont toutes une règle CSS (aucune classe orpheline) ; navigation clavier (Tab/Entrée) fonctionnelle avec focus visible ; aucun em dash.
**Effort estimé** : ~40 min
- [x] Réalisée

---

### T-12-14 Tests d'intégration de bout en bout + non-régression [tests]

**Description** : Tests d'intégration au travers du router (oneshot, mock `/search` via `recherche_entreprises_base`) couvrant les parcours : SIREN direct -> audit créé sans page (AC 1, 13) ; SIRET direct -> audit + contexte = adresse du SIRET (AC 2) ; nom ambigu -> select-entity -> choix -> (établissement éventuel) -> audit sur le bon SIREN (AC 4, 5) ; nom unique -> enchaînement direct (AC 6) ; nom inconnu -> message, aucun INSERT (AC 7) ; API indisponible/timeout -> 503 CompanyLookupUnavailable, aucun audit (AC 12). Retirer/adapter l'ancien test de `find`.
**Fichiers** : `src/routes/enrich.rs` (tests), `src/enrichment/recherche_entreprises.rs` (tests)
**Dépend de** : T-12-11, T-12-12
**Critère d'acceptation** : `cargo test` vert sur toute la suite, scénarios ci-dessus couverts ; non-régression du chemin SIREN confirmée.
**Effort estimé** : ~50 min
- [x] Réalisée

---

## Récapitulatif des dépendances

- Socle sans I/O : T-12-01 (input), T-12-02 (parsing), T-12-03 (Company), T-12-04 (erreur). Parallélisables.
- Client API : T-12-05, T-12-06, T-12-07 (dépendent du socle).
- Orchestration : T-12-08 (refacto) puis T-12-09 (dispatch).
- i18n : T-12-10 (indépendante, à faire avant les pages).
- Pages : T-12-11 (entité) puis T-12-12 (établissement).
- Finition : T-12-13 (CSS/a11y), T-12-14 (e2e).

Démarrer par `/implement T-12-01`.
