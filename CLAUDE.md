# CLAUDE.md

Mémoire projet chargée automatiquement par Claude Code à chaque session.

## Projet

**Lunatech AI Audit** : web app gratuite offerte par Lunatech à ses clients. À partir du SIREN d'une entreprise, on enrichit automatiquement le dossier via APIs publiques, on fait passer un questionnaire court de 10 à 12 questions, on évalue la faisabilité d'un cas d'usage AI, et on génère un rapport PDF avec un plan d'action 30-60-90 jours.

## Stack technique

- **Langage** : Rust 2021 edition.
- **Web** : Axum 0.7 + Tokio.
- **Templates** : Askama.
- **Frontend léger** : HTMX + Alpine.js + Chart.js (CDN).
- **Storage** : PostgreSQL via SQLx (backend unique dev, test et prod ; tests sur Postgres jetable via testcontainers).
- **HTTP client** : reqwest avec rustls.
- **HTML scraping** : scraper.
- **PDF** : Typst **imposé** (template `.typ` compilé à la volée depuis Rust). Plotters pour les SVG embedded dans le PDF.
- **Logs** : tracing + tracing-subscriber.

Voir `Cargo.toml` pour les versions exactes.

## Méthodologie d'évaluation

Le score combine 3 sources triangulées (voir `specs/00-foundations/SCORING.md`) :

```
score_global = 0.4 × score_externes + 0.4 × score_self + 0.2 × score_usecase
```

Référentiel : 6 piliers du Cisco AI Readiness Index (Strategy, Data, Infrastructure, Talent, Governance, Culture). Niveaux de maturité dérivés du AI-CAM (Bruton et al. 2023, 5 niveaux de 0 à 4).

## Conventions de code

- **Bilingue français + anglais** pour toutes les chaînes utilisateur. Le français est la langue par défaut, l'anglais est explicitement supporté. Le choix est exposé à l'utilisateur (toggle UI ou route préfixée `/fr/`, `/en/`) et persisté côté serveur. Les commentaires de code restent en français pour rester idiomatiques au projet. Les noms de champs JSON exposés restent en français pour l'API publique, sauf indication contraire dans la spec concernée.
- **Anglais** pour les identifiants Rust (noms de structs, fonctions, modules) pour rester idiomatique.
- **Pas de em dash** dans les textes utilisateur (règle d'entreprise Lunatech).
- **Pas d'emoji** dans le code ou les documents générés sauf demande explicite.
- **Erreurs** : type unifié `AppError` dans `src/error.rs`, `?` partout.
- **Async** : Tokio runtime principal, tous les appels externes en async avec timeout 3 secondes.
- **Graceful degradation** : si une API publique échoue, on continue avec les autres et on enregistre `null` dans l'enrichment.
- **Pas de unwrap** en prod, sauf init au démarrage avec message clair.
- **Documentation Rust** : doc-comment `///` sur tout pub item avec exemple si pertinent.

## Structure du projet

```
lunatech-ai-audit/
├── CLAUDE.md                  # ce fichier
├── GUIDE.md                   # mode d'emploi du workflow SDD
├── Cargo.toml
├── README.md
├── .claude/
│   ├── agents/                # sous-agents spécialisés
│   └── commands/              # slash commands SDD
├── specs/
│   ├── 00-foundations/        # specs fondatrices (méthodo, architecture)
│   ├── templates/             # templates de spec, plan, tasks
│   └── NN-<feature>/          # une spec par feature
├── src/                       # code Rust
├── templates/                 # templates Askama HTML
├── static/                    # CSS, JS, images
├── migrations/                # SQLx
└── data/                      # benchmarks et seed data
```

## Workflow SDD

On utilise **Spec-Kit** (GitHub, fin 2025) :

1. `/specify <feature>` → crée `specs/NN-<slug>/spec.md` (le quoi, pas le comment).
2. `/plan` → produit `specs/NN-<slug>/plan.md` (architecture, choix techniques).
3. `/tasks` → produit `specs/NN-<slug>/tasks.md` (liste atomique, ordonnée, testable).
4. `/implement <task-id>` → délègue aux agents pour réaliser la tâche.
5. `/review` → relecture par l'agent reviewer avant commit.

Voir `GUIDE.md` pour la démarche détaillée et des exemples.

## Sous-agents disponibles

| Agent | Quand l'utiliser |
|---|---|
| `spec-writer` | Transformer une idée vague en spec.md complète. |
| `rust-architect` | Concevoir un module, choisir un crate, structurer une zone du code. |
| `rust-coder` | Écrire ou modifier du code Rust en suivant les conventions. |
| `api-researcher` | Documenter une API publique avant de coder le client. |
| `test-engineer` | Concevoir la stratégie de tests et écrire unit, integration, property-based. |
| `code-reviewer` | Auditer le code avant commit (sécurité, perf, conventions, anti-patterns). |

Claude Code peut les invoquer explicitement (`@spec-writer ...`) ou les laisser être choisis automatiquement. Dans le workflow standard, `/implement` chaîne `rust-coder` puis `test-engineer`, et `/review` délègue à `code-reviewer`.

## Fichiers de référence à connaître

- `specs/00-foundations/ARCHITECTURE.md` : architecture web, flux utilisateur, modèle de données.
- `specs/00-foundations/QUESTIONNAIRE.md` : 10 à 15 questions exactes, mappées à leurs sources.
- `specs/00-foundations/PUBLIC_DATA_SOURCES.md` : 8 APIs publiques utilisées, endpoints, signaux dérivés.
- `specs/00-foundations/SCORING.md` : formule, dimensions, percentile, plan 30-60-90.
- `specs/00-foundations/BENCHMARK_DATA.md` : structure du benchmark sectoriel.
- `specs/00-foundations/RESEARCH_BASE.md` : références académiques citées dans le rapport.

## Différenciateurs vs concurrents

Voir `specs/00-foundations/RESEARCH_BASE.md` pour la cartographie complète. En résumé :

- 5 minutes au lieu de 20 à 30.
- 10 à 12 questions au lieu de 30 à 50.
- Triangulation signaux externes + déclaratif + cas d'usage (concurrents = pur déclaratif).
- Plan 30-60-90 actionnable (concurrents = score abstrait).
- Méthodologie publique citant Cisco, NIST AI RMF, Bruton 2023, Schaefer 2024.

## Règles d'or

1. **Spec d'abord, code ensuite.** Pas de code écrit sans spec.md validée.
2. **Tâche atomique = test possible.** Chaque tâche se termine par une vérification observable.
3. **Pas d'em dash, pas d'emoji** dans les sorties utilisateur.
4. **Citer la source** dans les commentaires Rust quand un calcul ou seuil vient d'une référence académique.
5. **Graceful degradation** sur tous les appels externes.
