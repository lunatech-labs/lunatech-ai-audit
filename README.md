# Lunatech AI Audit

Outil web gratuit d'auto-evaluation AI Readiness, offert par Lunatech a ses clients et prospects.

A partir d'un **SIREN ou d'un nom d'entreprise**, l'application identifie l'entite (avec desambiguisation quand plusieurs entreprises correspondent au nom), enrichit automatiquement le dossier via plusieurs APIs publiques, fait passer un questionnaire court de 10 a 12 questions, calcule un score sur 100 sur les 6 piliers du Cisco AI Readiness Index, le compare a un benchmark sectoriel, et genere un rapport PDF avec un plan d'action 30-60-90 jours. Un mode **audit etendu** permet d'inviter 3 a 8 collegues pour trianguler le ressenti par profil.

Le rendu utilisateur est bilingue francais et anglais ; l'affichage est actuellement epingle en francais (les traductions anglaises existent et sont pretes a etre reactivees).

## Captures d'ecran

Les captures vivent dans `docs/screenshots/` (a ajouter). Ecrans recommandes :

- `home.png` : page d'accueil et champ SIREN ou nom.
- `select-entity.png` : page de selection d'entite (desambiguisation par nom).
- `results.png` : page de resultats (score, radar, plan 30-60-90).
- `report.png` : premiere page du rapport PDF.
- `extend-tracking.png` : suivi d'un audit etendu.

## Stack technique

- Backend : Rust 2021, Axum 0.7, Tokio.
- Templates : Askama.
- Frontend leger : HTMX, Alpine.js, Chart.js (CDN).
- Storage : PostgreSQL via SQLx (backend unique en dev, test et prod). Tests sur un Postgres jetable via testcontainers.
- HTTP client : reqwest (rustls).
- PDF : Typst (polices embarquees), Plotters pour les graphiques.
- Email : trait `EmailProvider` (Resend, SMTP via lettre, ou stub de dev).
- Enrichissement : INSEE Sirene, Recherche d'Entreprises, BODACC, France Travail, GitHub, scraping HTML.

## Demarrage rapide

L'application a besoin d'un PostgreSQL. En local, un `docker compose` est fourni :

```bash
cp .env.example .env
docker compose up -d          # lance PostgreSQL 16 sur localhost:5432
cargo run                     # applique les migrations au demarrage
cargo run --bin seed_demo     # optionnel : charge l'audit de demo (/audit/demo/result)
# puis ouvrir http://localhost:3000
```

`docker compose` et `podman compose` fonctionnent tous deux. Les migrations sont appliquees automatiquement par `init_db` au demarrage du serveur.

Le binaire `seed_demo` est reserve au developpement : il insere une ligne d'audit de demonstration (idempotent). Il ne doit pas etre lance en production.

En developpement, `EMAIL_PROVIDER=stub` (defaut) : aucun email n'est reellement envoye, les messages (avec leurs liens) sont journalises dans la console.

## Configuration

Toutes les options se passent par variables d'environnement (voir `.env.example`). Les principales :

| Variable | Defaut | Role |
|---|---|---|
| `PORT` | (absent) | Port d'ecoute. Injecte par les PaaS (Clever Cloud) ; prime sur `APP_BINDING_ADDRESS`. |
| `APP_BINDING_ADDRESS` | `0.0.0.0:3000` | Hote et port d'ecoute en local. |
| `DATABASE_URL` | `postgres://audit:audit@localhost:5432/audit` | Chaine de connexion PostgreSQL. Sur Clever Cloud, alimentee depuis `POSTGRESQL_ADDON_URI`. |
| `DATABASE_MAX_CONNECTIONS` | `5` | Taille du pool de connexions PostgreSQL. |
| `BASE_URL` | `http://localhost:3000` | URL publique, sert a construire les liens de partage. |
| `EMAIL_PROVIDER` | `stub` | `stub`, `resend` ou `smtp`. |
| `EMAIL_PROVIDER_API_KEY` | | Cle Resend (si provider resend). |
| `SMTP_HOST` / `SMTP_LOGIN` / `SMTP_PASSWORD` / `SMTP_PORT` | | Relais SMTP (si provider smtp). |
| `INSEE_API_KEY` | | Cle INSEE Sirene (sinon degradation gracieuse). |
| `FRANCE_TRAVAIL_CLIENT_ID` / `FRANCE_TRAVAIL_CLIENT_SECRET` | | OAuth France Travail. |
| `GITHUB_TOKEN` | | Augmente le quota GitHub (optionnel). |
| `SCHEDULER_INTERVAL_SECS` | `900` | Intervalle de scan du scheduler (cloture, purge RGPD). |
| `PDF_RENDER_TIMEOUT_SECS` | `5` | Garde-fou de rendu PDF (ne pas relever en prod sans revoir le SLA). |
| `RUST_LOG` | `lunatech_ai_audit=debug` | Niveau de log. |

Toute API publique qui echoue est traitee en degradation gracieuse : l'audit continue avec les autres sources.

## Tests

Les tests d'acces base montent un PostgreSQL jetable via testcontainers. Un moteur de conteneurs (Docker ou Podman) doit donc etre installe et joignable.

```bash
cargo test
```

Sous Podman, le reaper Ryuk de testcontainers est instable ; on le desactive :

```bash
TESTCONTAINERS_RYUK_DISABLED=true cargo test
# si le socket n'est pas detecte automatiquement :
DOCKER_HOST=unix:///var/run/docker.sock TESTCONTAINERS_RYUK_DISABLED=true cargo test
```

Plus de 640 tests (unitaires, integration via routeur reel et wiremock, e2e). Chaque test base obtient une base ephemere isolee servie par un conteneur partage. Les tests qui compilent un PDF Typst sont serialises (`#[serial(typst)]`).

## Structure

```
lunatech-ai-audit/
├── Cargo.toml
├── src/
│   ├── main.rs              # entrypoint, init DB, bind serveur
│   ├── config.rs            # chargement des variables d'environnement
│   ├── error.rs             # type d'erreur unifie AppError
│   ├── i18n/                # catalogue bilingue FR/EN
│   ├── routes/              # handlers Axum (home, questionnaire, enrich, report, extended)
│   ├── models/              # types metier (assessment, company, score)
│   ├── scoring/             # 6 dimensions Cisco, benchmark, recommandations
│   ├── enrichment/          # clients API publics + detection d'entree (SIREN/SIRET/nom)
│   ├── extended/            # audit etendu multi-repondants (spec 02)
│   ├── scheduler/           # tache periodique (cloture, purge RGPD)
│   ├── email/               # providers email
│   └── report/              # generation PDF Typst
├── templates/               # vues Askama HTML + sections Typst du rapport
├── static/                  # CSS, JS, polices, images
├── migrations/              # migrations SQLx
├── locales/                 # chaines fr.toml et en.toml
├── data/                    # benchmark sectoriel et seed
└── specs/                   # specifications (Spec-Kit)
```

## Documentation

Les fondations sont dans `specs/00-foundations/` :

- [Architecture](specs/00-foundations/ARCHITECTURE.md) : flux utilisateur, modele de donnees.
- [Questionnaire](specs/00-foundations/QUESTIONNAIRE.md) : questions et mappage aux sources.
- [Sources de donnees publiques](specs/00-foundations/PUBLIC_DATA_SOURCES.md) : APIs et signaux derives.
- [Methodologie de scoring](specs/00-foundations/SCORING.md) : formule, dimensions, percentile, plan 30-60-90.
- [Donnees de benchmark](specs/00-foundations/BENCHMARK_DATA.md) : structure du benchmark sectoriel.
- [Design system](specs/00-foundations/DESIGN_SYSTEM.md) : theme ivoire et bordeaux, composants, accessibilite.
- [Base de recherche](specs/00-foundations/RESEARCH_BASE.md) : references academiques citees.

Chaque feature a sa spec sous `specs/NN-<feature>/` (spec, plan, tasks). Le workflow est decrit dans `GUIDE.md`.

## Deploiement (Clever Cloud)

L'application est concue pour un deploiement Rust sur Clever Cloud. Points cles :

- **Port** : Clever Cloud injecte `PORT` ; l'application l'ecoute automatiquement (sinon `APP_BINDING_ADDRESS`). Aucune configuration de port a faire.
- **Base de donnees** : le systeme de fichiers Clever Cloud est ephemere ; l'application utilise PostgreSQL. Attacher l'addon **PostgreSQL** manage : il expose `POSTGRESQL_ADDON_URI`, a recopier dans `DATABASE_URL`. Les migrations sont appliquees automatiquement au demarrage.
- **Instance unique (recommande)** : le scheduler (cloture des campagnes, envoi des rapports, purge RGPD) tourne en tache interne sur chaque instance. On recommande donc de fixer le scaling horizontal a 1. Cette recommandation tient a l'efficacite, pas a la correction : les operations sont idempotentes et l'envoi de rapport est protege par un claim atomique (`UPDATE ... WHERE state = 'closed'`), donc plusieurs instances ne produiraient ni double envoi ni double purge, seulement du travail duplique (PDF rendus pour rien par les instances perdantes). Pour un vrai multi-instance, voir le modele de concurrence documente en tete de `src/scheduler/mod.rs` (verrou consultatif Postgres, claim avant rendu, `FOR UPDATE SKIP LOCKED`, ou scheduler externalise).
- **Secrets** : definir dans la console Clever Cloud `BASE_URL` (domaine public), `EMAIL_PROVIDER` et ses cles, les cles d'API publiques, `RUST_LOG`.
- **Health check** : endpoint `GET /health` disponible.
- **Seed de demo** : les donnees de demonstration ne sont jamais chargees automatiquement. Elles ne sont presentes que si l'on lance explicitement `cargo run --bin seed_demo` (a reserver au developpement, jamais en production).

## Methodologie

Le score combine trois sources triangulees (signaux externes, declaratif, cas d'usage). Referentiel : 6 piliers du Cisco AI Readiness Index ; niveaux de maturite derives du AI-CAM (Bruton et al. 2023). Voir `specs/00-foundations/SCORING.md` et `RESEARCH_BASE.md`.

## Licence

Distribue sous licence Apache 2.0. Voir le fichier [LICENSE](LICENSE) pour le texte complet.
