# Tasks : Rapport PDF V1

**Spec** : `specs/01-pdf-report/spec.md`
**Plan** : `specs/01-pdf-report/plan.md`
**Total** : 13 tâches, estimées ~17 à 21 heures.

## Légende

- [ ] tâche à faire
- [x] tâche complétée

L'ordre ci-dessous est exécutable : chaque tâche ne dépend que de tâches situées plus haut. Le socle (erreurs, polices, World, charts) vient d'abord, puis les données, puis le template Typst, puis le rendu et enfin le handler et les tests.

---

### T-01-01 Ajouter les variantes d'erreur Pdf et Chart

**Description** : Ajouter à l'enum `AppError` les variantes `Pdf(String)` et `Chart(String)` avec leurs messages `thiserror` en français, et vérifier qu'elles retombent dans la branche 500 générique de `IntoResponse` avec `tracing::error!`. Aucune exposition des diagnostics bruts au client.
**Fichiers** : `src/error.rs`
**Dépend de** : aucune
**Critère d'acceptation** : `cargo build` passe ; un test unitaire construit `AppError::Pdf("x".into())` et `AppError::Chart("x".into())` et vérifie que `to_string()` contient le message FR attendu, sans em dash.
**Effort estimé** : ~20 min

- [x] Réalisée

---

### T-01-02 Embarquer les polices Inter et leur module de chargement

**Description** : Ajouter les 4 fichiers Inter (Regular, Medium, SemiBold, Bold, licence OFL) sous `assets/fonts/`, et un petit module qui les charge via `include_bytes!` et les parse en `typst::text::Font`, mis en cache une fois dans un `OnceLock`. Vérifier le budget poids total sous 2 Mo.
**Fichiers** : `assets/fonts/Inter-{Regular,Medium,SemiBold,Bold}.ttf`, `src/report/typst_env.rs` (section fonts) ou `src/report/fonts.rs`
**Dépend de** : aucune
**Critère d'acceptation** : un test unitaire charge les polices et vérifie que la liste contient au moins 4 fontes non vides ; `ls -la assets/fonts` montre un total sous 2 Mo ; pas de `unwrap` (erreur de parsing remontée en `AppError`).
**Effort estimé** : ~40 min

- [x] Réalisée

---

### T-01-03 Implémenter le World Typst sandboxé (LunatechWorld)

**Description** : Implémenter `LunatechWorld` (trait `typst::World`) : `library()` standard en cache, `book()`/`font()` à partir des polices embarquées (T-01-02), `main()`/`source()`/`file()` servant uniquement des sources virtuelles en mémoire (`HashMap<FileId, ...>` alimentée par `include_str!` des `.typ`), `today()` dérivé de `chrono` en UTC. Aucun accès au système de fichiers réel ; tout chemin inconnu renvoie une erreur Typst propre. Caches lourds en `OnceLock`.
**Fichiers** : `src/report/typst_env.rs`, `src/report/mod.rs`
**Dépend de** : T-01-02
**Critère d'acceptation** : `cargo build` passe ; un test instancie `LunatechWorld` avec une source Typst minimale (`= Titre`) et vérifie que `library()`, `book()` et `main()` sont résolus sans panic ; un chemin de fichier inconnu retourne une erreur, pas un panic.
**Effort estimé** : ~60 min

- [x] Réalisée

---

### T-01-04 Générer les SVG radar et barres comparatives (plotters)

**Description** : Réécrire `charts.rs` : `ChartTheme` portant les couleurs Lunatech lues depuis `AppConfig`, `radar_svg(scores, theme)` (6 axes Cisco, polygone client, grille 25/50/75/100, libellés FR) et `comparison_bars_svg(scores, medians, theme)` (barres horizontales client vs médiane p50, médiane absente gérée). Backend `SVGBackend` écrivant dans un `String`, fonctions pures et déterministes, retour `Result<String, AppError>` (variante `Chart`).
**Fichiers** : `src/report/charts.rs`
**Dépend de** : T-01-01
**Critère d'acceptation** : tests unitaires : chaque fonction renvoie un SVG non vide contenant les 6 libellés FR (Stratégie, Données, Infrastructure, Talents, Gouvernance, Culture) ; sortie identique pour une même entrée (déterminisme) ; cas limites scores 0, scores 100 et médiane `None` sans panic.
**Effort estimé** : ~60 min

- [x] Réalisée

---

### T-01-05 Enrichir scoring::Recommendations en ActionItem

**Description** : Faire évoluer le type de recommandations de trois `Vec<String>` vers `Vec<ActionItem>` (titre, description 2 à 3 phrases, `Effort` Faible/Moyen/Eleve, `mapping` vers offre Lunatech ou outil open source), conformément à l'AC 8. Adapter le template `results.html` (ou exposer une vue `Vec<String>` dérivée) pour ne pas casser la page web HTML existante.
**Fichiers** : `src/scoring/*` (recommandations), `templates/results.html`, appelant `routes/report.rs::show_result`
**Dépend de** : aucune
**Critère d'acceptation** : `cargo build` passe ; un test vérifie que `recommendations(...)` renvoie des `ActionItem` non vides répartis sur 30/60/90 jours avec un effort et un mapping renseignés ; la page résultats HTML compile et affiche toujours les recommandations.
**Effort estimé** : ~50 min

- [x] Réalisée

---

### T-01-06 Exposer la médiane sectorielle p50 par dimension

**Description** : Vérifier l'état de `scoring::benchmark::lookup` et exposer/compléter une fonction renvoyant la médiane sectorielle (p50) par dimension pour un `Assessment` (section NAF + tranche d'effectif). Retour optionnel pour dégradation gracieuse si le benchmark est absent.
**Fichiers** : `src/scoring/benchmark.rs` (ou module équivalent)
**Dépend de** : aucune
**Critère d'acceptation** : un test sur un assessment seedé renvoie une médiane p50 par dimension cohérente avec `BENCHMARK_DATA.md` ; un secteur inconnu renvoie `None` sans panic.
**Effort estimé** : ~40 min

- [x] Réalisée

---

### T-01-07 Construire le modèle ReportData et sa fonction build

**Description** : Créer `data.rs` avec `ReportData` et ses sous-structs (`ReportMeta`, `ExecutiveSummary`, `ScoreBlock`, `DimensionBlock`, `UseCaseBlock`, `ActionPlan`/`ActionItem`, `SourceRef`, `Branding`), toutes `Serialize`. Implémenter `ReportData::build(config, assessment, score, recs, medians)` : dérivation du résumé (force = meilleure dimension, écart = pire vs médiane, action = première reco 30 jours), zone de gap (seuils -15 / +15 de `SCORING.md`), niveau AI-CAM et libellés FR, drapeau `partial`, méthodologie codée depuis `RESEARCH_BASE.md` (Cisco, NIST, Sadiq 2021, Bruton 2023, Schaefer 2024, Hradecky 2023, AlSheibani 2024). Injecte les deux SVG (T-01-04). Aucun `unwrap`, les `Option` dégradent proprement.
**Fichiers** : `src/report/data.rs`, `src/report/mod.rs`
**Dépend de** : T-01-04, T-01-05, T-01-06
**Critère d'acceptation** : tests unitaires : `build` sur un assessment complet renseigne les 6 dimensions, la zone de gap correcte aux seuils, le niveau AI-CAM, et `partial = false` ; sur un assessment incomplet `partial = true` et les sections manquantes restent `None` sans panic ; sérialisation JSON réussie.
**Effort estimé** : ~60 min

- [ ] Réalisée

---

### T-01-08 Écrire le thème et les composants Typst

**Description** : Créer `templates/report/theme.typ` (couleurs Lunatech primaire/secondaire, famille Inter, échelles de tailles, helpers de titres) et `templates/report/components.typ` (header, footer avec mention Lunatech, jauge de score visuelle, bandeau "Audit partiel"). Pas d'em dash, pas d'emoji. Métadonnées document via `set document(...)` (title, author Lunatech, keywords).
**Fichiers** : `templates/report/theme.typ`, `templates/report/components.typ`
**Dépend de** : T-01-03
**Critère d'acceptation** : un document Typst de test qui importe `theme.typ` et `components.typ` et appelle la jauge et le bandeau compile sans erreur via `LunatechWorld` ; aucune chaîne ne contient d'em dash.
**Effort estimé** : ~50 min

- [ ] Réalisée

---

### T-01-09 Écrire les 7 sections et l'orchestrateur report.typ

**Description** : Créer les 7 fichiers de section sous `templates/report/sections/` (cover, summary, score, dimensions, usecase, action_plan, methodology) et `report.typ` qui lit `sys.inputs.at("data")`, fait `json.decode`, et compose les sections. Insérer les SVG via `image.decode(..., format: "svg")` avec un court paragraphe alt-text descriptif sous chaque graphique (accessibilité, décision (b)). Adapter la section use case quand `use_case` est `None` et masquer/encadrer les sections quand `partial`.
**Fichiers** : `templates/report/report.typ`, `templates/report/sections/*.typ`
**Dépend de** : T-01-08
**Critère d'acceptation** : compilé avec un `ReportData` complet sérialisé en JSON injecté via `sys.inputs`, `report.typ` produit un document de 8 à 12 pages couvrant les 7 sections ; avec un `ReportData` partiel, le bandeau apparaît et les sections manquantes sont gérées sans erreur de compilation.
**Effort estimé** : ~75 min

- [ ] Réalisée

---

### T-01-10 Implémenter pdf::build (compilation et export)

**Description** : Réécrire `report::pdf::build(data: &ReportData) -> Result<Vec<u8>, AppError>` : sérialiser `ReportData` en JSON, l'injecter dans le champ `inputs` du `LunatechWorld`, compiler `report.typ` via `typst::compile`, exporter en PDF via `typst-pdf`. Concaténer les diagnostics Typst en une chaîne lisible côté serveur mappée en `AppError::Pdf`, jamais exposés bruts. Aucun `unwrap`.
**Fichiers** : `src/report/pdf.rs`
**Dépend de** : T-01-07, T-01-09
**Critère d'acceptation** : test unitaire : `build` sur un `ReportData` complet renvoie un `Vec<u8>` non vide commençant par `%PDF-` ; deux appels successifs donnent des octets identiques (déterminisme, date injectée et non horodatée en interne) ; un template volontairement cassé remonte un `AppError::Pdf` lisible, pas un panic.
**Effort estimé** : ~60 min

- [ ] Réalisée

---

### T-01-11 Réécrire le handler Axum download_pdf

**Description** : Réécrire `routes::report::download_pdf` : charger l'`Assessment`, calculer score et recommandations, lookup médiane (dégradation si absente), construire `ReportData`, compiler le PDF dans `tokio::task::spawn_blocking` (CPU-bound), renvoyer une `Response` avec `Content-Type: application/pdf`, `Content-Disposition: attachment; filename="audit-ai-<siren>-<YYYYMMDD>.pdf"`, `Cache-Control: no-store`. Audit partiel rendu en PDF (décision (a)), jamais de 404.
**Fichiers** : `src/routes/report.rs`
**Dépend de** : T-01-10
**Critère d'acceptation** : `cargo build` passe ; appel manuel `cargo run` puis `GET /audit/:id/report.pdf` renvoie 200, un PDF téléchargeable, le bon nom de fichier daté, et le runtime async n'est pas bloqué.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-01-12 Fournir le logo Lunatech et le brancher en couverture

**Description** : Ajouter `static/img/lunatech-logo.svg` (asset fourni par l'équipe brand) et l'embarquer comme source virtuelle du World pour l'insérer dans la section cover. Prévoir un placeholder propre si le logo final tarde, sans casser la compilation.
**Fichiers** : `static/img/lunatech-logo.svg`, `src/report/typst_env.rs`, `templates/report/sections/cover.typ`
**Dépend de** : T-01-09
**Critère d'acceptation** : la page de couverture du PDF affiche le logo Lunatech (ou le placeholder) avec nom d'entreprise, SIREN, date et titre "Audit AI-Readiness" (AC 3).
**Effort estimé** : ~30 min

- [ ] Réalisée

---

### T-01-13 Tests d'intégration, validité PDF, pages et performance

**Description** : Écrire les tests de la stratégie du plan : integration route (audit complété renvoie 200, bon `Content-Type` et `Content-Disposition` ; audit partiel renvoie 200 avec PDF, pas 404), validité et comptage de pages (8 à 12 via inspection de `/Count` ou crate léger en dev-dependency), présence des titres de section dans le texte extrait, et test de performance chronométré en release assurant `pdf::build` sous 3 secondes. Confirmer manuellement l'ouverture dans Aperçu, Acrobat et Chrome et le poids sous 3 Mo.
**Fichiers** : `tests/report_pdf.rs`, `Cargo.toml` (dev-dependency éventuelle)
**Dépend de** : T-01-11, T-01-12
**Critère d'acceptation** : `cargo test --release` passe : route 200 dans les deux cas, PDF entre 8 et 12 pages, sections présentes, génération sous 3 secondes ; checklist manuelle d'ouverture multi-lecteurs cochée.
**Effort estimé** : ~60 min

- [ ] Réalisée

---

## Suite

Pour démarrer l'implémentation, lancer `/implement T-01-01` dans Claude Code.
