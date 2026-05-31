# Méthodologie de scoring

## Vue d'ensemble

Score global sur 100, calculé en 3 sources triangulées :

```
Score = 40% × Signaux externes objectifs
      + 40% × Auto-évaluation déclarée
      + 20% × Faisabilité du cas d'usage prioritaire
```

Cette triangulation répond aux limites identifiées dans la littérature :
- Sopra Steria 2025 : gap perception de 21 points entre dirigeants et managers.
- METR RCT 2025 : gap perception/réalité de 40 points sur la productivité AI.
- arXiv 2502.15870 : la perception individuelle façonne le readiness, donc il faut la mesurer ET la confronter à des signaux objectifs.

## Niveaux de maturité (AI-CAM, Bruton et al. 2023)

| Niveau | Nom | Plage de score | Description |
|---|---|---|---|
| 0 | Ad-hoc | 0 à 19 | Aucun projet AI structuré. |
| 1 | Initial | 20 à 39 | Quelques expérimentations isolées. |
| 2 | Reproductible | 40 à 59 | Premiers projets en production, processus émergents. |
| 3 | Défini | 60 à 79 | Gouvernance et roadmap formelles, équipes constituées. |
| 4 | Optimisé | 80 à 100 | AI au cœur du modèle, mesure continue de la valeur. |

## Détail des 6 dimensions (Cisco)

Chaque dimension donne un score sur 100, agrégé en moyenne pondérée.

| Dimension | Poids | Questions principales | Signaux externes |
|---|---|---|---|
| Stratégie | 20% | Q3, Q4, Q10 | INPI (brevets), BODACC (levées de fonds) |
| Données | 20% | Q5 | site web scrap (mentions data) |
| Infrastructure | 15% | Q6 (q6_stack, cases à cocher) | GitHub langages, site web tech |
| Talents | 20% | Q7 | France Travail (offres data/AI) |
| Gouvernance | 10% | Q8 (q8_governance, cases à cocher) | aucun (purement déclaratif) |
| Culture | 15% | Q9 | GitHub activité, site web blog tech |

Les 6 dimensions sont désormais couvertes par au moins une question déclarative. En particulier, Infrastructure (q6_stack) et Gouvernance (q8_governance) sont des questions à cases à cocher (5 options chacune) effectivement posées dans le questionnaire. La Gouvernance n'ayant aucun signal externe, son score repose entièrement sur cette question : sans elle, la dimension valait 0 pour tout le monde.

## Calcul d'une dimension

```
Pour chaque dimension D :
  score_declare_D = moyenne pondérée des réponses aux questions de D (sur 100)
  score_externe_D = score basé sur les signaux publics (sur 100), si applicable

  Si score_externe_D existe :
    score_D = 0.6 × score_declare_D + 0.4 × score_externe_D
  Sinon :
    score_D = score_declare_D
```

Cette pondération 60/40 fait que le déclaratif reste dominant (l'utilisateur reste maître), mais les signaux objectifs corrigent les écarts grossiers.

## Score d'auto-évaluation global

```
score_self = somme( poids_D × score_D ) pour D dans les 6 dimensions
```

## Score de signaux externes global

Calculé seul (sans la couche déclarative) puis comparé au score_self pour produire la métrique "Gap perception" :

```
gap_perception = score_self - score_externes
```

- Gap > +15 : surévaluation probable. Drapeau rouge dans le rapport.
- Gap entre -15 et +15 : cohérence raisonnable.
- Gap < -15 : sous-évaluation, potentiel sous-exploité.

## Score de faisabilité du cas d'usage (Q12 à Q15)

Score sur 100 calculé sur 4 critères pondérés :

| Critère | Poids | Mesure |
|---|---|---|
| Sponsor business (Q14) | 30% | Sponsor COMEX = 100, directeur = 75, en discussion = 40, aucun = 0 |
| Disponibilité données (Q13) | 30% | Propres = 100, à nettoyer = 70, partielles = 40, à collecter = 10 |
| Adéquation maturité / horizon (Q15 vs score_self) | 25% | Cohérence entre l'horizon souhaité et la maturité actuelle |
| Type de use case vs stack (Q12 + Q6) | 15% | Génératif sans cloud = pénalité, vision sans GPU = pénalité, etc. |

## Score global

```
score_global = 0.4 × score_externes + 0.4 × score_self + 0.2 × score_usecase
```

## Comparaison au benchmark sectoriel

Benchmark stocké dans `data/benchmarks.json` (V1 hardcodé depuis Cisco AI Readiness Index 2025, Sopra Steria 2025, France Num). Par section NAF + tranche d'effectif, on donne p25, p50, p75.

Affichage : "Votre score de X est au Yème percentile de votre secteur (Z entreprises comparables)."

V2 : on remplace progressivement les benchmarks hardcodés par les données agrégées des audits passés.

## Calcul des recommandations

Le déclenchement des actions du plan 30-60-90 se fait sur le score DECLARE de chaque dimension (les réponses au questionnaire, via `from_answers`), et non sur le score mixé. Le score mixé est en partie déflaté par l'absence de signal externe sur certaines dimensions (la Gouvernance n'a aucun signal externe), ce qui ferait apparaître des actions sans rapport avec ce que l'entreprise a réellement déclaré. Se caler sur le score déclaré reflète fidèlement l'auto-évaluation.

Chaque dimension est classée en trois paliers selon son score déclaré, ce qui module l'action proposée (les bornes 50 et 75 sont des constantes documentées `WEAK_BELOW` et `STRONG_AT_OR_ABOVE` dans `src/scoring/recommendations.rs`) :

- palier faible (< 50) : action CORRECTIVE, la dimension est un point a redresser ;
- palier moyen (50 à 74) : action de CONSOLIDATION, la dimension est correcte mais perfectible, on propose de la renforcer ou de la fiabiliser, sur un ton positif en 2 à 3 phrases ;
- palier fort (>= 75) : AUCUNE action, c'est une force que l'on n'encombre pas le plan a rappeler.

L'horizon d'une dimension ne change pas selon le palier : que l'action soit corrective ou de consolidation, la dimension reste sur son horizon habituel. Le mapping (offre Lunatech ou outil) est cohérent par dimension et peut être identique entre l'action corrective et l'action de consolidation. La Culture n'a pas d'action corrective en V1 (le catalogue ne couvre historiquement que cinq dimensions correctives) : elle ne porte qu'une action de consolidation au palier moyen.

Le terme MLOps est explicité partout où il apparaît dans une description (Infrastructure corrective et de consolidation, ainsi que l'action de passage a l'échelle), par une courte glose du type "votre socle MLOps, c'est a dire l'outillage qui versionne, déploie et surveille vos modèles", afin de rester lisible par un lecteur non technique.

L'action unique à 90 jours est conditionnée au stade d'adoption AI déclaré, lu dans la question q3_stage (échelle 1 à 5) :

- stade <= 2 (aucun projet AI ou POCs en cours) : action "Livrer un POC mesurable", pour livrer un premier cas d'usage avec une métrique de succès business ;
- stade >= 3 (1 à 2 projets en production, AI intégré dans plusieurs processus, ou AI au coeur du modèle) : action "Passer à l'échelle vos cas d'usage AI", qui industrialise et mesure la valeur de l'existant, généralise à de nouveaux processus et renforce le socle MLOps à l'échelle ;
- q3_stage absent ou illisible : repli conservateur sur le POC (traité comme un stade précoce).

Conséquence : le plan reflète la situation réelle de l'entreprise et peut être plus court pour une entreprise mature qui ne déclenche que peu ou pas d'actions correctives. Cela assouplit volontairement l'AC "2 à 4 actions par horizon" des specs 01 et 03 : on privilégie la pertinence des actions sur le remplissage des horizons. Une seule action figure désormais à 90 jours (POC ou passage à l'échelle), à laquelle peut s'ajouter l'action Infrastructure si cette dimension est sous le seuil.

Implémentation V1 (`src/scoring/recommendations.rs`) : une bibliothèque fixe d'actions a trois paliers par dimension (corrective si < 50, consolidation si 50 à 74, aucune si >= 75 ; seuils décrits ci-dessus, et non sur la p50 sectorielle). Répartition par horizon : Stratégie et Données à 30 jours, Talents et Gouvernance à 60 jours, Infrastructure à 90 jours, plus l'action de stade à 90 jours (POC ou passage à l'échelle, cf. ci-dessus). Les six dimensions sont toutes couvertes par au moins une question du questionnaire (Stratégie q3/q4/q10, Données q5/q5b, Infrastructure q6, Talents q7/q7b, Gouvernance q8, Culture q9/q9b).

Chaque recommandation a :
- Un titre
- Une description en 2 à 3 phrases (qui explicite le jargon technique, par exemple MLOps)
- Un horizon (30, 60 ou 90 jours)
- Un effort estimé (faible, moyen, élevé)
- Un mapping vers une offre Lunatech ou un outil open source

V2 envisagée : catalogue enrichi (`data/recommendations.json`), seuil relatif à la p50 sectorielle, tri par impact/effort, et plusieurs actions par dimension. Non implémenté en V1.

## Pseudo-code de référence (Rust)

```rust
fn compute_score(answers: &Answers, signals: &ExternalSignals) -> Score {
    let mut dim_scores = HashMap::new();
    for dim in DIMENSIONS {
        let declare = score_from_answers(dim, answers);
        let external = score_from_signals(dim, signals);
        dim_scores.insert(dim, mix(declare, external, 0.6));
    }

    let score_self = weighted_avg(&dim_scores, &DIMENSION_WEIGHTS);
    let score_external = score_external_only(signals);
    let score_usecase = score_use_case(answers);

    let score_global = 0.4 * score_external + 0.4 * score_self + 0.2 * score_usecase;
    let gap = score_self - score_external;

    Score {
        global: score_global,
        by_dimension: dim_scores,
        gap_perception: gap,
        level: ai_cam_level(score_global),
    }
}
```

## Limites assumées

- Le scoring repose toujours partiellement sur du déclaratif. La triangulation réduit le biais mais ne l'élimine pas.
- Les signaux externes sont des proxies. Une entreprise sans GitHub public peut être très avancée en interne.
- Le benchmark V1 utilise des sources internationales, pas tout à fait alignées sur le marché français.
- Le score ne mesure pas la QUALITÉ des projets AI livrés, juste la capacité à les livrer.
