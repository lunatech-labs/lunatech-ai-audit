# GUIDE - Comment développer ce projet avec Claude Code

Ce projet utilise **Spec-Driven Development (SDD)** + **agentic coding avec Claude Code CLI**. Ce guide t'accompagne pas à pas, de l'installation à ton premier commit.

## 1. Prérequis (une seule fois)

### Installer Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustc --version       # vérifier
```

### Installer Claude Code CLI

```bash
npm install -g @anthropic-ai/claude-code
# ou
brew install anthropic/claude/claude-code
```

Vérification :

```bash
claude --version
```

### Première authentification

```bash
cd ~/Projects/lunatech-ai-audit
claude
# puis suivre les instructions pour t'authentifier (compte Anthropic)
```

## 2. Comprendre la structure du projet

```
lunatech-ai-audit/
├── CLAUDE.md                  <- mémoire projet (lue automatiquement par Claude Code)
├── GUIDE.md                   <- ce fichier
├── Cargo.toml                 <- dépendances Rust
├── README.md
├── .claude/
│   ├── agents/                <- 6 sous-agents (spec-writer, rust-architect, rust-coder, api-researcher, test-engineer, code-reviewer)
│   └── commands/              <- slash commands (/specify, /plan, /tasks, /implement, /review, /research, /constitution)
├── specs/
│   ├── 00-foundations/        <- specs fondatrices (déjà écrites)
│   ├── templates/             <- templates de spec, plan, tasks
│   └── NN-<feature>/          <- une feature = un dossier avec spec.md, plan.md, tasks.md
├── src/                       <- code Rust (squelette déjà en place)
├── templates/                 <- templates Askama HTML
├── static/                    <- CSS, JS, images
├── migrations/                <- SQLx
└── data/                      <- benchmarks, recommandations
```

## 3. Lancer une session Claude Code

Dans un terminal :

```bash
cd ~/Projects/lunatech-ai-audit
claude
```

Au lancement, Claude Code lit automatiquement :
- `CLAUDE.md` (conventions, stack, méthodologie)
- Les agents dans `.claude/agents/`
- Les commands dans `.claude/commands/`

Tu peux maintenant utiliser les slash commands.

## 4. Workflow SDD complet (le cycle de base)

```
/constitution    -> rappelle les règles d'or
/specify <idée>  -> crée specs/NN-<slug>/spec.md
/plan            -> crée specs/NN-<slug>/plan.md
/tasks           -> crée specs/NN-<slug>/tasks.md
/implement T-NN-01 -> exécute la tâche 1
/implement T-NN-02 -> ...
/review          -> audit avant commit
git commit       -> tu valides
```

## 5. Premier exercice guidé : terminer le squelette

Le code Rust actuel est un squelette qui compile mais avec beaucoup de TODOs. Le rapport PDF, par exemple, est un stub. Refaisons-le proprement en SDD.

### Étape 5.1 : vérifier que tout compile

```bash
cd ~/Projects/lunatech-ai-audit
cargo check
```

Si erreurs, signale-les à Claude Code :

```
J'ai cargo check qui échoue avec : <colle l'erreur>
Peux-tu corriger ?
```

### Étape 5.2 : créer ta première spec

Dans Claude Code, tape :

```
/specify Générer un rapport PDF complet à la fin de l'audit, avec radar des 6 dimensions, score global, comparaison sectorielle, top 3 forces, top 3 écarts, et plan d'action 30-60-90 jours. Marqué Lunatech, prêt à envoyer au client.
```

L'agent `spec-writer` te posera 2 à 4 questions de clarification (audience, contenu du PDF, etc.), puis créera `specs/01-pdf-report/spec.md`.

### Étape 5.3 : générer le plan

```
/plan
```

L'agent `rust-architect` choisira Typst vs printpdf, listera les crates, décrira les modules, et créera `specs/01-pdf-report/plan.md`.

### Étape 5.4 : décomposer en tâches

```
/tasks
```

Tu obtiens `specs/01-pdf-report/tasks.md` avec ~5 à 10 tâches numérotées.

### Étape 5.5 : implémenter

```
/implement T-01-01
```

`/implement` chaîne automatiquement deux agents : `rust-coder` écrit le code et lance `cargo check`, puis `test-engineer` écrit ou complète les tests. La tâche est cochée dans `tasks.md` une fois `cargo test` au vert.

Tu vérifies, puis :

```
/implement T-01-02
```

Et ainsi de suite.

### Étape 5.6 : review avant commit

```
/review
```

`/review` délègue à l'agent `code-reviewer` qui audite tes changements en profondeur (bloquants, suggestions, sécurité, perf, conventions, tests, build). Il produit un rapport structuré avec un verdict Mergeable / À corriger / Refacto. Tu appliques les corrections, puis :

```bash
git add .
git commit -m "feat(report): générateur PDF complet avec radar et plan 30-60-90"
```

## 6. Idées de features pour s'entraîner

Une fois le PDF terminé, voici l'ordre suggéré :

1. **`/specify` : Intégration France Travail avec OAuth2.** Authentifier, requêter, compter les offres data/AI, alimenter le scoring.
2. **`/specify` : Page de résultats interactive avec Chart.js.** Radar + barres comparatives en HTML + JS.
3. **`/specify` : Persistance des audits anonymisés.** Stocker les réponses sans SIREN ni email pour alimenter le benchmark interne.
4. **`/specify` : Recommandations dynamiques basées sur les dimensions faibles.** Catalogue dans `data/recommendations.json`, sélection par score.
5. **`/specify` : Email du PDF au client.** Form RGPD compliant, envoi via SMTP.
6. **`/specify` : Multilingue FR/EN/NL.** Pour les clients Lunatech aux Pays-Bas.

## 7. Bonnes pratiques

### Ne pas court-circuiter la spec

Tentation : "c'est trivial, je code direct". Mauvais réflexe. Une spec mal écrite coûte 10x plus tard. Toujours `/specify` → `/plan` → `/tasks` → `/implement`, même pour les petites features.

### Branches Git par feature

```bash
git checkout -b feat/01-pdf-report
# /specify, /plan, /tasks, /implement...
git push -u origin feat/01-pdf-report
# PR + merge
```

### Garder les specs versionnées

Les specs sont du code. Elles vivent dans `git`, sont reviewées en PR comme le reste.

### Mettre à jour CLAUDE.md

Quand une convention change (nouveau crate adopté, nouvelle règle), édite `CLAUDE.md`. Toutes les sessions futures la verront.

### Itérer sur les agents

Si un agent te déçoit (par exemple il n'utilise pas assez les fondations), édite son fichier dans `.claude/agents/<nom>.md` et précise mieux les attentes.

## 8. Commandes utiles hors Claude Code

```bash
# Compiler
cargo check                  # vérif rapide
cargo build                  # build dev
cargo build --release        # build optimisé

# Tester
cargo test
cargo test -- --nocapture    # avec println! visibles

# Lancer l'app
cargo run

# Format et lint
cargo fmt
cargo clippy -- -D warnings

# DB
docker compose up -d                              # PostgreSQL local
psql postgres://audit:audit@localhost:5432/audit  # inspect manuel
```

## 9. Débuguer un agent

Si un agent fait n'importe quoi :

1. Ouvre `.claude/agents/<nom>.md` et lis ses instructions.
2. Ajoute des règles plus strictes ou plus d'exemples.
3. Relance ta commande.

Si Claude Code ne reconnaît pas une slash command :

1. Vérifie le frontmatter (YAML en haut du fichier `.claude/commands/<nom>.md`).
2. Vérifie l'extension `.md`.
3. Relance Claude Code.

## 10. Suite immédiate suggérée

Maintenant que le setup est prêt, lance dans un terminal :

```bash
cd ~/Projects/lunatech-ai-audit
cargo check
```

Puis :

```bash
claude
```

Et essaie :

```
/constitution
```

Pour valider que les agents et commands sont bien chargés.

Ensuite enchaîne sur :

```
/specify Générer un rapport PDF complet pour le client avec radar des 6 dimensions et plan d'action 30-60-90.
```

Et regarde l'agent `spec-writer` travailler.

## Annexe : raccourcis Claude Code utiles

- `/clear` : nettoie le contexte de la session.
- `/exit` : quitter.
- `@filename` : insérer un fichier dans le contexte.
- `Shift+Tab` : basculer auto-accept (à utiliser avec parcimonie).
- `Ctrl+C` : interrompre une réponse en cours.
- `/init` : (si jamais besoin) régénérer CLAUDE.md.

## Annexe : fondations à connaître par cœur

- `specs/00-foundations/ARCHITECTURE.md` : architecture web, flux utilisateur, modèle de données.
- `specs/00-foundations/QUESTIONNAIRE.md` : les 10 à 15 questions exactes.
- `specs/00-foundations/PUBLIC_DATA_SOURCES.md` : les 8 APIs publiques utilisées.
- `specs/00-foundations/SCORING.md` : formule de scoring complète.
- `specs/00-foundations/BENCHMARK_DATA.md` : structure du benchmark sectoriel.
- `specs/00-foundations/RESEARCH_BASE.md` : références académiques citées.
