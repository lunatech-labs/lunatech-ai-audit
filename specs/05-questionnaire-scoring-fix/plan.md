# Plan : Correctif typage des réponses du questionnaire dans le scoring

**Spec** : `specs/05-questionnaire-scoring-fix/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Résumé de la décision

La cause racine est unique : `submit_step` persiste les réponses telles que le navigateur les transmet en `application/x-www-form-urlencoded`, donc toutes les valeurs sont des chaînes et les clés répétées des checkboxes sont réduites à une seule valeur par la désérialisation `serde_urlencoded` derrière `Form`. Le scoring, lui, attend des entiers (`as_i64`) et des tableaux (`as_array`).

On corrige **en priorité à la sauvegarde** (piste a de la spec), en normalisant le corps urlencoded avant persistance : regroupement des clés répétées en tableaux et coercition des valeurs purement numériques en nombres JSON. On ajoute **en défense secondaire** une tolérance de type légère dans `dimensions.rs` (piste b), pour ne pas dépendre d'une reprise des audits déjà stockés au mauvais format et pour respecter strictement le critère de dégradation gracieuse. Le seed de démo est déjà au bon format, il reste donc intact dans les deux cas.

Justification du choix combiné a + b :

| Piste | Avantage | Inconvénient | Décision |
|---|---|---|---|
| a. Normaliser à la sauvegarde | Corrige au plus tôt, base propre pour tout consommateur futur (PDF, API), seed non touché | Ne répare pas les audits déjà mal stockés | Retenue comme correctif principal |
| b. Scoring tolérant au type | Robuste, répare aussi l'existant, dégradation gracieuse explicite | Laisse la base au mauvais format si seule | Retenue comme filet de sécurité |
| c. Parsing formulaire qui type nativement | Idéal en théorie | `serde_urlencoded` ne sait pas typer ni agréger les clés répétées sans structure cible figée et fragile | Écartée comme solution unique, intégrée à la piste a |

L'option a + b satisfait les critères 1 à 8 sans toucher poids, formules ni seuils (critère 8).

## Architecture

Aucun nouveau module. Modification ciblée de deux fichiers et ajout d'un petit module de normalisation pour garder `submit_step` lisible et testable de façon unitaire.

```
src/
├── routes/
│   └── questionnaire.rs      (modifié : extraction RawForm + appel normalisation)
├── scoring/
│   ├── dimensions.rs         (modifié : slider_to_score et checkbox_score tolérants au type)
│   └── form_normalize.rs     (nouveau : parse_and_normalize d'un corps urlencoded -> JSON typé)
└── scoring/mod.rs            (inchangé)
```

Note de placement : `form_normalize.rs` est mis sous `routes/` plutôt que `scoring/` car c'est une préoccupation de transport HTTP, pas de calcul. Chemin retenu : `src/routes/form_normalize.rs`, déclaré `mod form_normalize;` dans `src/routes/mod.rs`.

```
src/
└── routes/
    ├── mod.rs                (modifié : mod form_normalize;)
    ├── questionnaire.rs      (modifié)
    └── form_normalize.rs     (nouveau)
```

## Modèle de données

Aucun changement de schéma SQL. La colonne `answers` reste un TEXT contenant du JSON. Seul le **type des valeurs** écrites change : les sliders deviennent des nombres JSON, les checkboxes des tableaux JSON. Le format cible est exactement celui déjà utilisé par le seed de démo `migrations/0002_seed_demo_assessment.sql`, ce qui garantit l'alignement scoring et la non-régression.

`StepForm` (struct `serde` actuelle) est **supprimée** au profit d'une extraction du corps brut. Signature cible de la normalisation :

```rust
// src/routes/form_normalize.rs
// Parse un corps urlencoded en JSON normalisé :
//   - clés répétées -> tableau JSON de chaînes
//   - valeur unique entièrement numérique entière -> nombre JSON
//   - tout le reste -> chaîne JSON
// Ne panique jamais. Sur corps vide ou illisible, renvoie un objet vide.
pub fn parse_and_normalize(body: &[u8]) -> serde_json::Map<String, serde_json::Value>;
```

## API surface

Inchangée du point de vue HTTP. Mêmes routes, même contrat externe.

| Méthode | Path | Description |
|---|---|---|
| GET | /audit/:id/step/:n | Affiche l'étape n (1 à 3). Inchangé. |
| POST | /audit/:id/step/:n | Sauvegarde l'étape, redirige vers n+1 ou /result. Corps désormais normalisé avant persistance. |

Fonctions publiques exposées par le code :

| Fonction | Module | Rôle |
|---|---|---|
| `parse_and_normalize` | `routes::form_normalize` | Normalise un corps urlencoded en `Map<String, Value>` typé. Pub pour test unitaire. |

## Parsing des clés répétées

Le coeur technique : récupérer **toutes** les paires `(clé, valeur)` du formulaire, y compris les clés répétées des checkboxes (`q6_stack=python&q6_stack=cloud&q6_stack=api`).

Comparaison des options :

| Option | Récupère les clés répétées | Dépendance | Verdict |
|---|---|---|---|
| `Form<StepForm>` + `#[serde(flatten)] Value` (actuel) | Non, ne garde qu'une valeur, toutes en chaîne | aucune | Cause du bug, à abandonner |
| Type serde dédié avec `Vec<String>` par champ | Oui mais fige le schéma, fragile à l'ajout de question, casse l'option partielle par étape | aucune | Écarté, trop rigide |
| `axum::extract::RawForm` + `form_urlencoded::parse` | Oui, itère toutes les paires, agrégation manuelle | `form_urlencoded` déjà présent transitivement (via `url`, dépendance de reqwest) | **Retenu** |

`axum::extract::RawForm` (réexport de `axum::extract`, type `Bytes`) donne le corps brut sans aucune désérialisation préalable. On le passe à `form_urlencoded::parse(bytes)` qui renvoie un itérateur `(Cow<str>, Cow<str>)` couvrant **toutes** les paires dans l'ordre, clés répétées comprises. C'est exactement le primitif `url` standard, sans ajout de dépendance lourde.

### Dépendance

`form_urlencoded` 1.2 est déjà dans `Cargo.lock` (tiré par `url`, lui-même tiré par reqwest). Il faut l'ajouter en dépendance **directe et explicite** dans `Cargo.toml` pour pouvoir l'importer proprement et éviter de dépendre d'un détail transitif. Coût quasi nul : aucune nouvelle compilation, crate déjà dans l'arbre.

```toml
form_urlencoded = "1.2"
```

Alternative sans aucune ligne de Cargo.toml : faire le `split('&')` et le décodage pourcent à la main. Écartée : réinventer le décodage percent-encoding est une source de bugs (caractères accentués de q12_usecase, espaces en `+`), alors qu'un crate standard et déjà présent fait le travail correctement.

## Coercition numérique

Règle de typage appliquée par `parse_and_normalize`, **générique** plutôt qu'une liste de clés codée en dur :

```
Pour chaque clé du formulaire :
  1. Collecter toutes les valeurs (chaînes décodées) associées à cette clé.
  2. Si la clé apparait plus d'une fois :
        -> tableau JSON de chaînes (Value::Array de String), pas de coercition numérique des éléments.
  3. Sinon (une seule occurrence) :
        a. Si la chaîne est non vide et parse intégralement en i64
           (via str::parse::<i64>, qui rejette "3.5", "3abc", "", " 3") :
              -> nombre JSON (Value::Number).
        b. Sinon : chaîne JSON (Value::String), valeur telle quelle.
```

Pourquoi cette règle générique fonctionne sans liste :

| Type de question | Exemple clé | Valeur transmise | Résultat normalisé | Correct pour scoring |
|---|---|---|---|---|
| Slider 1 à 5 | q3,q4,q5,q7,q9,q10 | "4" | `4` (nombre) | Oui, `as_i64` lit l'entier |
| Checkbox multi | q6_stack, q8_governance | clés répétées | `["python","cloud"]` | Oui, `as_array` compte |
| Checkbox à une coche | q6_stack | "cloud" (une occurrence) | `"cloud"` (chaîne) | Couvert par la tolérance scoring, voir plus bas |
| Texte libre | q12_usecase | phrase | `"phrase"` (chaîne) | Oui, jamais numérique |
| Enum cas d'usage | q13_data, q14_sponsor, q15_horizon | "a_nettoyer", "comex" | chaîne | Oui, `use_case_feasibility` lit `as_str` |
| Enum confirmation | q1 effectif, q2 rôle | chaîne ou code | chaîne ou nombre selon valeur | Sans impact, non lu par le scoring slider |

Points de vigilance traités par la règle :

- **q12_usecase** (texte libre) ne parse jamais en i64, reste chaîne. Sûr.
- **q13/q14/q15** sont des enums textuels (`comex`, `a_nettoyer`, `3_6`). `parse::<i64>` échoue sur tous (le `_` et les lettres bloquent), ils restent chaînes. `use_case_feasibility` continue de lire `as_str`. Sûr.
- **Cas piège théorique** : un enum dont la valeur HTML serait un entier nu (par exemple si q1 effectif était posté comme `"3"`). Il deviendrait un nombre JSON. Sans conséquence car aucune fonction de scoring ne lit q1/q2 en `as_str` de façon sensible au type ici. Si un futur enum numérique devait rester chaîne, on documentera l'exception, mais le scope actuel ne le requiert pas.

Le compromis liste codée en dur versus règle générique est tranché en faveur du générique : il survit à l'ajout ou au renommage de questions sans modification, et le seul risque (un enum à valeur entière nue) n'existe pas dans le questionnaire actuel.

### Tolérance secondaire dans le scoring (filet de sécurité, piste b)

Pour répondre au critère 6 (dégradation gracieuse) et couvrir le cas checkbox à une seule coche ainsi que les éventuels audits déjà stockés au mauvais format, `dimensions.rs` devient tolérant au type sans changer les seuils :

```
slider_to_score(answers, key) :
  lire la valeur ; accepter :
    - Number entier      -> n
    - String "n"         -> parse i64, sinon neutre
    - absente / autre    -> neutre
  mapper 1..5 -> 0,25,50,75,100 ; hors échelle ou absente -> score neutre

checkbox_score(answers, key, max) :
  lire la valeur ; compter :
    - Array              -> a.len()
    - String non vide    -> 1   (cas une seule case cochée arrivée en chaîne)
    - absente / null     -> 0
  (count.min(max)) * (100 / max)
```

## Graceful degradation

- Corps de formulaire vide ou illisible : `parse_and_normalize` renvoie un objet vide, la sauvegarde fusionne zéro clé, aucune erreur. La redirection vers l'étape suivante a quand même lieu.
- Slider manquant ou hors échelle 1 à 5 : `slider_to_score` renvoie le score neutre, pas de panic, conforme critère 6 et au risque slider hors échelle de la spec.

  Décision sur la valeur neutre : conserver le comportement actuel `_ => 0.0` reviendrait à pénaliser, ce que la note UX du questionnaire qualifie de pénalité légère mais que le critère 6 décrit comme neutre. On retient une valeur neutre explicite de **50.0** (milieu de l'échelle 0 à 100) pour une réponse absente ou invalide, alignée sur l'esprit dégradation gracieuse. Ce point ne touche pas les seuils de maturité ni les poids (critère 8 respecté car ce n'est pas un seuil mais une valeur de repli sur donnée manquante). À confirmer en tâche dédiée avec une note explicite, car c'est la seule subtilité comportementale du plan.
- Checkbox absente : compte 0, score 0, comportement attendu (aucune case cochée).
- Aucun `unwrap` ni `expect` ajouté. Toute lecture passe par `and_then` ou `match` sur `Option`.

## Flux principal

```
Navigateur
  | POST /audit/:id/step/:n
  | Content-Type: application/x-www-form-urlencoded
  | corps: q3_stage=4&q6_stack=python&q6_stack=cloud&q12_usecase=...
  v
submit_step
  | RawForm(bytes)
  v
parse_and_normalize(bytes)
  | form_urlencoded::parse -> itère TOUTES les paires
  | agrège clés répétées -> Array
  | valeur unique numérique -> Number ; sinon String
  v
Map JSON typée  ->  fusion dans answers existant (merge par clé)
  v
UPDATE assessment SET answers = ?   (sliders en nombres, checkboxes en tableaux)
  v
Redirect step n+1 ou /result
  ...
/result  ->  scoring::compute
  | from_answers : slider_to_score (Number) + checkbox_score (Array)
  | from_external_signals (inchangé)
  | use_case_feasibility (String, inchangé)
  v
Score cohérent, déclaratif contribue à 40 pour cent
```

## Erreurs

Aucune nouvelle variante d'`AppError`. La normalisation ne produit pas d'erreur (elle dégrade vers objet vide). Les erreurs existantes restent :

- `AppError::NotFound` si l'audit n'existe pas (déjà géré).
- `AppError::Database` propagé par `?` sur l'`UPDATE` (déjà géré).

`RawForm` ne renvoie pas d'erreur d'extraction tant qu'un corps existe ; un corps absent donne des bytes vides, gérés par la dégradation.

## Stratégie de tests

Unit (`routes::form_normalize`) :

- `slider_unique_devient_nombre` : `q3_stage=4` -> `{"q3_stage": 4}` typé Number.
- `checkbox_repete_devient_tableau` : `q6_stack=python&q6_stack=cloud&q6_stack=api` -> tableau de 3.
- `checkbox_unique_reste_chaine` : une seule occurrence -> String (la tolérance scoring fait le reste).
- `texte_libre_reste_chaine` : `q12_usecase=Automatiser+les+emails` -> String, accents et espaces décodés correctement.
- `enum_underscore_reste_chaine` : `q13_data=a_nettoyer`, `q15_horizon=3_6` -> String, jamais Number.
- `corps_vide_donne_objet_vide` : `&[]` -> map vide, pas de panic.

Unit (`scoring::dimensions`) :

- `slider_accepte_nombre_et_chaine` : `5` et `"5"` donnent tous deux 100.0.
- `slider_manquant_est_neutre` : clé absente -> valeur neutre, pas 0 dur.
- `checkbox_array_proportionnel` : 1 élément, 3 éléments, 5 éléments donnent scores croissants.
- `checkbox_chaine_unique_vaut_une_case` : String non vide -> score d'une case.

Integration (route, via `tower::ServiceExt::oneshot` ou client de test Axum sur une DB SQLite en mémoire) :

- `soumission_realiste_score_non_degenere` : POST des 3 étapes avec sliders 4 et 5 et checkboxes multiples, puis lecture du score ; assertion score global nettement supérieur à 25 et déclaratif non nul (critères 1, 2, 4).
- `reponses_hautes_score_plus_eleve` : deux audits identiques sauf sliders plus hauts ; le plus haut obtient un score strictement supérieur (critère 5).
- `checkbox_une_seule_case_non_zero` : une case cochée -> dimension non nulle (critère 3).

Non-régression :

- `seed_demo_score_inchange` : charger l'audit `demo` et vérifier que `compute` renvoie le même score qu'avant le correctif (critère 7). Capturer la valeur de référence dans le test.
- Vérifier que la génération PDF du demo ne change pas (critère 7), via le test de rendu existant si présent dans `src/report/`.

End to end manuel : `cargo run`, remplir le questionnaire avec des réponses moyennes à hautes, confirmer un score cohérent et non dégénéré sur `/audit/:id/result`.

## Migration et compatibilité

- `StepForm` est supprimée, remplacée par `RawForm` dans `submit_step`. Aucun autre appelant de `StepForm` (vérifié, struct locale au module).
- Audits déjà stockés au mauvais format : non repris en base, mais lus correctement grâce à la tolérance de type du scoring (piste b). Pas de migration de données nécessaire, ce qui réduit le risque opérationnel.
- Seed de démo : déjà au format cible (nombres et tableaux), aucun impact (critère 7).
- `scoring/mod.rs` et `use_case_feasibility` : inchangés, ils lisent des chaînes (critère 8 et hors scope respectés).
- Poids, formule globale, seuils AI-CAM : inchangés (critère 8).

## Estimation

- Taille : environ 60 lignes de Rust pour `form_normalize.rs`, environ 15 lignes modifiées dans `questionnaire.rs`, environ 20 lignes modifiées dans `dimensions.rs`, plus environ 120 lignes de tests. Aucune ligne de template HTML.
- Effort : environ 3 à 4 heures cumulées, tests compris.
- Nombre de tâches estimées : 5.

Découpage pressenti pour `/tasks` :

1. Ajouter `form_urlencoded` en dépendance directe dans `Cargo.toml`.
2. Créer `src/routes/form_normalize.rs` avec `parse_and_normalize` et ses tests unitaires.
3. Modifier `submit_step` pour utiliser `RawForm` et `parse_and_normalize`, supprimer `StepForm`.
4. Rendre `slider_to_score` et `checkbox_score` tolérants au type, ajuster la valeur neutre, tests unitaires.
5. Tests d'intégration de soumission réaliste et test de non-régression du seed demo.

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
