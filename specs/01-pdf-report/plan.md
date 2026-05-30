# Plan : Rapport PDF V1

**Spec** : `specs/01-pdf-report/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Note de recouvrement avec 03-rapport-pdf-client

La spec `03-rapport-pdf-client` couvre un périmètre plus large (envoi d'email, lien tokenisé 30 jours, bilingue FR + EN, numéro de référence `LUNA-...`, page "Prochaines étapes"). La présente spec `01-pdf-report` est le socle minimal et FR uniquement : produire le vrai PDF de 8 a 12 pages a la place du stub, sans email ni tokens ni i18n.

Décision d'architecture : on traite `01` comme la fondation du moteur de rendu (`report::pdf`, `report::charts`, template `.typ`, `ReportData`). La feature `03` viendra par dessus en réutilisant exactement la même fonction de rendu et le même template, en y ajoutant les couches email, i18n et token. Aucun travail jeté. Les structures introduites ici sont pensées pour accueillir `03` (champ `locale` optionnel laissé en français codé en dur en V1, hooks de référence ignorés). On ne réimplémente pas ici ce qui appartient a `03`.

## Architecture

Le module `src/report/` existe déjà avec trois fichiers stub (`mod.rs`, `pdf.rs`, `charts.rs`). On les complète sans changer leur emplacement. On ajoute un fichier `data.rs` pour la construction du `ReportData` et un fichier `typst_env.rs` pour l'implémentation du `typst::World` (sandbox de compilation Typst). Les templates `.typ` vivent sous `templates/report/` a cote des templates Askama existants. Les polices embarquées vivent sous `assets/fonts/`. Le logo Lunatech vit sous `static/img/` (aujourd'hui vide, a fournir).

```
src/
├── report/                  (modifié)
│   ├── mod.rs               (modifié : réexporte build, ReportData)
│   ├── pdf.rs               (réécrit : pilote la compilation Typst)
│   ├── typst_env.rs         (nouveau : impl typst::World en mémoire)
│   ├── data.rs              (nouveau : ReportData + From<&Assessment, &Score, ...>)
│   └── charts.rs            (réécrit : radar + barres via plotters)
├── routes/
│   └── report.rs            (modifié : handler download_pdf, état partiel, headers)
└── error.rs                 (modifié : variantes Pdf, Chart)

templates/
└── report/                  (nouveau)
    ├── report.typ           (entrée : orchestre les 7 sections)
    ├── theme.typ            (couleurs Lunatech, polices, helpers)
    ├── components.typ       (header, footer, jauge, bandeau partiel)
    └── sections/
        ├── cover.typ
        ├── summary.typ
        ├── score.typ
        ├── dimensions.typ
        ├── usecase.typ
        ├── action_plan.typ
        └── methodology.typ

assets/
└── fonts/                   (nouveau, embarqué via include_bytes!)
    ├── Inter-Regular.ttf
    ├── Inter-Medium.ttf
    ├── Inter-SemiBold.ttf
    └── Inter-Bold.ttf
```

### Place dans le flux

```
GET /audit/:id/report.pdf
        │
        ▼
routes::report::download_pdf
        │  Assessment::load (DB)
        │  scoring::compute + scoring::recommendations
        │  benchmark::lookup (médiane sectorielle)
        ▼
report::data::ReportData::build(...)        struct sérialisable
        │
        ▼
report::charts::radar_svg / comparison_bars_svg   2 SVG (plotters)
        │  injectés dans ReportData
        ▼
report::pdf::build(report_data)
        │  sérialise ReportData en JSON
        │  injecte via sys.inputs dans le World Typst
        │  compile templates/report/report.typ
        ▼
Vec<u8> (PDF)  ->  Response avec Content-Disposition + métadonnées
```

## Approche d'intégration Typst depuis Rust

### Décision : crate `typst` embarqué, pas de binaire en sous-process

`Cargo.toml` pin déja `typst = "0.11"` et `typst-pdf = "0.11"`. On confirme ce choix.

| Option | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| Crate `typst` embarqué (in-process) | Pas de dépendance système, pas de spawn, pas de fichier temp, erreurs typées, déploiement d'un seul binaire (cohérent zéro ops) | Il faut implémenter le trait `typst::World` (sandbox de fichiers, polices, dates), API bas niveau | **Retenu** |
| Binaire `typst` en sous-process (`tokio::process::Command`) | API simple (ligne de commande), montée de version Typst découplée | Dépendance système a installer et versionner, I/O fichiers temp, parsing d'erreurs sur stderr fragile, surface d'attaque accrue, contraire au "un seul binaire" | Écarté |

Justification : l'application est livrée comme un binaire unique sans ops (CLAUDE.md). Embarquer Typst évite toute dépendance d'environnement et tout fichier temporaire, et donne des diagnostics structurés. Le coût est l'implémentation du `World`, qui est bornée et réutilisable.

### Passage des données : sys.inputs (JSON)

On sérialise `ReportData` en une chaine JSON et on l'injecte dans le champ `inputs` du `World`. Cote Typst, on lit `sys.inputs.at("data")` puis `json.decode(...)`. On évite les fichiers temp et la concaténation de chaines Typst (risque d'injection et d'erreurs de syntaxe).

| Mécanisme | Verdict | Raison |
|---|---|---|
| `sys.inputs` + `json.decode` | **Retenu** | Découple données et template, pas de fichier temp, pas d'injection de syntaxe Typst |
| Fichier temp `data.json` lu par le template | Écarté | I/O disque inutile, gestion de cycle de vie, concurrence |
| Génération de source Typst par concaténation Rust | Écarté | Fragile, risque d'échappement, illisible |

Les 2 SVG (radar, barres) sont aussi passés comme chaines dans le JSON. Le template les insère via `image.decode(svg_string, format: "svg")` (Typst 0.11 décode le SVG nativement).

### Implémentation du World (`report/typst_env.rs`)

Un `LunatechWorld` qui implémente `typst::World` :

- `library()` : `typst::Library` standard, construite une fois.
- `book()` et `font()` : `FontBook` construit a partir des `Font` chargées depuis les TTF embarqués via `include_bytes!`. Polices figées dans le binaire, zéro accès disque, rendu déterministe (AC 15 de `03`, utile aussi ici pour les tests).
- `main()` / `source()` : la source principale est le contenu de `report.typ`. Les fichiers `.typ` partagés et de section sont embarqués via `include_str!` et exposés par chemin virtuel (`FileId`), résolus en mémoire dans une `HashMap`. Aucun accès au système de fichiers réel : sandbox total.
- `file()` : sert uniquement les bytes virtuels connus (polices, sources). Tout chemin inconnu renvoie une erreur Typst propre.
- `today()` : renvoie la date du jour en UTC, dérivée de `chrono` (déja dépendance).

Le `World` est construit a chaque rendu mais les ressources lourdes et immuables (polices parsées, `Library`, `FontBook`) sont mises en cache dans des `OnceLock` au niveau module pour ne payer le parsing des polices qu'une fois.

### Polices embarquées

Choix : **Inter** pour les titres et le corps, en 4 graisses (Regular, Medium, SemiBold, Bold).

| Police | Licence | Poids 4 graisses | Verdict |
|---|---|---|---|
| Inter | SIL OFL 1.1 | ~1.2 a 1.6 Mo | **Retenu** |
| IBM Plex Sans | SIL OFL 1.1 | ~1.4 Mo | Alternative équivalente, écartée pour cohérence avec l'UI web |
| Source Sans 3 | SIL OFL 1.1 | ~1.3 Mo | Écartée, moins lisible en petites tailles tabulaires |

Justification : une seule famille en plusieurs graisses simplifie la hiérarchie typographique (titres en SemiBold/Bold, corps en Regular, accents en Medium) tout en respectant l'AC 10 (1 famille titres + 1 famille corps, ici la même famille décline les deux roles, ce qui reste cohérent et plus léger). Inter dispose de chiffres tabulaires utiles pour les scores et les pourcentages. Licence OFL compatible embarquement. Budget police total sous 2 Mo, donc PDF final attendu nettement sous 3 Mo une fois les graisses non utilisées par glyphe sous-ensemblées par Typst.

On n'embarque pas de variantes italiques (non utilisées) ni les jeux de glyphes étendus si une version subset est disponible, pour rester léger.

## Génération des SVG (plotters)

`report/charts.rs` produit deux fonctions pures, sans I/O, déterministes :

```rust
/// Radar des 6 dimensions Cisco (scores client), couleurs Lunatech.
pub fn radar_svg(scores: &DimensionScores, theme: &ChartTheme) -> Result<String, AppError>;

/// Barres horizontales : score client vs médiane sectorielle (p50) par dimension.
/// `medians` est optionnel : `None` quand le benchmark sectoriel est absent
/// (graceful degradation), auquel cas seules les barres client sont tracées.
pub fn comparison_bars_svg(scores: &DimensionScores, medians: Option<&DimensionScores>, theme: &ChartTheme) -> Result<String, AppError>;
```

- Backend : `SVGBackend` de plotters (déja activé via feature `svg_backend` dans `Cargo.toml`). On écrit dans un `String` (buffer mémoire), pas de fichier.
- Le radar n'est pas un type natif de plotters. On le dessine manuellement : 6 axes a 60 degrés, polygone du client, grille de fond a 25/50/75/100. C'est borné et testable.
- Les barres comparatives utilisent un dessin de rectangles simple par dimension (client en couleur primaire, médiane en gris secondaire), avec étiquettes FR (Stratégie, Données, Infrastructure, Talents, Gouvernance, Culture).
- `ChartTheme` porte les couleurs Lunatech lues depuis `AppConfig` (`company_primary_color`, `company_secondary_color`), pour ne pas coder les couleurs en dur dans les charts.
- Les SVG produits par plotters référencent des polices par nom. On force une famille présente dans le PDF (Inter) ou on évite tout texte critique dans le SVG en déportant les libellés cote Typst quand c'est plus sur. Décision : libellés d'axes laissés dans le SVG mais la famille est imposée a Inter; les valeurs numériques sensibles a la police sont rendues cote Typst si un écart de rendu apparait au test.

Embarquement : chaque SVG est passé en chaine dans `ReportData`, et le template fait `image.decode(data.radar_svg, format: "svg")`. Aucun fichier intermédiaire.

## Modèle de données

Une struct `ReportData` sérialisable, construite une fois et passée a Typst. Elle agrège tout ce dont le template a besoin pour ne faire aucun calcul cote Typst (le Typst ne fait que de la mise en page).

```rust
/// Données complètes injectées dans le template Typst.
/// Sérialisée en JSON et passée via sys.inputs.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReportData {
    pub meta: ReportMeta,            // entreprise, siren, naf, effectif, date
    pub partial: bool,               // true si audit incomplet (bandeau)
    pub summary: ExecutiveSummary,   // 3 messages clés (force, écart, action)
    pub score: ScoreBlock,           // global, niveau AI-CAM + description, gap
    pub dimensions: Vec<DimensionBlock>, // 6 dimensions : score, médiane, paragraphe
    pub radar_svg: String,           // SVG plotters
    pub comparison_svg: String,      // SVG plotters
    pub use_case: Option<UseCaseBlock>,  // None si non renseigné -> section adaptée
    pub action_plan: ActionPlan,     // 30 / 60 / 90 jours
    pub methodology: Vec<SourceRef>, // Cisco, NIST, papiers académiques
    pub branding: Branding,          // couleurs, nom société, mention pied de page
}

pub struct ReportMeta {
    pub company_name: String,
    pub siren: String,
    pub naf_label: Option<String>,
    pub size_label: Option<String>,
    pub audit_date: String,          // format FR JJ mois AAAA, calculé cote Rust
}

pub struct ScoreBlock {
    pub global: u8,
    pub level_label: String,         // "Niveau 2 - Reproductible"
    pub level_description: String,    // phrase issue de SCORING.md
    pub gap_perception: i8,
    pub gap_zone: GapZone,           // Surevaluation / Coherent / SousEvaluation
}

pub struct DimensionBlock {
    pub key: &'static str,           // "strategy", ...
    pub label_fr: String,            // "Stratégie"
    pub score: u8,
    pub median: Option<u8>,          // p50 sectorielle, None si pas de benchmark
    pub paragraph: String,           // explication du score
}

pub struct ActionItem {
    pub title: String,
    pub description: String,         // 2 a 3 phrases
    pub effort: Effort,              // Faible / Moyen / Eleve
    pub mapping: String,             // offre Lunatech ou outil open source
}

pub struct ActionPlan {
    pub thirty: Vec<ActionItem>,
    pub sixty: Vec<ActionItem>,
    pub ninety: Vec<ActionItem>,
}

pub struct SourceRef {
    pub author_year: String,         // "Bruton et al. 2023"
    pub title: String,
    pub url: String,
}
```

### Provenance des données

| Champ | Source |
|---|---|
| `meta.*` | `Assessment` (DB) + lookup libellé NAF et tranche |
| `score.*`, `dimensions[].score`, `gap_perception` | `scoring::compute(&assessment)` |
| `dimensions[].median` | `scoring::benchmark::lookup(naf_section, size_bucket)` -> p50 |
| `action_plan.*` | `scoring::recommendations(...)` (a enrichir : aujourd'hui `Vec<String>`, voir Migration) |
| `summary.*` | dérivé du score : force = meilleure dimension, écart = pire vs médiane, action = première reco 30 jours |
| `methodology` | constante codée a partir de `RESEARCH_BASE.md` (Cisco, NIST, Sadiq 2021, Bruton 2023, Schaefer 2024, Hradecky 2023, AlSheibani 2024) |
| `branding` | `AppConfig` |

La construction vit dans `report::data::ReportData::build(config, assessment, score, recs, benchmark, charts)`. Aucun `unwrap` : les `Option` (NAF, médiane, use case) dégradent proprement (paragraphe neutre, section comparaison masquée). Cohérent avec la graceful degradation.

## API surface

| Méthode | Path | Description |
|---|---|---|
| GET | /audit/:id/report.pdf | Génère et renvoie le PDF complet (ou partiel) de l'audit |

Fonctions publiques du module :

```rust
// report/data.rs
impl ReportData {
    pub fn build(/* ... */) -> Result<Self, AppError>;
}

// report/charts.rs
pub fn radar_svg(scores: &DimensionScores, theme: &ChartTheme) -> Result<String, AppError>;
pub fn comparison_bars_svg(scores: &DimensionScores, medians: Option<&DimensionScores>, theme: &ChartTheme) -> Result<String, AppError>;

// report/pdf.rs
pub fn build(data: &ReportData) -> Result<Vec<u8>, AppError>;
```

### Handler Axum

`build` est CPU-bound (compilation Typst). Pour ne pas bloquer le runtime async, on l'exécute dans `tokio::task::spawn_blocking`. Le handler reste async (AC : async by default sur I/O, et ici on isole le CPU-bound proprement).

```rust
pub async fn download_pdf(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    let assessment = Assessment::load(&state.db, &id).await?;
    let score = scoring::compute(&assessment);
    let recs = scoring::recommendations(&assessment, &score);
    let medians = scoring::benchmark::lookup(&state.db, &assessment).await.ok(); // dégradation si absent

    let data = report::data::ReportData::build(&state.config, &assessment, &score, &recs, medians)?;

    // Compilation Typst : CPU-bound, isolée du runtime async.
    let pdf_bytes = tokio::task::spawn_blocking(move || report::pdf::build(&data))
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!(e)))??;

    let today = chrono::Utc::now().format("%Y%m%d");
    let filename = format!("audit-ai-{}-{}.pdf", assessment.siren, today);

    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\"")),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        pdf_bytes,
    ).into_response())
}
```

Métadonnées PDF (renseignées dans le template via `set document(...)` Typst) :

- `title` : "Audit AI-Readiness - {company_name}"
- `author` : "Lunatech"
- `keywords` : "AI readiness, audit, Lunatech, {siren}"
- description / sujet : "Diagnostic de maturité AI et plan d'action 30-60-90"
- L'email du client n'apparait jamais dans les métadonnées (cohérent avec la confidentialité, déja explicite dans `03`).

## Décisions tranchées (questions ouvertes de la spec)

### (a) Audit partiel : PDF "Audit partiel" avec bandeau, pas de 404

**Décision : générer un PDF marqué "Audit partiel".** On ajoute un champ `partial: bool` a `ReportData`. Si l'audit n'est pas complété (réponses manquantes, score non calculable sur certaines dimensions), on rend les sections disponibles et on affiche un bandeau visible en couverture et un encart par section manquante ("Section indisponible, questionnaire incomplet"). Pas de 404.

Justification : un 404 sur un livrable attendu casse la confiance et perd l'effet réseau visé par la spec. Le bandeau préserve l'honnêteté du document tout en laissant une valeur tangible. La détection de complétude se fait sur la présence des réponses clés (les 6 dimensions + bloc use case). Tonalité bienveillante, orientée "complétez votre audit pour débloquer ces sections".

### (b) Accessibilité : tags basiques, pas PDF/UA strict en V1

**Décision : tags basiques, pas de conformité PDF/UA stricte.** On vise l'AC 12 : titres hiérarchisés (`heading` Typst produit une structure logique), métadonnées document renseignées, ordre de lecture cohérent, contraste de couleurs suffisant.

Justification : Typst 0.11 ne produit pas encore un balisage PDF/UA complet et certifiable (arbre de structure, alt-text systématique, table des matières taggée). Viser PDF/UA strict en V1 serait un risque de calendrier hors de notre controle (dépend de la roadmap Typst). On documente cette limite et on prévoit alt-text textuel sous chaque graphique (le radar et les barres sont accompagnés d'un court paragraphe descriptif), ce qui couvre l'essentiel du besoin lecteur assisté sans dépendre du balisage natif. Montée vers PDF/UA suivie en backlog quand Typst le supportera.

### (c) Sync vs async + polling : synchrone en V1, isolé via spawn_blocking

**Décision : génération synchrone dans la requête, exécutée en `spawn_blocking`.** La compilation Typst d'un document de 8 a 12 pages avec 2 SVG est attendue bien sous 3 secondes (Typst compile typiquement en dizaines a centaines de ms). On reste donc sur un téléchargement direct, sans polling HTMX, conforme a l'AC 1.

Justification : pas de file d'attente ni de polling tant qu'on tient le budget 3 s. On isole le travail CPU-bound dans `spawn_blocking` pour ne pas affamer le runtime Tokio sous charge. On profile dès les premières tâches (voir risques). Si la mesure réelle dépasse 3 s, bascule documentée vers `tokio::spawn` + statut + polling HTMX, mais ce n'est pas le chemin par défaut.

## Découpage en composants/modules Rust (préparation /tasks)

1. **`report/typst_env.rs`** : `LunatechWorld` (impl `typst::World`), chargement polices embarquées, sources virtuelles, caches `OnceLock`.
2. **`report/charts.rs`** : `radar_svg`, `comparison_bars_svg`, `ChartTheme`, tests de non-régression sur la chaine SVG.
3. **`report/data.rs`** : structs `ReportData` et sous-structs, `ReportData::build`, dérivation du résumé exécutif et de la zone de gap, libellés FR des dimensions et niveaux.
4. **`report/pdf.rs`** : `build(data)` (sérialise JSON, injecte sys.inputs, compile, exporte PDF via `typst-pdf`), mapping des diagnostics Typst vers `AppError::Pdf`.
5. **`templates/report/`** : `theme.typ`, `components.typ`, `report.typ`, et les 7 fichiers de section.
6. **`assets/fonts/`** : 4 fichiers Inter + module de chargement.
7. **`static/img/lunatech-logo.svg`** : logo a fournir (asset, dépend de l'équipe brand).
8. **`scoring/recommendations`** : enrichir le type `Recommendations` (voir Migration) pour fournir titre, description, effort, mapping au lieu de `Vec<String>`.
9. **`scoring/benchmark::lookup`** : exposer la médiane p50 par dimension pour un assessment (peut déja exister partiellement, a vérifier).
10. **`routes/report.rs`** : réécriture du handler `download_pdf` (état partiel, spawn_blocking, headers, nom de fichier daté).
11. **`error.rs`** : variantes d'erreur.

## Erreurs

Ajouter a `AppError` :

```rust
#[error("erreur de génération PDF : {0}")]
Pdf(String),        // diagnostics Typst formatés en chaine lisible

#[error("erreur de génération de graphique : {0}")]
Chart(String),      // échec plotters / écriture SVG
```

Les deux retombent dans la branche 500 générique de `IntoResponse` (déja en place), avec `tracing::error!`. Les diagnostics Typst (qui sont une liste de `SourceDiagnostic`) sont concaténés en une chaine lisible cote serveur, jamais exposés bruts au client. Aucun `unwrap` : tous les points de défaillance (parsing police, compilation, export PDF, écriture SVG) remontent via `?` en `AppError`.

## Stratégie de tests

- **Unit (charts)** : `radar_svg` et `comparison_bars_svg` renvoient un SVG non vide, contiennent les 6 libellés FR attendus, et sont déterministes (même entrée -> même sortie). Test sur cas limites : scores a 0, scores a 100, médiane absente.
- **Unit (data)** : `ReportData::build` dérive correctement le résumé (force = max, écart = min vs médiane), la zone de gap (seuils -15 / +15 de SCORING.md), le niveau AI-CAM, et marque `partial = true` quand des réponses manquent. Pas de panic sur `Assessment` minimal.
- **Unit (pdf)** : `pdf::build` sur un `ReportData` complet renvoie un `Vec<u8>` qui commence par `%PDF-` et est non vide. Idempotence : deux appels donnent des octets identiques (polices embarquées + date injectée, pas d'horodatage interne non déterministe).
- **Integration (route)** : `GET /audit/:id/report.pdf` sur un audit complété seedé renvoie 200, `Content-Type: application/pdf`, `Content-Disposition` au format `audit-ai-<siren>-<YYYYMMDD>.pdf`. Sur un audit partiel : 200 avec PDF (pas 404).
- **Validité PDF et nombre de pages** : test qui parse le PDF généré (lib légère de comptage de pages, ou inspection de l'objet `/Count`) et vérifie 8 a 12 pages. Vérification de présence des sections par recherche de chaines clés extractibles du flux texte (titres de section).
- **Performance** : test chronométré en `--release` qui assert que `pdf::build` sur un audit complet tient sous 3 secondes (marge visée bien inférieure). Sert de garde-fou contre la régression et alimente la décision (c).
- **Manuel (e2e)** : `cargo run`, ouvrir le PDF dans Aperçu macOS, Acrobat et Chrome (AC 11), vérifier polices, couleurs, absence d'em dash, métadonnées (AC 12), poids du fichier sous 3 Mo.

## Migration et compatibilité

- **`scoring::Recommendations`** : aujourd'hui trois `Vec<String>`. Le PDF a besoin de titre, description, effort et mapping par action (AC 8). On enrichit en `Vec<ActionItem>`. Impact : `routes/report.rs::show_result` (page HTML résultats) consomme aujourd'hui `recs.thirty_days: Vec<String>`. On adapte le template `results.html` ou on expose une vue `Vec<String>` dérivée pour ne pas casser la page web. A trancher en tâche dédiée, faible impact.
- **`report::pdf::build`** : changement de signature, de `(&AppConfig, &Assessment, &Score, &Recommendations) -> anyhow::Result<Vec<u8>>` vers `(&ReportData) -> Result<Vec<u8>, AppError>`. La construction de `ReportData` se fait dans le handler. `routes/report.rs::download_pdf` est mis a jour en conséquence.
- **`report::charts`** : signatures changées (ajout `ChartTheme`, retour `Result`). Stubs actuels remplacés. Aucun autre appelant.
- **`AppError`** : ajout de variantes, additif, pas de rupture.
- **`Cargo.toml`** : `typst`, `typst-pdf`, `plotters` déja présents. Aucune nouvelle dépendance lourde requise. Eventuellement un petit crate de comptage de pages PDF en `[dev-dependencies]` pour les tests, ou inspection manuelle de `/Count` sans dépendance.
- **Assets** : ajout d'un dossier `assets/fonts/` versionné dans le dépot (polices OFL) et d'un logo sous `static/img/`. A confirmer avec l'équipe brand pour le logo.

## Estimation

- Taille : ~600 a 800 lignes de Rust (typst_env ~180, charts ~220, data ~200, pdf ~120, route ~60, erreurs ~10) + ~400 a 550 lignes de template Typst (theme, components, 7 sections).
- Effort : ~16 a 22 heures cumulées, dont une part notable sur l'impl du `World` Typst et le dessin manuel du radar.
- Nombre de tâches estimées : ~11 (voir découpage ci-dessus).

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
