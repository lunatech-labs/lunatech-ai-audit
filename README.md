# Lunatech AI Audit

Outil gratuit d'auto-évaluation AI-Readiness offert par Lunatech à ses clients et prospects.

À partir du SIREN d'une entreprise, l'app interroge plusieurs services publics pour pré-remplir un dossier, fait répondre un questionnaire court de 20 à 25 questions sur 7 dimensions de maturité, calcule un score sur 100 comparé à un benchmark sectoriel, et génère un rapport PDF avec recommandations d'actions priorisées.

## Stack

- Backend: Rust + Axum + Tokio
- Templates: Askama
- Frontend: HTMX + Alpine.js + Chart.js (radar et barres)
- Storage: SQLite via SQLx
- PDF: Typst
- Enrichissement: INSEE Sirene, Recherche d'Entreprises, BODACC, France Travail, GitHub, scraping HTML

## Quick start

```bash
cp .env.example .env
cargo run
# puis ouvrir http://localhost:3000
```

## Structure

```
lunatech-ai-audit/
├── Cargo.toml
├── src/
│   ├── main.rs              # entrypoint
│   ├── config.rs            # chargement .env
│   ├── error.rs             # types d'erreur
│   ├── routes/              # handlers Axum (home, questionnaire, enrich, report)
│   ├── models/              # types métier (assessment, company, score)
│   ├── scoring/             # calcul des 7 dimensions et benchmark
│   ├── enrichment/          # clients API publics
│   └── report/              # génération PDF
├── templates/               # vues Askama
├── static/                  # CSS, JS, images
├── migrations/              # SQLx migrations
├── data/                    # benchmarks et catalogue de recommandations
└── docs/                    # specs détaillées
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Questionnaire](docs/QUESTIONNAIRE.md)
- [Sources de données publiques](docs/PUBLIC_DATA_SOURCES.md)
- [Méthodologie de scoring](docs/SCORING.md)
- [Données de benchmark](docs/BENCHMARK_DATA.md)

## Roadmap V1

1. Scaffold + routes home et questionnaire (statique)
2. Connecteur INSEE Sirene + Recherche d'Entreprises
3. Logique de scoring + benchmark sectoriel hardcodé
4. Page résultats avec radar et recommandations
5. Génération PDF
6. Enrichissement complet (France Travail, GitHub, scraping)
7. Persistence des audits anonymisés pour affiner le benchmark
