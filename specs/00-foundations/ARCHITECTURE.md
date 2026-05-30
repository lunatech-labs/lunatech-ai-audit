# Architecture

## Vue d'ensemble

Application web monolithique en Rust. Un seul binaire qui sert HTML server-side via Askama, expose des endpoints HTMX pour l'interactivité progressive, et appelle des APIs publiques pour enrichir les données entreprise.

```
                ┌──────────────────────────────────────────┐
   Navigateur ──┤ Pages HTML (Askama) + HTMX + Chart.js    │
                └──────────────────────────────────────────┘
                                 │ HTTP
                                 ▼
                ┌──────────────────────────────────────────┐
                │  Axum (Rust)                             │
                │  ┌────────────────────────────────────┐  │
                │  │ Routes: /, /audit, /enrich,        │  │
                │  │ /score, /report.pdf                │  │
                │  └────────────────────────────────────┘  │
                │  ┌────────────────────────────────────┐  │
                │  │ Scoring engine (7 dimensions)      │  │
                │  └────────────────────────────────────┘  │
                │  ┌────────────────────────────────────┐  │
                │  │ Enrichment clients (8 sources)     │  │
                │  └────────────────────────────────────┘  │
                │  ┌────────────────────────────────────┐  │
                │  │ PDF generator (Typst)              │  │
                │  └────────────────────────────────────┘  │
                └──────────────────────────────────────────┘
                          │              │
                          ▼              ▼
                  ┌───────────┐  ┌──────────────────────┐
                  │ SQLite    │  │ APIs publiques       │
                  │ (audits)  │  │ INSEE, BODACC, ...   │
                  └───────────┘  └──────────────────────┘
```

## Flux utilisateur

1. Page d'accueil : champ SIREN ou nom d'entreprise + bouton Démarrer.
2. Phase d'enrichissement : appels parallèles aux APIs publiques (3 à 5 secondes), barre de progression HTMX. Résultats résumés à l'écran (raison sociale, secteur, effectif, signaux AI détectés).
3. Questionnaire : 7 étapes (une par dimension), 3 à 4 questions chacune, sliders et boutons radio illustrés. Sauvegarde auto après chaque étape.
4. Page résultats : score global, radar interactif, comparaison vs benchmark sectoriel, top 5 forces, top 5 écarts, plan d'action priorisé.
5. Téléchargement rapport PDF marqué Lunatech, optionnel saisie email pour recevoir le PDF + être recontacté.

## Modèle de données

Table `assessment`
- id UUID
- siren TEXT
- company_name TEXT
- naf_code TEXT
- size_bucket TEXT
- created_at DATETIME
- completed_at DATETIME
- answers JSON
- enrichment JSON
- score_global REAL
- scores_by_dimension JSON
- email TEXT NULLABLE
- consent_recontact BOOLEAN

Table `benchmark_snapshot`
- naf_section TEXT (A à U)
- size_bucket TEXT
- dimension TEXT
- p25 REAL
- p50 REAL
- p75 REAL
- sample_size INTEGER
- updated_at DATETIME

## Module map (src/)

- `main.rs` : bootstrap Tokio, init DB, init Axum router, charge config
- `config.rs` : struct AppConfig depuis .env. L'adresse d'ecoute est configuree par une cle unique `APP_BINDING_ADDRESS` (hote et port en une seule valeur, ex 0.0.0.0:3000), au lieu de champs host et port separes.
- `error.rs` : `AppError` impl `IntoResponse`
- `routes/`
  - `home.rs` : `GET /`
  - `questionnaire.rs` : `GET /audit/:id/step/:n`, `POST /audit/:id/step/:n`
  - `enrich.rs` : `POST /audit` (création) qui lance l'enrichissement
  - `report.rs` : `GET /audit/:id/result`, `GET /audit/:id/report.pdf`
- `models/` : `Assessment`, `Company`, `DimensionScore`, `Recommendation`
- `scoring/` :
  - `dimensions.rs` : calcul de chaque dimension à partir des réponses
  - `benchmark.rs` : lookup percentile par secteur et taille
- `enrichment/` : un fichier par source publique (voir PUBLIC_DATA_SOURCES.md)
- `report/` :
  - `pdf.rs` : template Typst + rendu
  - `charts.rs` : génération SVG des graphiques pour embed dans le PDF

## Choix techniques

- **SQLite** plutôt que Postgres : zéro ops, suffisant pour un outil free tier. Migration vers Postgres triviale via SQLx si besoin.
- **Askama + HTMX** plutôt que SPA : moins de code, SEO natif, pas de bundler JS, on garde tout en Rust.
- **Typst** plutôt que `printpdf` : rendu typographique nettement supérieur, syntaxe proche de Markdown, gestion native des graphiques et tableaux.
- **Pas de queue asynchrone V1** : enrichissement et scoring tiennent en moins de 5 secondes. Si on dépasse, on bascule sur tokio::spawn + polling HTMX.

## Performance

Toutes les requêtes APIs externes sont parallélisées avec `tokio::join!`. Timeout par requête : 3 secondes. Si une source échoue, on continue avec les autres (graceful degradation).
