# Plan : Questionnaire étendu pour mieux couvrir les 6 piliers

**Spec** : `spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-31

## Décision d'ouverture : le piège du test de référence figé

La spec interdit de toucher aux poids et à la formule globale, mais ajouter une
question à une dimension change mécaniquement son score déclaratif, donc le
global. Le test `seed_demo_score_de_reference_inchange` (src/scoring/mod.rs)
fige `global == 50.988`, `score_self == 49.170`, `score_external == 39.05`. Deux
options se présentent.

| Option | Principe | Impact seed | Impact test de référence | Risque |
|---|---|---|---|---|
| (a) Étendre le seed | Ajouter q5b, q7b, q9b dans le seed 0002 et recalculer les constantes figées | Modifier 0002 et la fonction `seed_demo()` du test | Recalcul manuel et redocumentation des 3 constantes | Élevé : recalcul à la main, fragile, et l'ancien seed déployé en base donnerait un score différent du test |
| (b) Agrégation tolérante à l'absence | `from_answers` agrège seulement les clés présentes ; une clé manquante n'entre pas dans la moyenne | Aucun changement de 0002 ni des constantes | Inchangé, reste vert sans recalcul | Faible : conforme à la dégradation gracieuse déjà en place |

**Décision : option (b).** C'est la seule fidèle au principe de dégradation
gracieuse déjà ancré dans le code (slider absent = neutre, checkbox absente =
zéro, France Travail sans `match_confidence` = barème legacy). Un seed qui ne
porte pas les nouvelles clés doit produire exactement le même score qu'avant.

Le point subtil : `slider_to_score` renvoie aujourd'hui `NEUTRAL_SCORE` (50.0)
quand la clé est absente. Si l'on écrivait naïvement
`avg(&[slider(q5), slider(q5b)])`, alors q5=3 (50.0) avec q5b absent donnerait
`avg(50.0, 50.0) = 50.0`, ce qui change le score de Données pour le seed
(q5_data=3 donne 50.0 aujourd'hui, donc ici stable par coïncidence, mais
q5_data=4 donnerait `avg(75, 50) = 62.5` au lieu de 75.0 : régression). La
dégradation correcte n'est donc PAS de mélanger avec le neutre, mais d'ignorer
purement la clé absente et de retomber sur la ou les questions présentes.

## Architecture

Aucun nouveau module. Trois zones touchées, toutes existantes.

```
src/
├── scoring/
│   └── dimensions.rs   (modifié)  agrégation tolérante des dimensions Données, Talents, Culture
├── report/
│   └── data.rs         (modifié)  DIMENSION_ANSWER_KEYS étendu (détection d'audit partiel)
templates/
└── questionnaire.html  (modifié)  étape 2 : 3 nouveaux sliders bilingues
specs/00-foundations/
└── QUESTIONNAIRE.md     (modifié)  doc fondatrice : nouvelles questions et mapping
```

Hors scope mais à signaler dans le plan : la migration 0002 et le test de
référence ne sont PAS modifiés (conséquence directe de l'option (b)).

## Modèle de données

Aucun changement de schéma SQL. Les réponses restent un blob JSON `answers` dans
la table `assessment`. Aucune nouvelle struct Rust : `DimensionScores` est
inchangé, les 6 dimensions restent les 6 piliers Cisco.

### Nouvelles questions retenues

Trois questions, une par dimension sous-couverte, toutes en slider entier 1 à 5
pour rester homogènes avec les questions existantes de ces dimensions (q5, q7,
q9) et avec le typage spec 05. Chacune couvre un angle complémentaire, pas une
reformulation.

| Clé | Dimension | Libellé FR court | Angle complémentaire | Pilier Cisco / Référence |
|---|---|---|---|---|
| `q5b_data_gov` | Données | Gouvernance et documentation de vos données | q5 mesure qualité et accès ; q5b mesure catalogage, ownership, documentation | Data, Sadiq 2021 (data governance) |
| `q7b_talent_training` | Talents | Formation et montée en compétences AI | q7 mesure le stock de compétences ; q7b mesure la dynamique de formation | Talent, McClure & Gerdau 2025 (organizational learning) |
| `q9b_culture_exec` | Culture | Soutien visible de la direction à l'AI | q9 mesure l'adoption terrain ; q9b mesure le sponsorship culturel descendant | Culture, Hradecky 2023 (sociotechnique) |

Échelle commune (cohérente avec q5, q7, q9) : 1 = inexistant, 5 = mature et
généralisé. Le libellé d'échelle précis sera porté par le template.

Chaque dimension renforcée passe ainsi de 1 à 2 questions d'auto-évaluation.
Total de questions effectives d'auto-évaluation : on passe de 8 (q3 à q11
effectives) à 11 environ, soit dans la cible courte 12 à 16 retenue par la spec.

### Cible de parcours actée

- Nombre de questions effectives : cible plafond **14**, on atterrit autour de
  11 à 12 effectives, marge confortable sous le plafond.
- Temps de complétion cible : **6 minutes**, trois sliders supplémentaires sur
  une étape déjà existante n'ajoutent qu'une poignée de secondes.
- Aucune nouvelle étape : les 3 questions s'insèrent dans l'étape 2 existante,
  le parcours reste en 3 étapes après l'identification.

## API surface

Aucun nouvel endpoint. Les routes existantes ne changent pas de signature.

| Méthode | Path | Changement |
|---|---|---|
| GET | /audit/:id/step/2 | Le template rend 3 sliders de plus, même handler |
| POST | /audit/:id/step/2 | `parse_answers` typera q5b/q7b/q9b en entiers, aucun code spécifique requis |

`parse_answers` est générique (le format décide du type), donc q5b, q7b, q9b
émis en occurrence unique avec une valeur numérique seront coercés en `Number`
sans modification de code. Aucune liste de clés codée en dur dans `parse_answers`.

### Signature de l'agrégation tolérante (pseudo-code)

Un seul helper privé à ajouter dans dimensions.rs, qui collecte les scores des
seules clés présentes et fait la moyenne, ou retombe sur le neutre si AUCUNE
clé n'est présente (cas d'un audit totalement vide).

```rust
/// Moyenne des sliders présents parmi `keys`, en ignorant les clés absentes.
/// Une clé absente ne tire PAS la moyenne vers le neutre : elle est exclue.
/// Si aucune clé n'est présente, retombe sur NEUTRAL_SCORE (dégradation).
fn slider_avg_present(answers: &Value, keys: &[&str]) -> f32 {
    let present: Vec<f32> = keys
        .iter()
        .filter(|k| has_slider(answers, k)) // clé présente ET dans l'échelle 1 à 5
        .map(|k| slider_to_score(answers, k))
        .collect();
    if present.is_empty() { NEUTRAL_SCORE } else { avg(&present) }
}
```

`from_answers` devient alors :

```rust
data:    slider_avg_present(answers, &["q5_data", "q5b_data_gov"]),
talent:  slider_avg_present(answers, &["q7_talents", "q7b_talent_training"]),
culture: slider_avg_present(answers, &["q9_culture", "q9b_culture_exec"]),
```

Point de cohérence à trancher pour `has_slider` : la clé est considérée
présente si elle existe ET parse en entier dans 1 à 5. Une nouvelle clé absente
(seed actuel) est donc exclue, la dimension retombe sur la seule question
historique, et le score est strictement identique à l'ancien calcul
`slider_to_score(q5)`. C'est ce qui préserve le seed sans toucher aux constantes.

Note sur Stratégie : `strategy = avg(&[slider(q3), slider(q4), slider(q10)])`
reste tel quel, ces trois clés sont toujours présentes dans le seed. On NE
bascule PAS Stratégie sur `slider_avg_present` dans cette spec pour limiter le
diff et le risque, sauf si une revue préfère l'uniformité (à arbitrer en revue,
sans impact fonctionnel car les 3 clés sont présentes).

## Flux principal

```
Utilisateur
  -> GET /audit/:id/step/2
       -> show_step (handler inchangé)
       -> questionnaire.html étape 2 : q4, q5, q5b, q7, q7b, q9, q9b, q10
  -> POST /audit/:id/step/2 (q5b=4&q7b=3&q9b=...)
       -> parse_answers : q5b/q7b/q9b coercés en Number (générique)
       -> merge dans answers JSON -> UPDATE assessment
  -> GET /audit/:id/result
       -> compute -> from_answers
            -> data = slider_avg_present(q5, q5b)
            -> talent = slider_avg_present(q7, q7b)
            -> culture = slider_avg_present(q9, q9b)
       -> report/data.rs : DIMENSION_ANSWER_KEYS étendu détecte la complétude
```

## Erreurs

Aucune nouvelle variante dans `AppError`. Aucun nouvel appel externe, aucune
nouvelle source de I/O. Les lectures JSON restent défensives (clé absente =
exclue, jamais de panic, jamais de `unwrap`).

## Stratégie de tests

### Unit (src/scoring/dimensions.rs)

- `slider_avg_present` ignore une clé absente et retombe sur la seule présente :
  `data` avec q5_data=4 et q5b absent donne 75.0, PAS 62.5. C'est le test qui
  verrouille la non-régression du seed à la source.
- `slider_avg_present` moyenne deux clés présentes : q5=4 (75) et q5b=2 (25)
  donnent 50.0.
- `slider_avg_present` toutes clés absentes retombe sur NEUTRAL_SCORE (50.0).
- Comptage dans le bon pilier : q5b ne touche que `data`, q7b que `talent`,
  q9b que `culture`. Une réponse à q5b ne déplace ni talent ni culture.
- Typage : q5b/q7b/q9b en chaîne numérique ("4") restent acceptés (filet déjà
  présent dans `slider_to_score`).

### Unit (src/routes/questionnaire.rs)

- `parse_answers(b"q5b_data_gov=4")` produit un `Number(4)`, pas une chaîne.
- Non-régression du typage q1_size et des sliders existants (tests déjà là).

### Non-régression scoring (src/scoring/mod.rs) — CRITIQUE

- `seed_demo_score_de_reference_inchange` reste vert SANS modification : le seed
  ne porte pas q5b/q7b/q9b, l'agrégation tolérante retombe exactement sur les
  questions historiques. C'est le test pivot de la décision (b).
- `compute_declaratif_plus_haut_donne_global_strictement_superieur` reste vert :
  les réponses hautes restent supérieures aux basses. À renforcer : ajouter
  q5b/q7b/q9b hauts dans la branche haute et bas dans la branche basse pour
  prouver que les nouvelles questions participent bien à la monotonie.
- `compute_audit_realiste_score_non_degenere` reste vert.

### Unit (src/report/data.rs)

- Détection d'audit partiel : un audit avec les 8 clés historiques mais sans les
  nouvelles n'est PAS marqué partiel à tort (voir la décision DIMENSION_ANSWER_KEYS
  ci-dessous, qui choisit de NE PAS ajouter les nouvelles clés au seuil de
  complétude).

### Integration / end to end (manuel)

- `GET /audit/demo/result` rend le même score qu'avant (50.988), preuve visuelle
  de la non-régression du seed.
- Parcours complet : remplir l'étape 2 avec les 3 nouveaux sliders, vérifier que
  Données, Talents, Culture reflètent la moyenne des deux questions.
- Laisser un nouveau slider à sa valeur par défaut puis le retirer du POST
  (réponse partielle) ne bloque ni la progression ni la soumission.

## Migration et compatibilité

### DIMENSION_ANSWER_KEYS (src/report/data.rs)

Décision : **NE PAS ajouter q5b/q7b/q9b au tableau de complétude.** Ce tableau
sert à détecter l'audit partiel (bandeau "Audit partiel"). Les nouvelles
questions sont explicitement tolérées à l'absence par la spec (critère 7), donc
un audit sans elles reste un audit complet. Les ajouter ferait basculer en
"partiel" tous les audits legacy et le seed, ce qui serait une régression
d'affichage. Le tableau reste à 8 clés.

Si une revue produit préfère signaler la complétude fine, ce serait une décision
séparée hors de cette spec (la spec demande explicitement la tolérance).

### Migration 0002 (seed) et test de référence

Inchangés, par construction de l'option (b). À documenter en commentaire dans
dimensions.rs : l'agrégation tolérante existe en partie pour préserver le seed
de référence sans recalcul.

### QUESTIONNAIRE.md

À mettre à jour : ajouter q5b, q7b, q9b sous leurs dimensions, le tableau de
mapping (pilier Cisco + référence), et corriger le décompte d'étape 3
("8 questions" devient "11 questions" environ). Garder le ton bilingue.

### Impact hors scope à signaler (spec 02)

Le questionnaire invité raccourci de la spec 02 dérive du solo. Ajouter q5b,
q7b, q9b au solo ne se répercute PAS automatiquement sur l'invité (la spec 02 a
son propre sous-ensemble). Impact à traiter dans une spec dédiée, pas ici.
Aucune action dans cette spec, juste un drapeau pour le suivi.

### Non-régression spec 09

L'étape de confirmation (step 1) et le pré-remplissage de la taille ne sont pas
touchés : les nouvelles questions sont en step 2. Les tests
`build_confirm_template_*` et `q1_size_*` restent verts sans modification.

## Estimation

- Taille : environ 40 lignes de Rust (helper `slider_avg_present` + `has_slider`
  + 3 lignes dans `from_answers`) plus environ 30 lignes de tests, plus environ
  20 lignes de template HTML (3 sliders bilingues avec libellés d'échelle), plus
  la mise à jour de QUESTIONNAIRE.md.
- Effort : environ 3 à 4 heures cumulées, dont la moitié en tests et vérification
  de non-régression.
- Nombre de tâches estimées : environ 5 (helper d'agrégation, câblage
  from_answers, template étape 2, doc QUESTIONNAIRE.md, batterie de tests de
  non-régression).

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
