# Tâches : Migration de la base SQLite vers PostgreSQL

**Spec** : `specs/13-migration-postgresql/spec.md`
**Plan** : `specs/13-migration-postgresql/plan.md`
**Date** : 2026-06-02

Migration transversale de la couche d'accès base. L'ordre est : fondation (Cargo,
pool, migrations, helper de test) puis portage par lots de modules (chaque lot validé
par ses tests contre un vrai Postgres), puis finalisation (seed dev-only, doc).

Contexte de validation : Podman est disponible localement (`/var/run/docker.sock`).
Lancer les tests avec `TESTCONTAINERS_RYUK_DISABLED=true cargo test` (le reaper Ryuk
est instable sous Podman).

Note sur la non-compilation transitoire : `sqlx::query` est verifie au RUNTIME, donc
flipper le pool compile meme avant le portage des placeholders ; les erreurs de
placeholder/date se voient a l'execution des tests. Le binaire de test ne compile
qu'une fois les helpers de montage portes (T-13-05). On s'appuie donc sur les TESTS
(pas seulement `cargo build`) comme filet.

---

### T-13-01 Cargo, config et plomberie du pool PgPool

**Description** : Dans `Cargo.toml`, remplacer la feature sqlx `sqlite` par `postgres` (garder `runtime-tokio-rustls`, `uuid`, `chrono`, `migrate`) ; ajouter `testcontainers` et `testcontainers-modules` (feature `postgres`) en `[dev-dependencies]`. Introduire `pub type Db = sqlx::PgPool;` (dans `main.rs` ou `src/db.rs`) et l'utiliser pour `AppState.db`. Ajouter `DATABASE_MAX_CONNECTIONS` (défaut 5) à `AppConfig` (+ Debug + for_tests) et changer le défaut `DATABASE_URL` en `postgres://audit:audit@localhost:5432/audit`. Réécrire `init_db` : connexion `PgPoolOptions` (max_connections configuré, `acquire_timeout`) avec retries (boucle `tokio::time::sleep`, message clair, pas de panic) puis `sqlx::migrate!`. Retirer le touch/create_dir SQLite.
**Fichiers** : `Cargo.toml`, `src/main.rs`, `src/config.rs`, (option `src/db.rs`)
**Dépend de** : aucune
**Critère d'acceptation** : `cargo build` (binaire) compile contre Postgres ; `AppState.db` est un `PgPool`. (Le build des tests reste rouge jusqu'a T-13-05, attendu.)
**Effort estimé** : ~45 min
- [x] Réalisée

---

### T-13-02 Migrations PostgreSQL (schéma seul, sans seeds)

**Description** : Réécrire les migrations en syntaxe Postgres, schéma seul, en retirant les seeds de démo (ex-0002, ex-0004). Conversions : `TEXT`->`text`, `DATETIME`/dates TEXT->`timestamptz`, `INTEGER` booléen->`boolean DEFAULT false`, `datetime('now')` non applicable (dates posées par le code), CHECK et index unique conservés à l'identique. Replier les ALTER successifs : `0001_create_assessment.sql` contient toutes les colonnes finales (report_token, report_token_expires_at, report_token_locale, completed_at, consent_recontact) + index unique report_token ; `0002_add_extended_audit.sql` contient campaign/invitation/extended_response avec `campaign.report_token`/`report_token_expires_at` repliés, CHECK état et rôle, index. Supprimer les 6 anciens fichiers SQLite.
**Fichiers** : `migrations/*.sql` (réécriture complète)
**Dépend de** : aucune
**Critère d'acceptation** : 2 fichiers de migration Postgres présents, aucun seed ; relus contre le modèle du plan (toutes colonnes/CHECK/index présents). Validation réelle en T-13-04.
**Effort estimé** : ~45 min
- [x] Réalisée

---

### T-13-03 docker-compose local + .env.example

**Description** : Ajouter `docker-compose.yml` à la racine (image `postgres:16`, user/pass/db `audit`, port 5432, volume nommé `pgdata`, healthcheck `pg_isready`). Mettre `.env.example` à jour : `DATABASE_URL=postgres://audit:audit@localhost:5432/audit`, `DATABASE_MAX_CONNECTIONS=5`, et documenter le mapping prod (`POSTGRESQL_ADDON_URI` -> `DATABASE_URL` sur Clever Cloud).
**Fichiers** : `docker-compose.yml` (nouveau), `.env.example`
**Dépend de** : T-13-01, T-13-02
**Critère d'acceptation** : `docker compose up -d` donne un Postgres sain ; `cargo run` démarre, applique les migrations sans erreur, `GET /health` répond `ok` (le démarrage ne dépend pas des requêtes par requête).
**Effort estimé** : ~30 min
- [x] Réalisée

---

### T-13-04 Helper de test testcontainers (isolated_pool)

**Description** : Créer `src/test_support/mod.rs` (`cfg(test)`) : un conteneur Postgres démarré UNE fois pour la suite (`tokio::sync::OnceCell`, handle `ContainerAsync<Postgres>` gardé vivant dans un statique), et `isolated_pool() -> PgPool` qui `CREATE DATABASE test_<uuid>`, applique `sqlx::migrate!` dessus et renvoie un pool isolé. Variante `isolated_pool_with_assessment()` qui seede l'assessment de référence `a1`. Message d'erreur explicite (prérequis Docker/Podman) si le conteneur ne démarre pas. Exposer le module au crate de test.
**Fichiers** : `src/test_support/mod.rs` (nouveau), `src/main.rs` (ou `lib.rs`, déclaration `#[cfg(test)] mod test_support;`)
**Dépend de** : T-13-01, T-13-02
**Critère d'acceptation** : un test de fumée dans `test_support` (`isolated_pool` crée une base, migre, exécute `SELECT 1`) passe avec `TESTCONTAINERS_RYUK_DISABLED=true cargo test test_support`. Valide au passage les migrations PG (T-13-02).
**Effort estimé** : ~50 min
- [x] Réalisée

---

### T-13-05 Bascule des montages de test vers isolated_pool

**Description** : Remplacer dans tous les modules de test les `SqlitePoolOptions::connect("sqlite::memory:")` + `migrate` par un appel à `test_support::isolated_pool()` (ou la variante avec assessment). Concerne les `db_de_test`/`state_de_test`/`monter`/`monter_stub` de `extended/{campaign,response,antiabuse,purge,trigger,invitation}`, `scheduler`, `routes/{enrich,extended}`, `email`. NE PAS encore porter le SQL inline des tests (placeholders/dates) : seulement le montage du pool. Objectif : que le binaire de test COMPILE.
**Fichiers** : les ~13 fichiers portant un `sqlite::memory:`
**Dépend de** : T-13-04
**Critère d'acceptation** : `cargo build --tests` compile (binaire de test construit). Les tests s'exécutent (beaucoup échouent encore au runtime : placeholders/dates non portés, c'est attendu et corrigé par T-13-06+).
**Effort estimé** : ~40 min
- [x] Réalisée

---

### T-13-06 Portage : models/assessment + consommateurs de dates [tests]

**Description** : Porter `src/models/assessment.rs` (placeholders `?`->`$n`, champs date de `Assessment` de `Option<String>` vers `Option<DateTime<Utc>>`, lecture directe sans parsing) ; propager le changement de type aux consommateurs `src/report/data.rs` et `src/models/company_profile.rs` (qui formatent ces dates) en retirant le reparsing de chaîne. Adapter le SQL inline des tests de ces modules (`datetime('now')`->`now()` ou bind, `?`->`$n`).
**Fichiers** : `src/models/assessment.rs`, `src/report/data.rs`, `src/models/company_profile.rs`
**Dépend de** : T-13-05
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit assessment report::data company_profile` vert.
**Effort estimé** : ~50 min
- [x] Réalisée

---

### T-13-07 Portage : extended/campaign [tests]

**Description** : Porter `src/extended/campaign.rs` (11 appels, SELECT par `format!` avec `CAMPAIGN_COLUMNS`, dates en `timestamptz`, `claim_report`/`revert_report_claim`). Numéroter les `$n` dans l'ordre des binds en tenant compte du fragment `format!`. Retirer `to_rfc3339`/`parse_dt`. Adapter le SQL inline des tests.
**Fichiers** : `src/extended/campaign.rs`
**Dépend de** : T-13-05
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit extended::campaign` vert (insert, find, claim/revert, états).
**Effort estimé** : ~50 min
- [x] Réalisée

---

### T-13-08 Portage : extended/invitation, response, trigger, antiabuse [tests]

**Description** : Porter ces 4 modules (placeholders, dates, `COUNT(*)` en i64 inchangé, JOIN anti-abus, cutoff J+182). Retirer le parsing de dates. Adapter le SQL inline des tests.
**Fichiers** : `src/extended/invitation.rs`, `src/extended/response.rs`, `src/extended/trigger.rs`, `src/extended/antiabuse.rs`
**Dépend de** : T-13-05
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit extended::invitation extended::response extended::trigger extended::antiabuse` vert.
**Effort estimé** : ~50 min

- [x] Réalisée

---

### T-13-09 Portage : extended/purge (transaction, sous-requête) [tests]

**Description** : Porter `src/extended/purge.rs` (transaction, `due_subquery` réutilisée dans deux UPDATE, dates). Numéroter les `$n` par requête (Postgres permet de réutiliser `$1` dans une même requête). Binder le `cutoff` en `DateTime<Utc>`. Adapter le SQL inline des tests (purge J+30, idempotence).
**Fichiers** : `src/extended/purge.rs`
**Dépend de** : T-13-05
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit extended::purge` vert (efface le nominatif, conserve l'agrégé, idempotente).
**Effort estimé** : ~40 min
- [x] Réalisée

---

### T-13-10 Portage : scheduler [tests]

**Description** : Porter `src/scheduler/mod.rs` (3 appels prod + helpers de test) : placeholders, dates, bornes J+7 bindées en `DateTime<Utc>`. Conserver claim-then-send-with-revert et `#[serial(typst)]`. Vérifier que `run_tick` (clôture par volume et par délai, purge) reste juste.
**Fichiers** : `src/scheduler/mod.rs`
**Dépend de** : T-13-05, T-13-07
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit scheduler` vert (clôture volume/délai, purge, graceful degradation).
**Effort estimé** : ~45 min
- [x] Réalisée

---

### T-13-11 Portage : routes/questionnaire, report, public_report [tests]

**Description** : Porter ces 3 modules (UPDATE answers, lecture/écriture de dates, tokens). Placeholders + dates. Retirer les `map_err(... date illisible ...)` devenus impossibles, sans laisser de branche morte.
**Fichiers** : `src/routes/questionnaire.rs`, `src/routes/report.rs`, `src/routes/public_report.rs`
**Dépend de** : T-13-05, T-13-06
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit routes::questionnaire routes::report routes::public_report` vert.
**Effort estimé** : ~50 min
- [x] Réalisée (1 test differe a T-13-13 : email::send_report_link)

---

### T-13-12 Portage : routes/enrich [tests]

**Description** : Porter `src/routes/enrich.rs` (18 appels, surtout des `COUNT(*)` i64 dans les tests + l'INSERT de création d'audit avec `created_at`). `datetime('now')`->`now()` pour l'INSERT initial. Adapter le SQL inline des nombreux tests de dispatch/désambiguïsation et `count_assessments`.
**Fichiers** : `src/routes/enrich.rs`
**Dépend de** : T-13-05, T-13-06
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit routes::enrich` vert (tous les parcours de la spec 12).
**Effort estimé** : ~50 min
- [x] Réalisée

---

### T-13-13 Portage : routes/extended + email/mod [tests]

**Description** : Porter `src/routes/extended.rs` (13 appels, COUNT i64, dates) et `src/email/mod.rs` (7 appels, surtout tests, dates). Placeholders + dates + suppression du parsing.
**Fichiers** : `src/routes/extended.rs`, `src/email/mod.rs`
**Dépend de** : T-13-05, T-13-07
**Critère d'acceptation** : `TESTCONTAINERS_RYUK_DISABLED=true cargo test --bin lunatech-ai-audit routes::extended email` vert.
**Effort estimé** : ~50 min

- [x] Réalisée (test differe T-13-11 `send_report_link_remonte_...` desormais vert)

---

### T-13-14 Seed de démo dev-only (binaire seed_demo)

**Description** : Créer `src/bin/seed_demo.rs` : lit `DATABASE_URL`, se connecte, insère la ligne `demo` (fusion des ex-seeds 0002+0004), idempotent (`INSERT ... ON CONFLICT (id) DO UPDATE`). Hors du chemin de démarrage du serveur. Vérifier que les routes démo (`/audit/demo/result`) gèrent proprement l'absence de la ligne en prod (pas de panic).
**Fichiers** : `src/bin/seed_demo.rs` (nouveau)
**Dépend de** : T-13-02, T-13-06
**Critère d'acceptation** : `cargo run --bin seed_demo` (sur le PG docker-compose) insère/maj la démo ; relancé, reste idempotent ; `/audit/demo/result` fonctionne ensuite. Aucune donnée de démo sans cet appel (AC #10).
**Effort estimé** : ~40 min
- [x] Réalisée

---

### T-13-15 Tests de migration et d'aller-retour de dates [tests]

**Description** : Ajouter un test qui applique `sqlx::migrate!` sur une base vierge (via `isolated_pool`) et vérifie la présence des tables, des colonnes clés, des CHECK et de l'unicité de `report_token` (AC #6). Ajouter un test d'aller-retour `timestamptz` : écrire un `DateTime<Utc>`, le relire égal (à la précision Postgres), et vérifier une borne de purge/clôture autour de J+30/J+7 à la seconde près (AC #4, #5).
**Fichiers** : `src/test_support/mod.rs` ou un module de test dédié
**Dépend de** : T-13-04, T-13-09, T-13-10
**Critère d'acceptation** : les deux tests passent ; l'unicité du report_token et les bornes temporelles sont vérifiées.
**Effort estimé** : ~40 min
- [x] Réalisée

---

### T-13-16 Finalisation : suite verte, clippy, README

**Description** : Faire tourner la suite COMPLETE (`TESTCONTAINERS_RYUK_DISABLED=true cargo test`) verte, `cargo clippy` sans nouveau warning. Vérifier qu'aucune référence SQLite ne subsiste (feature, `sqlite://`, `libsqlite3-sys`). Mettre à jour le README : section dev local (`docker compose up`, `cargo run`, `cargo run --bin seed_demo`), prérequis Docker/Podman pour les tests (+ note `TESTCONTAINERS_RYUK_DISABLED=true`), section déploiement Clever Cloud (addon PostgreSQL, `DATABASE_URL` issue de l'addon). Mettre à jour la mention "SQLite via SQLx" en PostgreSQL. Aucun em dash.
**Fichiers** : `README.md`, (vérification transverse)
**Dépend de** : T-13-06 à T-13-15
**Critère d'acceptation** : suite complète verte sous Postgres, clippy propre, aucune trace SQLite résiduelle, README à jour sans em dash.
**Effort estimé** : ~40 min
- [x] Réalisée (suite 654 passed / 0 failed / 1 ignored ; clippy 0 nouveau lint vs baseline, -3 au total ; sqlx-sqlite/libsqlite3-sys deps optionnelles hors graphe de build ; README/CLAUDE/GUIDE a jour)

---

## Récapitulatif des dépendances

- Fondation : T-13-01 (Cargo/pool/init_db), T-13-02 (migrations), T-13-03 (docker-compose), T-13-04 (helper testcontainers), T-13-05 (bascule des montages -> binaire de test compile).
- Portage par lots (dépendent de T-13-05, certains de T-13-06/07) : T-13-06 assessment+dates, T-13-07 campaign, T-13-08 invitation/response/trigger/antiabuse, T-13-09 purge, T-13-10 scheduler, T-13-11 routes questionnaire/report/public_report, T-13-12 routes/enrich, T-13-13 routes/extended+email.
- Finalisation : T-13-14 seed dev-only, T-13-15 tests migration+dates, T-13-16 suite verte + clippy + README.

Démarrer par `/implement T-13-01`.
