# Plan : Migration de la base SQLite vers PostgreSQL

**Spec** : `specs/13-migration-postgresql/spec.md`
**Auteur** : rust-architect
**Date** : 2026-06-02

## Resume

PostgreSQL devient le backend UNIQUE (dev, test, prod). On retire SQLite. Le portage
est un transfert un pour un : meme schema, memes acces, aucun changement de
comportement visible. Les trois leviers principaux sont le pool (`SqlitePool` ->
`PgPool`), les placeholders (`?` -> `$1, $2`), et le typage des dates (TEXT ISO 8601
-> `timestamptz`, ce qui supprime le parsing texte manuel). Les tests passent contre
un Postgres reel jetable via `testcontainers`, demarre une fois pour la suite, avec
isolation par base ephemere par test. Le seed de demo sort des migrations et devient
un binaire dev-only.

## Architecture

Aucun nouveau module fonctionnel. La migration touche transversalement la couche
d'acces base. On ajoute un helper de test partage et un binaire de seed dev-only.

```
lunatech-ai-audit/
├── Cargo.toml              (modifie : feature sqlx postgres, testcontainers dev-dep)
├── docker-compose.yml      (nouveau : Postgres local + healthcheck)
├── .env.example            (modifie : DATABASE_URL postgres)
├── README.md               (modifie : section dev local + deploiement Clever Cloud)
├── migrations/             (REECRITES en syntaxe Postgres, schema seul)
│   ├── 0001_create_assessment.sql
│   ├── 0002_add_report_token_to_assessment.sql   (ex 0003)
│   ├── 0003_add_extended_audit.sql               (ex 0005)
│   └── 0004_campaign_report_token.sql            (ex 0006)
├── src/
│   ├── main.rs             (modifie : type Db, init_db Postgres + attente dispo)
│   ├── db.rs               (nouveau, optionnel : alias `type Db` + helper de pool)
│   ├── bin/
│   │   └── seed_demo.rs     (nouveau : seed de demo dev-only, hors migrations)
│   └── test_support/        (nouveau, cfg(test) : helper testcontainers partage)
│       └── mod.rs
└── tests/                   (inchange en structure ; les helpers internes migrent)
```

Note : `src/db.rs` est facultatif. Un simple alias de type `pub type Db = sqlx::PgPool;`
dans `main.rs` (ou `lib.rs` si on l'introduit) suffit a minimiser le ripple. On
retient l'alias plutot qu'un wrapper : pas de sur-conception, une fonction libre ou un
alias suffit (regle 3).

## Modele de donnees

Le modele Rust ne change PAS en surface publique (`Assessment`, `Campaign`,
`ExtendedResponse`, `Role`, `CampaignState` restent identiques cote API). En revanche,
les CHAMPS de date qui etaient des `Option<String>` / `String` deviennent
`Option<DateTime<Utc>>` / `DateTime<Utc>` une fois que la base les expose en
`timestamptz` (voir section Mapping de types). C'est le seul changement de signature
interne notable.

### Conversions de types SQLite -> PostgreSQL

| Colonne SQLite | Type SQLite actuel | Type PostgreSQL cible | Remarque |
|---|---|---|---|
| `assessment.id`, `siren`, `company_name`, `naf_code`, `size_bucket`, `email` | `TEXT` | `text` | id reste `text` (UUID stocke en chaine cote Rust, pas de bascule vers `uuid` pour rester un pour un) |
| `assessment.answers`, `enrichment` | `TEXT` (JSON serialise) | `text` | On NE bascule PAS en `jsonb` : portage un pour un, le code (de)serialise deja en chaine. Bascule jsonb = hors scope (refonte schema) |
| `assessment.consent_recontact` | `INTEGER NOT NULL DEFAULT 0` | `boolean NOT NULL DEFAULT false` | Booleen 0/1 -> `boolean`. Le code lit deja `Option<bool>` |
| `assessment.created_at`, `completed_at`, `report_token_expires_at` | `TEXT` (RFC3339) | `timestamptz` | Voir Mapping chrono |
| `assessment.report_token`, `report_token_locale` | `TEXT` | `text` | CHECK locale conserve |
| `campaign.opened_at`, `closed_at`, `report_sent_at`, `purged_at`, `report_token_expires_at` | `DATETIME` (TEXT) | `timestamptz` | Voir Mapping chrono |
| `campaign.state`, `locale` | `TEXT` + CHECK | `text` + CHECK | CHECK conserves a l'identique |
| `invitation.responded_at` | `DATETIME` (TEXT) | `timestamptz` | |
| `extended_response.submitted_at` | `DATETIME NOT NULL` | `timestamptz NOT NULL` | |
| `extended_response.answers` | `TEXT NOT NULL` | `text NOT NULL` | JSON serialise, pas de jsonb |
| Toutes les contraintes `CHECK (... IN (...))` | CHECK | `CHECK` | Syntaxe identique, conservees telles quelles |
| `UNIQUE INDEX idx_*_report_token`, `idx_invitation_token` | unique index | unique index | Identiques. Attention : Postgres autorise plusieurs NULL dans un index unique, comme SQLite. Comportement preserve |
| `datetime('now')` (dans les INSERT) | fonction SQLite | `now()` | Voir section Placeholders et dates |

Decision : `assessment.id` et les `campaign_id`/`invitation_id` restent `text` (UUID en
chaine), pas de bascule vers le type `uuid` natif Postgres. Justification : portage un
pour un, le code manipule deja des `String` partout (`uuid::Uuid::new_v4().to_string()`),
basculer vers `uuid` natif forcerait une revue de tous les binds et lectures pour un
gain nul a ce stade. Hors scope (optimisation de schema).

### Migrations Postgres : reecriture en place

Decision tranchee : **reecrire les fichiers existants** (option A), pas une nouvelle
serie de migrations correctives. Justification :

- La base est vierge (aucune prod a preserver, hors scope confirme par la spec).
- `sqlx::migrate!` calcule un checksum par fichier ; melanger des migrations SQLite
  deja appliquees avec des migrations Postgres serait incoherent, mais comme aucune
  base Postgres n'existe encore, on repart d'un `_sqlx_migrations` vierge. Reecrire les
  fichiers donne un historique propre et lisible.
- On en profite pour **fusionner les ALTER TABLE de demo et les ALTER successifs** dans
  la table de base quand c'est pertinent, tout en gardant une numerotation claire.
  Attention : les colonnes ajoutees par migrations successives (`report_token`,
  `report_token_expires_at`, `report_token_locale`, `completed_at` en 0003 ;
  `campaign.report_token` en 0006) doivent toutes etre presentes. On peut soit les
  replier dans la migration de creation, soit garder une migration d'ALTER dediee. On
  retient : garder une numerotation proche de l'existante pour limiter la charge
  mentale a la relecture, mais SANS les seeds.

Nouvelle serie (schema seul, 4 fichiers au lieu de 6, les seeds 0002 et 0004 disparaissent) :

1. `0001_create_assessment.sql` : `CREATE TABLE assessment` avec TOUTES les colonnes
   finales (y compris `report_token`, `report_token_expires_at`, `report_token_locale`,
   `completed_at`), le CHECK locale et l'index unique sur `report_token`. On replie ici
   l'ex-0003 pour simplifier (base vierge, pas de contrainte d'historique).
2. `0002_add_extended_audit.sql` : `campaign`, `invitation`, `extended_response`,
   index, CHECK d'etat et de role. Inclut directement `campaign.report_token` et
   `report_token_expires_at` (ex-0006 replie) avec leur index unique.

On passe donc de 6 fichiers SQLite a 2 fichiers Postgres de schema. (Variante
acceptable si l'on prefere coller a l'historique : 4 fichiers en gardant les ALTER
separes ; a trancher en phase /tasks, sans impact fonctionnel.)

Exemple cible pour `assessment` (pseudo-SQL) :

```sql
CREATE TABLE assessment (
    id                       text PRIMARY KEY,
    siren                    text NOT NULL,
    company_name             text NOT NULL,
    naf_code                 text,
    size_bucket              text,
    created_at               timestamptz,
    answers                  text,
    enrichment               text,
    email                    text,
    consent_recontact        boolean NOT NULL DEFAULT false,
    completed_at             timestamptz,
    report_token             text,
    report_token_expires_at  timestamptz,
    report_token_locale      text CHECK (report_token_locale IN ('fr', 'en'))
);
CREATE UNIQUE INDEX idx_assessment_report_token ON assessment(report_token);
```

## API surface

Aucun endpoint HTTP nouveau ni modifie. La surface publique HTTP est inchangee (AC #3 :
zero regression observable). Les seules signatures Rust qui changent sont internes :

| Fonction / item | Avant | Apres |
|---|---|---|
| `AppState.db` | `sqlx::SqlitePool` | `sqlx::PgPool` (via `type Db`) |
| `Assessment::load`, `load_by_token` (param `db`) | `&SqlitePool` | `&PgPool` |
| `campaign::*`, `invitation::*`, `response::*`, `antiabuse::*`, `trigger::*`, `purge::*` (param `db`) | `&SqlitePool` | `&PgPool` |
| Champs date de `Campaign`, `ExtendedResponse` | deja `DateTime<Utc>` (parse interne) | inchanges en type, mais alimentes directement par SQLx sans parsing |
| Champs date de `Assessment` | `Option<String>` | `Option<DateTime<Utc>>` (a propager aux consommateurs `report/data.rs`) |

## Dependances nouvelles

| Crate | Version | Justification |
|---|---|---|
| `sqlx` (feature changee) | 0.7 | On retire `sqlite`, on ajoute `postgres`. SQLx 0.7 supporte `postgres` + `chrono` + `uuid` + `migrate` avec `runtime-tokio-rustls` deja en place. Pas de changement de version, juste de feature. La feature `chrono` deja active fait le pont `timestamptz` <-> `DateTime<Utc>` |
| `testcontainers` | 0.23 (compatible) | Conteneur Docker jetable pilote depuis Rust, standard de l'ecosysteme pour tester contre un vrai service. Choisi plutot que de demander a CI un Postgres permanent (couplage infra) ou un binaire embarque type `pg-embed` (non maintenu, telecharge un binaire Postgres a part). `testcontainers` reste maitre du cycle de vie dans le process de test |
| `testcontainers-modules` (feature `postgres`) | 0.11 (compatible) | Module pret a l'emploi qui expose l'image `postgres` officielle avec son healthcheck et l'URL de connexion, evite de cabler manuellement l'image et le wait strategy. En dev-dependency uniquement |

Note de compat : verifier que la version de `testcontainers` choisie reste sur l'API
async (`tokio`) et n'introduit pas de runtime concurrent. A figer pendant /tasks via
`cargo update -p` et un build de controle. Tout est en `[dev-dependencies]` : zero
impact sur le binaire de prod.

## Mapping chrono <-> timestamptz (point critique, AC #4 et #5)

Aujourd'hui SQLite stocke les dates en TEXT RFC3339. Le code fait donc, des deux cotes :

- Ecriture : `.to_rfc3339()` avant `.bind(...)` (11 fichiers concernes).
- Lecture : `String` dans le tuple de ligne, puis `DateTime::parse_from_rfc3339(...)`
  ou le helper `parse_dt` (9 fichiers concernes).

Avec `timestamptz` et la feature `chrono` de SQLx, SQLx (de)serialise DIRECTEMENT
`DateTime<Utc>`. La migration consiste donc a :

1. **Binds** : remplacer `.bind(dt.to_rfc3339())` par `.bind(dt)` (binder le
   `DateTime<Utc>` brut). Supprimer les `let cutoff = (...).to_rfc3339();` et binder le
   `DateTime<Utc>` calcule.
2. **Lectures** : changer le type des colonnes date dans les tuples de ligne, de
   `String` / `Option<String>` vers `DateTime<Utc>` / `Option<DateTime<Utc>>`. Supprimer
   alors `parse_dt`, `DateTime::parse_from_rfc3339(...).with_timezone(&Utc)` et les
   `map_err(...illisible...)` associes. La conversion devient impossible a echouer (le
   type colonne garantit la validite), ce qui simplifie le code et retire des chemins
   d'erreur.
3. **`datetime('now')`** dans les INSERT (14 occurrences) : remplacer par `now()`
   (fonction Postgres). Alternative recommandee la ou un `now: DateTime<Utc>` est deja
   injecte (scheduler, purge) : binder ce `now` plutot que d'appeler `now()` cote SQL,
   pour conserver la testabilite par injection de temps. A trancher requete par requete :
   garder `now()` SQL uniquement la ou aucun temps n'est injecte (ex. INSERT initial de
   `created_at` dans `enrich.rs`).

### Impact sur les calculs de delai (scheduler J+7, purge J+30)

Ces calculs (`trigger::should_close`, `purge::purge_expired`, `antiabuse` J+182) restent
JUSTES car ils se font deja en Rust avec `chrono::Duration` sur des `DateTime<Utc>`, puis
comparent en base. Avec `timestamptz`, la comparaison `report_sent_at < $1` se fait sur
des vrais timestamps (et non sur un tri lexicographique de chaines RFC3339, qui marchait
par chance grace au format trie). Le portage RENFORCE la justesse :

- Avant : `WHERE report_sent_at < ?` avec `?` = chaine RFC3339, comparaison textuelle.
- Apres : `WHERE report_sent_at < $1` avec `$1` = `DateTime<Utc>`, comparaison temporelle.

Point de vigilance : verifier que les binds de bornes (`cutoff`, `now`) sont bien des
`DateTime<Utc>` et non des `DateTime<FixedOffset>` (sinon SQLx ecrit en `timestamptz`
avec offset, ce qui reste correct mais on normalise en UTC pour rester homogene).

### Fichiers a adapter pour les dates

- Ecriture (`to_rfc3339` a retirer) : `scheduler/mod.rs`, `extended/purge.rs`,
  `extended/antiabuse.rs`, `extended/response.rs`, `extended/trigger.rs`,
  `extended/campaign.rs`, `extended/invitation.rs`, `routes/questionnaire.rs`,
  `routes/extended.rs`, `routes/public_report.rs`, `email/mod.rs`.
- Lecture (`parse_from_rfc3339` / `parse_dt` a retirer) : `extended/response.rs`,
  `extended/invitation.rs`, `extended/campaign.rs`, `routes/extended.rs`,
  `routes/questionnaire.rs`, `routes/public_report.rs`, `email/mod.rs`,
  `report/data.rs`, `models/company_profile.rs`.
- `models/assessment.rs` : champs date de `Assessment` passent de `Option<String>` a
  `Option<DateTime<Utc>>`, et `AssessmentRow` change de type sur ces positions. Verifier
  les consommateurs (`report/data.rs` qui formate ces dates pour le PDF) : ils prennent
  desormais un `DateTime<Utc>` deja type au lieu de reparser une chaine.

## Placeholders : portage `?` -> `$1, $2` (point critique, ~83 appels)

PostgreSQL n'accepte pas le placeholder positionnel `?` de SQLite : il faut des
placeholders numerotes `$1, $2, ...`. SQLx ne traduit PAS automatiquement.

### Methode (revue fichier par fichier, jamais de sed aveugle)

Justification du refus du sed global : certaines requetes ont plusieurs `?` (11 lignes
de `VALUES (...)` multi-placeholders reperees), l'ordre des `.bind()` doit correspondre a
la numerotation, et un `?` peut apparaitre dans une chaine litterale (peu probable ici
mais a verifier). Un remplacement aveugle casserait l'ordre et numeroterait mal.

Procede par fichier :

1. Pour chaque appel `sqlx::query(...)` / `query_as(...)` / `query_scalar(...)`,
   numeroter les `?` de gauche a droite en `$1, $2, ...` dans l'ORDRE des `.bind(...)`
   qui suivent.
2. Attention aux requetes construites par `format!` (ex. `assessment.rs` injecte
   `SELECT_COLUMNS`, `campaign.rs` injecte `CAMPAIGN_COLUMNS`, `purge.rs` injecte
   `due_subquery` deux fois). Le placeholder `?` du fragment injecte doit etre numerote
   en tenant compte de sa position GLOBALE dans la requete finale. Cas `purge.rs` : le
   `due_subquery` contient un `?` reutilise dans DEUX UPDATE distincts ; chaque UPDATE
   est une requete a part entiere, on numerote independamment (`$1` dans le premier
   UPDATE, `$1`/`$2` dans le second selon l'ordre des binds). Verifier que le bind du
   `cutoff` est present pour CHAQUE requete (en Postgres on peut reutiliser `$1` plusieurs
   fois dans la meme requete, ce qui permet de ne binder le cutoff qu'une fois si on
   reorganise ; a decider au cas par cas pour rester lisible).
3. Compiler apres chaque lot de fichiers : une erreur de placeholder se manifeste a
   l'execution (requete runtime), donc s'appuyer sur les TESTS (testcontainers) pour
   valider, pas seulement sur `cargo build`.

### Choix : `sqlx::query` runtime vs macros `query!` compile-time

Decision : **garder `sqlx::query` / `query_as` / `query_scalar` (verification runtime)**,
NE PAS basculer vers les macros `query!`. Justification :

| Critere | `sqlx::query` (retenu) | macros `query!` |
|---|---|---|
| Verification | runtime (couverte par les tests testcontainers) | compile-time |
| Prerequis build | aucun | base Postgres accessible au build OU cache `.sqlx` commite et maintenu |
| Effort de portage | porter ~83 placeholders | porter ~83 + reecrire chaque requete en macro + generer/commiter le cache `.sqlx` + le maintenir a chaque changement |
| CI sans Docker | build OK (tests skip) | build CASSE sans `.sqlx` a jour ou sans base |
| Requetes dynamiques (`format!`) | supportees | NON supportees par `query!` (SQL doit etre litteral) |

Le code utilise massivement des requetes construites par `format!` (colonnes partagees,
sous-requetes), incompatibles avec `query!`. Passer aux macros imposerait de reecrire ces
requetes en SQL litteral ET de gerer un cache `.sqlx`, pour un benefice (verif
compile-time) que les tests d'integration contre un vrai Postgres couvrent deja. Effort
disproportionne (regle 3, pas de sur-conception). On reste en runtime.

### Inventaire des 16 fichiers a porter

Acces base (placeholders + types de ligne + dates) :

1. `src/main.rs` (pool + init_db, pas de placeholder mais le type Db)
2. `src/models/assessment.rs` (2 appels, SELECT par `format!`, dates)
3. `src/extended/campaign.rs` (11 appels, SELECT par `format!`, dates, claim/revert)
4. `src/extended/invitation.rs` (4 appels, dates)
5. `src/extended/response.rs` (4 appels, COUNT i64, dates)
6. `src/extended/antiabuse.rs` (2 appels, COUNT i64, JOIN, date cutoff)
7. `src/extended/trigger.rs` (2 appels, dates)
8. `src/extended/purge.rs` (5 appels, sous-requete reutilisee, dates, transaction)
9. `src/scheduler/mod.rs` (3 appels, dates, + tous les helpers de test)
10. `src/routes/enrich.rs` (18 appels, surtout des tests `COUNT` i64 + 1 INSERT prod)
11. `src/routes/extended.rs` (13 appels, COUNT i64, dates)
12. `src/routes/public_report.rs` (2 appels, dates)
13. `src/routes/questionnaire.rs` (7 appels, UPDATE answers, dates)
14. `src/routes/report.rs` (3 appels)
15. `src/email/mod.rs` (7 appels, surtout tests, dates)
16. `src/report/data.rs` et `src/models/company_profile.rs` (pas de query directe mais
    consomment les dates de `Assessment` : a ajuster suite au changement de type)

Soit ~83 placeholders repartis (38 `query` + 28 `query_as` + 17 `query_scalar`).

### Point de typage scalaire : COUNT et entiers

SQLite renvoie `COUNT(*)` en `i64`, et le code lit deja `(i64,)` / `let n: i64`. En
PostgreSQL, `COUNT(*)` renvoie `bigint`, lu en `i64` par SQLx : COMPATIBLE, aucun
changement de type Rust requis. Vigilance neanmoins : tout `query_scalar` ou tuple qui
lirait un `INTEGER` Postgres (`int4`) en `i64` echouerait (Postgres est strict sur la
largeur). Ici, les seuls entiers sont des `COUNT(*)` (bigint -> i64) : OK. Pas de colonne
`integer` applicative dans le schema (les sliders sont dans le JSON, pas en colonne).

## Flux principal

```
Demarrage
  main() -> AppConfig::from_env() (DATABASE_URL=postgres://...)
         -> init_db(url)
              -> PgPoolOptions::new().max_connections(N).connect(url)
                 (avec retries : la base peut ne pas etre prete, cf. docker-compose)
              -> sqlx::migrate!("./migrations").run(&pool)
         -> AppState { db: PgPool, ... }
         -> scheduler::spawn_scheduler(state)
         -> axum::serve(...)

Requete HTTP (inchangee fonctionnellement)
  Navigateur -> Axum route -> handler -> AppState.db (PgPool) -> Postgres
                                      -> APIs publiques (inchange)
                                      -> retour HTML / PDF

Tests
  test -> shared_pg_container() (OnceCell : conteneur Postgres demarre 1 fois)
       -> isolated_pool() : CREATE DATABASE test_<uuid> (ou schema dedie)
       -> sqlx::migrate! sur cette base -> PgPool isole
       -> le test s'execute -> (drop) la base ephemere est jetee en fin de suite
```

## Pool et AppState (decision 1)

- `AppState.db` : `sqlx::SqlitePool` -> `sqlx::PgPool`.
- Minimiser le ripple : introduire `pub type Db = sqlx::PgPool;` (dans `main.rs` ou un
  petit `src/db.rs`) et l'utiliser dans `AppState` et dans les signatures de fonctions
  d'acces. Cela evite de re-toucher chaque signature si l'on changeait encore de backend,
  et documente l'intention. Cout : un alias, pas un trait (regle 3).
- `max_connections` : SQLite tenait 5 (et 1 en test memoire). Pour Postgres sur Clever
  Cloud, l'addon a un **plafond de connexions** (les plans d'entree plafonnent bas, de
  l'ordre de 5 a 20 selon l'offre). Un pool trop large sature l'addon, surtout avec le
  scheduler mono-instance qui ouvre aussi des connexions.
  - Recommandation : `max_connections = 5` par defaut, rendu **configurable** par variable
    d'environnement `DATABASE_MAX_CONNECTIONS` (ajout dans `AppConfig`), pour s'aligner
    sur le plan d'addon retenu sans recompiler. Defaut prudent a 5.
  - Ajouter `acquire_timeout` (ex. 5 s) pour echouer proprement si le pool est sature
    plutot que d'attendre indefiniment.

## init_db (decision 5)

Remplacer la creation de fichier SQLite par :

```rust
// pseudo-code
async fn init_db(url: &str, max_conn: u32) -> Result<Db> {
    let pool = connect_with_retries(url, max_conn).await?; // voir ci-dessous
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}
```

- Plus de `std::fs::create_dir_all` ni de touch de fichier (specifique SQLite, a retirer).
- **Attente de disponibilite** : au demarrage, Postgres peut ne pas encore accepter les
  connexions (docker-compose qui demarre, addon qui se reveille). Deux niveaux, combines :
  1. `docker-compose.yml` : `healthcheck` (`pg_isready`) + l'app a un retry applicatif
     (depends_on healthcheck ne couvre pas le cold start d'un addon manage).
  2. Retry applicatif dans `connect_with_retries` : N tentatives (ex. 10) espacees d'un
     backoff court (ex. 1 s), trace `warn!` a chaque echec, erreur claire au demarrage si
     epuise (regle : `unwrap` interdit sauf init avec message clair ; ici on propage une
     `anyhow::Error` contextualisee, pas de panic silencieux).
  - `PgPoolOptions::connect` a deja une logique de retry interne limitee ; on l'enrobe
    pour couvrir le cold start sans dependre d'un crate de retry (boucle simple avec
    `tokio::time::sleep`, pas de sur-conception).

## Strategie de test testcontainers (decision 6, point critique)

### Conteneur demarre une fois (AC #8)

Un unique conteneur Postgres pour TOUTE la suite, via un `OnceCell` async (ou
`tokio::sync::OnceCell`) place dans un module `src/test_support` compile sous
`cfg(test)`, expose aux tests unitaires (modules `#[cfg(test)]`) et reutilisable par les
tests d'integration `tests/`. Le conteneur est garde vivant par une variable statique
(le handle `ContainerAsync<Postgres>` ne doit pas etre droppe, sinon Docker le stoppe).

### Isolation entre tests (AC #7) : base ephemere par test

Trois options pesees :

| Approche | Isolation | Vitesse | Complexite | Compat parallelisme cargo |
|---|---|---|---|---|
| Transaction + rollback par test | forte | tres rapide | le pool doit etre passe en `&mut Transaction`, or les fonctions prennent `&PgPool`. Refonte des signatures ou indirection | mauvaise : une transaction n'est pas un pool, les fonctions actuelles attendent un pool |
| Schema par test (`CREATE SCHEMA`, `search_path`) | forte | rapide | gerer le `search_path` par connexion du pool (hook `after_connect`) | bonne |
| **Base par test (`CREATE DATABASE test_<uuid>`)** (retenu) | forte | correcte (cout du CREATE DATABASE + migrate) | un helper qui cree la base, migre, rend un `PgPool` pointant dessus | tres bonne : isolation totale, chaque test a sa base |

Decision : **base ephemere par test**. Justification :

- Les fonctions d'acces prennent `&PgPool` (pas une transaction) : l'approche
  transaction imposerait de changer toutes les signatures en `Executor` generique, gros
  ripple non justifie (regle 3). La base par test garde `&PgPool` intact, donc le portage
  des fonctions se limite a `SqlitePool -> PgPool`.
- Isolation totale entre tests paralleles : chaque test a son nom de base unique
  (`test_<uuid>`), aucun risque de pollution croisee (AC #7), compatible avec le
  parallelisme par defaut de `cargo test`.
- Le seul cout est le `CREATE DATABASE` + `migrate` par test (quelques dizaines de ms).
  Acceptable sur ~644 tests, et de toute facon les tests qui ne touchent pas la base
  (scoring pur, i18n, erreurs) n'appellent pas le helper.

Helper cible (remplace `SqlitePoolOptions::connect("sqlite::memory:")` + `migrate`
duplique dans ~7 modules) :

```rust
// src/test_support/mod.rs (cfg(test))
// Demarre (une fois) le conteneur, cree une base unique, migre, rend le pool.
pub async fn isolated_pool() -> sqlx::PgPool { /* ... */ }

// Variante qui seede un assessment 'a1' de reference (le seed repete partout).
pub async fn isolated_pool_with_assessment() -> sqlx::PgPool { /* ... */ }
```

Tous les `state_de_test()` / `db_de_test()` (purge, campaign, response, antiabuse,
scheduler, enrich, extended, email) appellent ce helper au lieu de monter une SQLite
memoire. Le seed inline `INSERT INTO assessment (... ) VALUES (... datetime('now'))`
devient `now()` ou un bind, via le helper.

### Interaction avec `#[serial(typst)]`

Le verrou `serial(typst)` serialise les tests de rendu PDF (verrou de compilation Typst),
INDEPENDANT de la base. Avec une base par test, deux tests `serial(typst)` consecutifs
ont chacun leur base : aucun conflit nouveau. On conserve `#[serial(typst)]` tel quel. La
seule precaution : le conteneur Postgres partage doit supporter assez de connexions
concurrentes pour le parallelisme des tests non-serial ; l'image Postgres de test peut
etre lancee avec un `max_connections` eleve (parametre du conteneur, distinct du pool
applicatif), ex. 100, puisque c'est ephemere et local.

### Cout et prerequis Docker (risque documente)

- **Docker (ou Podman) est requis** pour lancer la suite. Sur une machine ou en CI sans
  moteur de conteneurs, la suite NE PEUT PAS tourner (perte par rapport a SQLite memoire
  qui ne demandait rien). A documenter explicitement dans le README (prerequis) et a
  afficher dans un message clair si le conteneur ne demarre pas (echec net plutot que
  timeout obscur).
- **Compatibilite Podman confirmee sur la machine de dev** (podman 5.8.2, machine
  active) : `/var/run/docker.sock` pointe vers la socket Podman, l'API Docker est donc
  joignable sans configuration et `testcontainers` (client bollard) s'y connecte tel
  quel ; pull et run d'un conteneur verifies. La migration est donc validable localement.
  Prevoir `TESTCONTAINERS_RYUK_DISABLED=true` au lancement des tests : le conteneur
  reaper Ryuk de testcontainers est instable sous Podman, et les bases ephemeres par
  test sont de toute facon nettoyees par le drop du `ContainerAsync` en fin de suite.
  A documenter (README et doc CI).
- Decision sur le skip : NE PAS skipper silencieusement (un skip masquerait une
  regression). Le helper `isolated_pool()` echoue avec un message explicite citant le
  prerequis Docker si le conteneur ne demarre pas. La CI doit fournir Docker (service
  Docker-in-Docker ou socket monte), a noter dans la doc CI.

## Seed de demo dev-only (decision 7)

Decision : **un binaire dedie `src/bin/seed_demo.rs`**, lance par
`cargo run --bin seed_demo`. Justification face aux alternatives :

| Option | Risque prod | Praticite dev | Retenu |
|---|---|---|---|
| Migration (etat actuel 0002/0004) | s'execute en prod a chaque migrate : INTERDIT par AC #10 | nulle a configurer | non |
| Flag env `SEED_DEMO=1` au demarrage de l'app | risque d'oubli de la variable en prod, ou d'activation accidentelle | doit relancer l'app | non (surface de risque en prod) |
| **Binaire `seed_demo`** | nul : jamais appele par le binaire serveur, donc jamais en prod | `cargo run --bin seed_demo` explicite | oui |

- Le binaire lit `DATABASE_URL`, se connecte, et insere la ligne `demo` (les memes
  donnees que l'ex-0002 + ex-0004 fusionnees, avec `now()` ou un timestamp fixe pour
  `created_at`/`completed_at`). Il est idempotent (`INSERT ... ON CONFLICT (id) DO
  UPDATE` ou `DO NOTHING`, equivalent Postgres du `INSERT OR IGNORE` SQLite).
- Il ne fait PAS partie du chemin de demarrage du serveur : aucun risque que la prod le
  declenche.
- La route `/audit/demo/result` continue de fonctionner si la ligne demo est presente ;
  en prod elle ne le sera pas (pas de seed), ce qui est le comportement voulu (AC #10).
  Verifier que les routes demo gerent proprement l'absence de la ligne (404/redirect),
  sans paniquer.

## docker-compose, .env.example, README (decision 8)

### docker-compose.yml (racine, nouveau)

```yaml
# pseudo-contenu
services:
  postgres:
    image: postgres:16
    environment:
      POSTGRES_USER: audit
      POSTGRES_PASSWORD: audit
      POSTGRES_DB: audit
    ports:
      - "5432:5432"
    volumes:
      - pgdata:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U audit"]
      interval: 2s
      timeout: 3s
      retries: 15
volumes:
  pgdata:
```

- Image `postgres:16` (LTS courant, aligne sur ce que propose Clever Cloud).
- Volume nomme pour la persistance locale entre `docker compose up/down` (contrairement
  a la prod ephemere, en local on veut garder ses donnees de dev).
- Healthcheck `pg_isready` pour que l'app (et un eventuel `depends_on`) attende.

### .env.example (modifie)

- Remplacer `DATABASE_URL=sqlite://data/local/audit.db` par
  `DATABASE_URL=postgres://audit:audit@localhost:5432/audit`.
- Ajouter `DATABASE_MAX_CONNECTIONS=5` (documente, optionnel).
- Mention : en prod Clever Cloud, `DATABASE_URL` est injectee par l'addon (souvent
  `POSTGRESQL_ADDON_URI`) ; documenter le mapping vers `DATABASE_URL`.

### README (section deploiement + dev local)

- Dev local : `docker compose up -d`, puis `cargo run` ; `cargo run --bin seed_demo`
  pour peupler la demo ; prerequis Docker pour `cargo test`.
- Deploiement : addon PostgreSQL Clever Cloud, `DATABASE_URL` issue de l'addon, migrations
  appliquees au demarrage. Rappel : le FS Clever Cloud est ephemere, d'ou Postgres.
- Pas d'em dash dans la doc (regle d'entreprise).

## Cargo.toml (decision 9)

- `sqlx` : retirer `"sqlite"`, ajouter `"postgres"`. Conserver `runtime-tokio-rustls`,
  `uuid`, `chrono`, `migrate`. Resultat :
  `features = ["runtime-tokio-rustls", "postgres", "uuid", "chrono", "migrate"]`.
- `[dev-dependencies]` : ajouter `testcontainers` et `testcontainers-modules` (feature
  `postgres`). Conserver `wiremock`, `serial_test`, `insta`, etc.
- `[[bin]]` : declarer `seed_demo` si la convention `src/bin/` ne suffit pas (elle
  suffit en general, pas de declaration explicite necessaire).
- Verifier qu'aucune feature `sqlx` residuelle ne tire encore `libsqlite3-sys` (sinon
  build inutile).

## Erreurs

`AppError` : aucune variante nouvelle necessaire. `AppError::Database(#[from] sqlx::Error)`
couvre deja les erreurs Postgres (meme type `sqlx::Error`). Les erreurs de connexion au
demarrage passent par `anyhow` dans `main`/`init_db` (deja le cas). On retire en revanche
des chemins d'erreur devenus impossibles : les `map_err(... "date illisible" ...)` dans
les lectures de date disparaissent puisque `timestamptz` est type a la source (moins de
`BadRequest` dates). Verifier que ces suppressions ne laissent pas de branche morte.

## Stratégie de tests

- **Unit (modules `#[cfg(test)]`)** : les tests existants de `campaign`, `response`,
  `antiabuse`, `purge`, `trigger`, `invitation`, `scheduler`, `email`, `enrich`,
  `extended` migrent leur `db_de_test`/`state_de_test` vers `test_support::isolated_pool`.
  Ils valident le portage des placeholders et des dates contre un vrai Postgres. Les
  assertions metier (J+7, J+30, J+182, claim/revert, count_by_role) sont conservees a
  l'identique : c'est le filet de non-regression principal (AC #3, #5).
- **Integration** : les tests `enrich.rs` qui pilotent le router via `oneshot` +
  `wiremock` gardent leur structure ; seul le montage de la base change. Verifier les
  comptages (`COUNT(*)` -> i64) inchanges.
- **Dates / delais (AC #4, #5)** : ajouter (ou conserver) des tests qui ecrivent un
  `DateTime<Utc>` et le relisent egal (aller-retour `timestamptz`), et qui verifient les
  bornes de purge/cloture autour de J+30/J+7 a la seconde pres.
- **Migrations** : un test qui applique `sqlx::migrate!` sur une base vierge et verifie
  la presence des tables, colonnes, CHECK et index (notamment l'unicite du report_token,
  AC #6).
- **End to end manuel** : `docker compose up`, `cargo run`, parcours audit solo complet
  + generation PDF + (optionnel) campagne etendue ; verifier la persistance apres
  redemarrage de l'app (la base survit, contrairement a SQLite ephemere). `cargo run
  --bin seed_demo` puis `/audit/demo/result`.
- **Typst** : `#[serial(typst)]` conserve, aucune interaction nouvelle attendue avec
  Postgres (verrou orthogonal). A confirmer en faisant tourner la suite complete.

## Migration et compatibilité

Impact transversal sur la couche d'acces, sans changement de comportement HTTP :

- `AppState.db` et toutes les signatures `&SqlitePool` -> `&PgPool` (via `type Db`).
- 6 migrations SQLite -> 2 (ou 4) migrations Postgres, seeds retires.
- ~83 placeholders portes `?` -> `$1..`.
- 14 `datetime('now')` -> `now()` ou bind de `now`.
- ~20 sites d'ecriture/lecture de dates : retrait de `to_rfc3339`/`parse_from_rfc3339`,
  champs date de `Assessment` retypes en `DateTime<Utc>`.
- Seeds de demo -> binaire `seed_demo`.
- `init_db` : plus de fichier, connexion + retries + migrate.
- Nouveaux fichiers : `docker-compose.yml`, `src/bin/seed_demo.rs`, `src/test_support/`.
- Pas de rupture d'API publique HTTP. Risque de regression concentre sur : ordre des
  binds vs `$n`, typage des dates, et le helper de test.

### Ordre d'execution conseille

1. **Cargo + pool + init_db** : changer la feature sqlx, introduire `type Db`, porter
   `AppState`, reecrire `init_db` (connexion + retries + migrate). A ce stade le code ne
   compile pas tant que les fonctions d'acces ne sont pas portees : faire avancer en
   parallele le point 3 par lots.
2. **Migrations Postgres** : reecrire les fichiers de schema (sans seeds). Necessaire
   pour que `migrate!` et les tests fonctionnent.
3. **Requetes par lots** (placeholders + dates + types de ligne), fichier par fichier,
   en commencant par les modules de domaine (`models/assessment`, `extended/*`) puis les
   routes, puis le scheduler. Compiler et tester par lot.
4. **Helper de test testcontainers** (`src/test_support`) + migration des
   `db_de_test`/`state_de_test`. Sans lui, les tests ne compilent plus (plus de
   `sqlite::memory:`).
5. **Seed dev-only** : binaire `seed_demo`, retrait des seeds des migrations.
6. **docker-compose + .env.example + README** : finalisation de l'experience dev et de
   la doc de deploiement.

L'ordre 1-2-4 est en partie simultane (le code ne compile qu'une fois pool + requetes +
helper de test alignes). On peut isoler le travail en mettant temporairement les modules
non portes derriere `#[allow(...)]` ou en portant module par module avec un build qui
casse jusqu'au point 4. Recommandation pratique : porter pool + migrations + UN module
+ son helper de test d'abord (boucle verte minimale), puis derouler les autres modules.

## Points de risque

1. **Ordre des binds vs `$n`** : la principale source de bug silencieux. Mitige par la
   revue fichier par fichier (pas de sed) et la couverture de tests contre un vrai
   Postgres.
2. **Typage strict Postgres** : un `?` lu en mauvais type (ex. un entier `int4` lu en
   `i64`) echoue a l'execution. Ici limite aux `COUNT(*)` (bigint -> i64, OK) ; a
   confirmer par les tests.
3. **Dates** : oublier de retirer un `to_rfc3339()` ferait binder une chaine sur une
   colonne `timestamptz` (erreur de type a l'execution). La compilation ne l'attrape pas
   (runtime). Couverture par tests d'aller-retour de date.
4. **Index unique sur token avec NULL** : verifier que le comportement multi-NULL est
   identique (Postgres autorise plusieurs NULL dans un unique index, comme SQLite) : OK,
   mais a confirmer car la purge met des tokens a NULL.
5. **Docker absent** : la suite ne tourne pas. Risque documente, pas de skip silencieux.
   Sur la machine de dev, Podman fournit la socket Docker (compatibilite confirmee), donc
   le risque ne se materialise qu'en CI ou sur un poste sans moteur de conteneurs.
6. **Plafond de connexions de l'addon** : pool trop large = saturation. Mitige par
   `max_connections=5` configurable + `acquire_timeout`. Le scheduler mono-instance
   partage le meme pool (pas de pool dedie), donc pas de connexions supplementaires non
   comptees.
7. **`_sqlx_migrations`** : si une base de dev a deja recu d'anciennes migrations
   (improbable, base Postgres neuve), les checksums differeront. Comme on part de bases
   vierges, non bloquant ; documenter `docker compose down -v` pour repartir propre.
8. **Cold start de l'addon** : la premiere connexion peut echouer ; couverte par les
   retries applicatifs.

## Estimation

- **Taille** : ~250 a 400 lignes Rust modifiees (binds + types de ligne + dates,
  reparties sur 16 fichiers), ~60 lignes nouvelles (`init_db` retries, `test_support`,
  `seed_demo`), ~60 lignes de migrations Postgres, ~25 lignes `docker-compose.yml`,
  ~30 lignes `.env.example` + README. Beaucoup de petites modifications mecaniques plutot
  que de gros blocs.
- **Effort** : ~10 a 14 heures cumulees. Le portage des requetes est mecanique mais
  volumineux et exige de la rigueur (ordre des binds) ; le helper testcontainers et la
  migration des ~10 fonctions de montage de test prennent un temps non negligeable.
- **Nombre de taches estimees** : ~12 a 16 (Cargo+pool, init_db+retries, migrations,
  un lot de portage par groupe de modules, helper test, migration des montages de test,
  seed binaire, docker-compose, .env, README, test de migration, test d'aller-retour de
  dates).

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
