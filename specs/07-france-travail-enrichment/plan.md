# Plan : Enrichissement réel via France Travail

**Spec** : `specs/07-france-travail-enrichment/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Résumé de l'approche

Brancher réellement la source France Travail dans le module `src/enrichment/france_travail.rs`,
sans toucher à la formule de scoring. Le module obtient un jeton OAuth2 client_credentials
(mis en cache sur sa durée de vie, partagé via l'`AppState`), recherche les offres par nom
d'entreprise, rattache les offres à l'entreprise auditée par SIRET puis par nom normalisé, et
dérive des signaux talent et AI. Trois états sont distingués et exposés dans le blob
`enrichment` : non interrogé, interrogé sans résultat, interrogé avec résultat. La dégradation
gracieuse est stricte : toute panne, expiration ou absence de credentials laisse l'audit aboutir.

## Architecture

L'essentiel reste dans le module existant `src/enrichment/france_travail.rs`, étendu mais sans
nouveau sous-module lourd. Le cache de jeton est un type partagé porté par `AppState`. Pas de
trait, pas d'abstraction supplémentaire : des fonctions libres async suffisent, conformément au
style des autres clients d'enrichissement (`github.rs`, `bodacc.rs`).

```
src/
├── config.rs                       (modifié : ajout du host d'authentification)
├── main.rs                         (modifié : champ token_cache dans AppState + construction)
├── enrichment/
│   └── france_travail.rs           (réécrit : OAuth + recherche + rattachement + signaux)
├── routes/
│   └── enrich.rs                   (modifié : passe name + siren, compose les 3 états)
└── scoring/
    └── dimensions.rs               (modifié : borne l'override Talent à 30%, lit les nouveaux signaux)
```

Découpage interne de `france_travail.rs` (fonctions privées dans un seul fichier) :

```
france_travail.rs
├── pub struct FranceTravailSignals          (étendu)
├── pub enum FranceTravailOutcome            (nouveau : NotQueried / NoMatch / Matched)
├── pub struct TokenCache + alias partagé    (nouveau)
├── pub async fn offers_for(...)             (point d'entrée, inchangé en signature sauf args)
├── async fn ensure_token(...)               (cache + renouvellement)
├── async fn fetch_token(...)                (POST OAuth, host auth)
├── async fn search_offers(...)              (GET search, host data, 200/206, Content-Range)
├── fn attach_to_company(...)                (filtrage SIRET puis nom normalisé)
├── fn derive_signals(...)                   (volume, data/AI, mots-clés)
├── fn normalize_name(...)                   (minuscules, sans accents, sans forme juridique)
└── const AI_KEYWORDS + count_ai_keywords    (déjà présents, réutilisés)
```

## Modèle de données

### Cache du jeton OAuth

Le jeton vit environ 25 minutes. Le cache évite un appel token à chaque recherche. Il est
partagé entre requêtes HTTP concurrentes via l'`AppState` (déjà `Clone`).

```rust
/// Jeton OAuth2 en cache, avec son instant d'expiration effectif (marge déduite).
#[derive(Clone)]
pub struct TokenCache {
    access_token: String,
    /// Instant au-delà duquel le jeton est considéré périmé (expires_in moins une marge).
    expires_at: std::time::Instant,
}

/// État partagé du cache, porté par AppState.
pub type SharedTokenCache = std::sync::Arc<tokio::sync::RwLock<Option<TokenCache>>>;
```

Choix de `tokio::sync::RwLock` plutôt que `std::sync::RwLock` ou `Mutex` :

| Option | Verdict | Raison |
|---|---|---|
| `tokio::sync::RwLock` | retenu | Lecture concurrente du jeton valide (cas chaud) sans bloquer le runtime. Le `.await` est permis tant que le garde est tenu, utile au renouvellement. |
| `std::sync::RwLock` | écarté | Tenir un garde std à travers un `.await` est interdit en async. |
| `tokio::sync::Mutex` | acceptable | Plus simple mais sérialise toutes les lectures. RwLock est strictement meilleur ici sans surcoût notable. |
| `OnceCell` au niveau module | écarté | Le jeton expire et doit être renouvelé, donc pas une valeur immuable. État statique global moins testable que l'injection via AppState. |

Stratégie d'accès au cache, sans blocage du runtime :

```
1. Lecture (read lock) : si Some et expires_at > now, retourner le jeton.
2. Sinon, prendre write lock, re-vérifier (un autre futur a pu renouveler entre temps).
3. Si toujours périmé, fetch_token, écrire le cache, retourner.
```

Marge avant expiration : renouveler dès `expires_in - 60 s` pour ne pas utiliser un jeton qui
expire pendant l'appel de recherche. Marge codée en constante documentée.

### Réponse OAuth

Désérialisation défensive, champs en `Option` sauf l'essentiel.

```rust
#[derive(serde::Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
    // token_type et scope ignorés, non requis.
}
```

### Signaux dérivés (extension du type existant)

Le type `FranceTravailSignals` actuel garde ses champs et en gagne quelques uns. Surtout, on
distingue l'état d'interrogation pour la spec 06 et l'acceptance criteria 7.

```rust
/// Issue de l'enrichissement, distincte pour la provenance (spec 06).
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FranceTravailOutcome {
    /// Pas de credentials configurés : aucun appel réseau.
    NotQueried,
    /// Interrogé, mais aucune offre rattachée à l'entreprise.
    NoMatch,
    /// Interrogé, au moins une offre rattachée.
    Matched,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FranceTravailSignals {
    pub outcome: FranceTravailOutcome,
    /// Volume total d'offres lu dans le header Content-Range (toutes offres du nom recherché).
    pub total_offers: u32,
    /// Offres effectivement rattachées à l'entreprise (SIRET ou nom normalisé).
    pub matched_offers: u32,
    pub ai_offers_count: u32,
    pub data_offers_count: u32,
    pub keywords_found: Vec<String>,
    /// Confiance du rattachement : "siret" (fort) ou "name" (faible). None si NotQueried/NoMatch.
    pub match_confidence: Option<String>,
}
```

Décision sur le champ `outcome` plutôt qu'un `Option<FranceTravailSignals>` dans le blob :
le blob `enrichment` actuel stocke déjà `france_travail: france_travail.ok()`, donc `null` en
cas d'`Err`. On garde ce `null` comme troisième signal possible (erreur dure), mais on ne s'en
sert pas pour distinguer NotQueried de NoMatch, car ces deux états sont des `Ok`. Voir la
section orchestration. La distinction NotQueried / NoMatch / Matched vit donc dans `outcome`,
pas dans la présence ou non de l'objet.

Note : pas de schéma SQL. Le résultat est sérialisé dans la colonne `enrichment` (TEXT JSON)
de la table `assessment`, déjà existante. Aucune migration.

## API surface

Pas d'endpoint HTTP nouveau. La surface publique du module évolue :

| Élément | Signature | Description |
|---|---|---|
| `offers_for` | `async fn offers_for(http: &reqwest::Client, config: &AppConfig, cache: &SharedTokenCache, company_name: &str, siren: &str) -> AppResult<FranceTravailSignals>` | Point d'entrée. Gagne `cache`, `company_name` et `siren` (au lieu de `siret_or_siren`). |
| `FranceTravailSignals` | struct publique étendue | Sérialisée dans le blob enrichment. |
| `FranceTravailOutcome` | enum publique | Consommée par la provenance (spec 06) et le scoring. |
| `SharedTokenCache` | alias de type | Porté par AppState. |

Changement de signature de `offers_for` : il faut le nom (recherche par `motsCles`) et le SIREN
(rattachement par SIRET). Les deux sont disponibles dans `enrich.rs` via `company.name` et
`company.siren`. C'est conforme à la recherche d'API : aucun filtre SIRET côté requête.

## Dépendances nouvelles

| Crate | Version | Justification |
|---|---|---|
| aucune | n/a | Tout est couvert par l'existant. |

Détail des crates déjà présents et réutilisés :

| Crate | Rôle ici | Pourquoi pas un autre |
|---|---|---|
| `reqwest` (rustls) | POST token form-urlencoded via `.form(...)`, GET search, lecture header `Content-Range` via `resp.headers()`, `.timeout()` par requête | Déjà le client HTTP du projet, gère form-urlencoded et headers nativement. Pas besoin d'oauth2 crate pour un simple client_credentials. |
| `serde` / `serde_json` | désérialisation défensive de la réponse token et des offres | Déjà standard projet. |
| `tokio` (sync::RwLock, time::Instant) | cache de jeton partagé non bloquant | Runtime déjà en place. |

Décision explicite : ne pas ajouter le crate `oauth2`. Le flux client_credentials ici se résume
à un POST form-urlencoded et au stockage d'un jeton avec expiration. Le crate `oauth2`
introduirait une abstraction et des types génériques disproportionnés (over-engineering proscrit
par les règles). Un `fetch_token` de quelques lignes suffit et reste plus lisible.

## Flux principal

```
POST /audit
  │
  ├─ recherche_entreprises::find  ->  Company { siren, name, ... }
  │
  └─ tokio::join!(
        insee_sirene::lookup(siren),
        france_travail::offers_for(http, config, &state.token_cache, &company.name, &company.siren),
        github::lookup_org(name),
        bodacc::recent_for(siren),
        website_scraper::scrape(website),
     )

france_travail::offers_for
  │
  ├─ config.france_travail_client_id absent ?
  │     └─ oui -> Ok(FranceTravailSignals { outcome: NotQueried, .. })   (aucun appel réseau)
  │
  ├─ ensure_token(http, config, cache)
  │     ├─ read lock : jeton valide en cache ? -> le rendre
  │     └─ sinon write lock : fetch_token (POST host auth, realm, scope exact)
  │                            stocke { access_token, expires_at = now + expires_in - 60s }
  │     (échec token -> Err propagé -> dégradé en null par enrich.rs, audit continue)
  │
  ├─ search_offers(http, token, &company.name)
  │     GET host data /partenaire/offresdemploi/v2/offres/search
  │         ?motsCles=<nom>&range=0-149
  │     statut 200 ou 206 -> succès. Autre -> Err (dégradé).
  │     total_offers <- parse header Content-Range "offres 0-149/<TOTAL>"
  │
  ├─ attach_to_company(resultats, siren, name)
  │     pour chaque offre :
  │         si entreprise.siret présent et siret[0..9] == siren -> match fort (siret)
  │         sinon si normalize_name(entreprise.nom) == normalize_name(name) -> match faible (name)
  │     -> liste d'offres rattachées + match_confidence
  │
  ├─ matched.is_empty() ?
  │     └─ oui -> Ok(FranceTravailSignals { outcome: NoMatch, total_offers, matched_offers: 0, .. })
  │
  └─ derive_signals(matched)
        ai_offers_count   : offres dont intitule+description matchent AI_KEYWORDS forts
        data_offers_count : offres orientées data
        keywords_found    : union des mots-clés repérés
        -> Ok(FranceTravailSignals { outcome: Matched, .. })
```

Composition du blob dans `enrich.rs` : `france_travail.ok()` reste, donc le JSON contient soit
l'objet `FranceTravailSignals` (avec son `outcome`), soit `null` en cas d'erreur dure. La
provenance (spec 06) lit `outcome` quand l'objet est présent, et traite `null` comme un échec
d'appel (équivalent non interrogé côté restitution, mais journalisé différemment).

## Erreurs

Réutilisation des variantes existantes, pas de nouvelle variante d'`AppError` requise.

- À l'intérieur de `offers_for`, les pannes réseau, timeouts, statuts non 200/206 et erreurs de
  désérialisation ne remontent PAS en `Err` brut au point de provoquer un échec d'audit. Le
  module les capture localement (pattern `match send().await { Ok(...) => ..., Err(_) => return
  Ok(default NotQueried/erreur douce) }`) comme le font `github.rs` et `bodacc.rs`.
- Distinction à coder : un `400 invalid_client` (credentials erronés, non récupérable) est
  journalisé en `warn` puis traité comme source en échec (retour gracieux), il ne sert à rien de
  réessayer. Une erreur réseau ou un `429` peut faire l'objet d'un unique retry court avant
  dégradation.
- Le `?` reste utilisé en interne uniquement là où l'erreur est convertie en retour gracieux,
  jamais pour faire échouer l'audit complet. Aucun `unwrap` ni `expect` en chemin runtime.
- Le seul cas où `offers_for` renverrait `Err` est un bug de programmation improbable ; même
  alors `enrich.rs` le neutralise via `.ok()`. La cohérence avec l'orchestration existante est
  préservée.

## Intégration scoring

Le point d'injection est `src/scoring/dimensions.rs`, fonction `from_external_signals`, bloc
`france_travail`. La formule globale et les poids des dimensions dans `mod.rs` ne changent pas.

Constat sur la limite d'override (important) : `PUBLIC_DATA_SOURCES.md` et `SCORING.md` fixent
France Travail à un override maximal de 30% de l'auto-déclaration Q7 (Talents). Or `mod.rs`
applique un mix global 60/40 par dimension, ce qui donnerait un override effectif de 40% sur
Talent si la dimension externe Talent était pleinement portée par France Travail. Pour respecter
la spec sans toucher au mix 60/40 partagé par toutes les dimensions, le plan retient :

- Borner la contribution France Travail à l'intérieur du score externe Talent, de sorte que sa
  capacité d'écart effectif sur la dimension finale ne dépasse pas 30%. Concrètement, mélanger
  le signal France Travail avec le neutre 50 par un facteur 0.75, de manière que 0.4 (part
  externe globale) multiplié par cette contribution bornée reste sous le plafond de 30%.
- Cette borne est interne au calcul du score externe Talent, documentée par un commentaire
  citant `SCORING.md` et `PUBLIC_DATA_SOURCES.md`. Elle ne modifie ni `weighted_avg`, ni `mix`,
  ni la formule globale, ni les autres dimensions.

Lecture des nouveaux champs : le bloc Talent lit toujours `ai_offers_count` (compatibilité avec
le seed et les tests de non-régression de `mod.rs`), et peut affiner avec `matched_offers` et
`match_confidence`. Décision : conserver `ai_offers_count` comme entrée principale du barème
existant (`0 -> 20`, `1..=2 -> 40`, etc.) pour ne pas casser le test de référence
`seed_demo_score_de_reference_inchange`, puis appliquer la borne 30% par-dessus. Si le
rattachement est faible (`match_confidence == "name"`), pondérer le signal vers le neutre pour
refléter l'incertitude, sans jamais l'amplifier au-delà du plafond.

Vérification de non-régression : le seed de `mod.rs` fournit `france_travail.ai_offers_count: 3`.
La nouvelle borne et la pondération de confiance doivent être calibrées pour que le score de
référence figé (`global 50.988`, `score_external 39.05`) reste vrai, ou alors le test de
référence doit être recalculé sciemment et documenté. Décision recommandée : caler la borne pour
laisser le seed inchangé, car le seed n'a pas de `match_confidence` ni de `matched_offers` et
doit donc retomber sur le comportement existant via des valeurs par défaut. Ce point est une
contrainte forte pour `rust-coder` et fait l'objet d'une tâche de validation dédiée.

## Sécurité

- Ne jamais journaliser `client_secret` ni `access_token`. Les logs autorisés : statut HTTP,
  nombre de résultats, nombre d'offres rattachées, `outcome`. Jamais le corps de la réponse
  token.
- Le `TokenCache` n'expose pas son `access_token` en `Debug` lisible : implémenter `Debug`
  manuellement pour masquer le jeton (`access_token: "***"`), ou ne pas dériver `Debug`.
- Désérialisation défensive partout : tous les champs d'offre en `Option` (`siret`, `salaire`,
  `competences`, `entreprise.description`, `entreprise.nom` inclus). Aucune supposition de
  présence.
- Timeout 3 secondes par requête (token ET search) via `.timeout(Duration::from_secs(3))` sur
  chaque `RequestBuilder`, indépendamment du timeout client global de 5s défini dans `main.rs`.
  Conforme à CLAUDE.md et à l'acceptance criteria 6. Aucun appel bloquant : tout est `.await`.

## Stratégie de tests

Tests sans réseau réel. La difficulté est que les fonctions appellent un host externe. Stratégie
retenue : isoler la logique pure (rattachement, dérivation, parsing Content-Range, normalisation)
dans des fonctions privées testables sans HTTP, et tester l'orchestration via injection d'un
`base_url` configurable pointant sur un serveur mock local.

- Unit (pas de réseau) :
  - `normalize_name` : minuscules, accents retirés, formes juridiques SAS/SARL/SA retirées.
  - `attach_to_company` : match fort par SIRET (siret[0..9] == siren), match faible par nom,
    offre non rattachée ignorée, SIRET absent géré.
  - `derive_signals` : volume, `ai_offers_count`, `data_offers_count`, `keywords_found` sur un
    jeu d'offres construit en mémoire ; respect des `AI_KEYWORDS` existants.
  - parsing du header `Content-Range` : "offres 0-149/300749" donne 300749 ; header absent ou
    malformé donne un repli sûr (0 ou taille de la liste) sans panic.
  - désérialisation d'une réponse offres avec champs absents (Option) sans panic.
- Comportement métier :
  - sans credentials -> `outcome == NotQueried`, aucun appel (vérifiable car `config.client_id`
    None court-circuite avant tout réseau).
  - réponse simulée avec offres rattachées -> `outcome == Matched`, signaux corrects.
  - réponse simulée sans offre rattachée -> `outcome == NoMatch`, distinct de NotQueried.
  - statut 206 traité comme succès (test sur le mock renvoyant 206 + Content-Range).
  - statut 400 invalid_client -> dégradation gracieuse, audit non interrompu, secret non logué.
- Integration (mock HTTP local) : un `wiremock` ou un petit serveur axum de test sert les
  réponses token et search. Décision crate de test : `wiremock` en dev-dependency si non présent,
  sinon un serveur axum éphémère monté dans le test. À trancher en phase tasks selon les
  dev-dependencies déjà présentes (vérifier `Cargo.toml`). Justification : `wiremock` permet de
  scripter statut + headers (indispensable pour 206 et Content-Range) proprement.
- Scoring : test de non-régression existant `seed_demo_score_de_reference_inchange` doit rester
  vert. Ajouter un test ciblé : un `enrichment` avec `france_travail.outcome == Matched` et
  `match_confidence == "name"` ne pousse pas Talent au-delà du plafond 30% d'override.
- Sécurité : test que la sérialisation Debug du cache ne révèle pas le jeton.

## Migration et compatibilité

- `config.rs` : ajouter `france_travail_auth_base` (host d'authentification, défaut
  `https://entreprise.francetravail.fr`), car le host d'auth diffère du host data déjà présent
  dans `france_travail_base`. Vérifié : aucun champ d'auth séparé n'existe aujourd'hui.
- `main.rs` : ajouter `token_cache: SharedTokenCache` à `AppState` et l'initialiser
  (`Arc::new(RwLock::new(None))`) au démarrage. `AppState` reste `Clone` (Arc partagé).
- `enrich.rs` : changer l'appel `offers_for(&state.http, &state.config, &company.siren)` en
  `offers_for(&state.http, &state.config, &state.token_cache, &company.name, &company.siren)`.
  Le reste de l'orchestration `tokio::join!` et la composition du blob restent identiques.
- `dimensions.rs` : ajuster le bloc Talent (borne 30% + lecture des nouveaux champs) en
  préservant la non-régression du seed.
- Compatibilité ascendante du blob : les anciens audits stockés ont un `france_travail` sans
  `outcome`. Le scoring lit toujours `ai_offers_count` avec `unwrap_or(0)`, donc inchangé. La
  provenance (spec 06) doit traiter l'absence d'`outcome` comme état legacy. À signaler à la
  spec 06, hors scope ici.

## Estimation

- Taille : ~220 à 280 lignes de Rust dans `france_travail.rs` (réécriture), ~10 lignes dans
  `config.rs`, ~6 lignes dans `main.rs`, ~3 lignes dans `enrich.rs`, ~15 lignes dans
  `dimensions.rs`, plus ~150 à 200 lignes de tests. Pas de template HTML.
- Effort : ~6 à 8 heures cumulées (OAuth + cache 2h, recherche + rattachement + signaux 2 à 3h,
  intégration scoring avec garde de non-régression 1h, tests mock 1 à 2h).
- Nombre de tâches estimées : ~8.

Ordre d'implémentation suggéré (lots) :

1. `config.rs` host d'auth + `main.rs` champ `token_cache` dans AppState.
2. Types : `FranceTravailSignals` étendu, `FranceTravailOutcome`, `TokenCache`, `SharedTokenCache`.
3. OAuth : `fetch_token` + `ensure_token` (cache non bloquant), avec test du Debug masqué.
4. Recherche : `search_offers` (200/206, Content-Range, timeout 3s), désérialisation défensive.
5. Rattachement : `normalize_name` + `attach_to_company`, tests unitaires.
6. Signaux : `derive_signals`, tests unitaires sur AI_KEYWORDS.
7. Câblage `offers_for` (court-circuit NotQueried, états NoMatch/Matched) + branchement `enrich.rs`.
8. Scoring : borne 30% dans `dimensions.rs`, garde de non-régression du seed.

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
