# Spec : Questionnaire étendu pour mieux couvrir les 6 piliers

**ID** : 11-questionnaire-etendu
**Auteur** : Nicolas
**Date** : 2026-05-31
**Statut** : draft

## Contexte

Le questionnaire solo est volontairement court. Il compte aujourd'hui une quinzaine d'entrées (Q0 à Q15), dont environ 10 à 12 questions effectives d'auto-évaluation, réparties en 3 étapes après l'identification : confirmation des données pré-remplies, auto-évaluation des 6 dimensions, puis cas d'usage prioritaire.

Ce format court est un différenciateur assumé du produit : 5 minutes au lieu de 20 à 30, 10 à 12 questions au lieu de 30 à 50 chez les concurrents.

Le revers de cette concision : plusieurs des 6 piliers du référentiel Cisco AI Readiness Index reposent sur une seule question déclarative. Le score par dimension devient alors très sensible à une réponse unique, parfois mal interprétée ou laissée vide.

## Problème

Quand une dimension repose sur une seule question, le score de cette dimension n'a aucune marge de robustesse.

- Données, Talents et Culture reposent chacune sur une seule question d'auto-évaluation.
- Si l'utilisateur répond à côté, ou laisse la question vide, la dimension entière bascule.
- Le rapport affiche pourtant un score par dimension et des recommandations qui en découlent. Une dimension fragile produit des recommandations fragiles.

À l'inverse, la Stratégie agrège déjà plusieurs questions et donne un signal plus stable. On veut rapprocher les dimensions sous-couvertes de ce niveau de fiabilité, sans transformer le parcours en formulaire long.

La tension centrale de cette spec : améliorer la fiabilité du score par dimension tout en préservant la promesse de rapidité. Ajouter des questions renforce le signal mais grignote l'avantage des 5 minutes. La spec doit poser un équilibre explicite et assumer le compromis.

## Solution proposée

Ajouter un petit nombre de questions ciblées sur les seules dimensions aujourd'hui sous-couvertes, pour que chaque pilier repose sur un signal déclaratif moins fragile.

### Dimensions à renforcer

Sur la base du mapping actuel, les dimensions qui reposent sur une seule question d'auto-évaluation sont :

- **Données** : une seule question sur la qualité et l'accessibilité.
- **Talents** : une seule question sur les compétences internes.
- **Culture** : une seule question sur l'adoption au quotidien.

Ces trois dimensions sont les candidates prioritaires à un renfort. Les autres piliers agrègent déjà plusieurs questions ou s'appuient sur des signaux externes solides et n'ont pas besoin d'être étoffés dans cette spec.

### Principe directeur

On vise 1 à 2 questions supplémentaires par dimension sous-couverte, pour que chaque pilier repose sur au moins 2 questions d'auto-évaluation. On reste sous une cible de parcours court, à arbitrer, de l'ordre de 12 à 16 questions effectives et environ 6 à 7 minutes de complétion.

Les nouvelles questions :

- couvrent un angle complémentaire de la dimension, pas une reformulation de la question existante,
- restent bilingues, français par défaut et anglais supporté,
- respectent le typage déjà en place (curseur 1 à 5 pour une intensité, cases à cocher pour un inventaire, choix unique pour un état),
- s'intègrent dans l'étape d'auto-évaluation existante, sans nouvelle étape,
- n'introduisent aucune logique de branchement ou d'adaptation dynamique.

### Ce qui ne change pas

Le parcours reste en 3 étapes après l'identification. L'étape de confirmation et le pré-remplissage de la taille d'entreprise restent intacts. La soumission, la sauvegarde automatique et le retour en arrière restent identiques. La formule de score global et les poids des 6 dimensions ne changent pas.

## User stories

1. En tant que **dirigeant pressé**, je veux un questionnaire qui reste court, pour obtenir mon diagnostic en quelques minutes sans abandonner en cours de route.
2. En tant que **product engineer Lunatech**, je veux que chaque dimension repose sur au moins deux questions, pour que le score par dimension soit moins sensible à une réponse isolée.
3. En tant que **utilisateur du rapport**, je veux des scores par dimension fiables, pour que les recommandations 30-60-90 reposent sur un signal solide.
4. En tant que **utilisateur bilingue**, je veux que les nouvelles questions soient disponibles en français et en anglais, pour rester dans ma langue tout au long du parcours.
5. En tant que **utilisateur qui ne sait pas tout**, je veux pouvoir laisser une nouvelle question sans réponse, pour avancer quand même sans bloquer ma progression.

## Acceptance criteria

1. Après cette spec, chacune des dimensions Données, Talents et Culture repose sur au moins 2 questions d'auto-évaluation.
2. Le nombre total de questions effectives d'auto-évaluation reste sous la cible courte décidée (cible de référence 12 à 16 questions, à valider dans le plan).
3. La complétion d'un parcours type reste sous la cible de temps décidée (cible de référence 6 à 7 minutes, à valider).
4. Chaque nouvelle question est affichée en français par défaut et dispose d'une version anglaise, comme les questions existantes.
5. Chaque nouvelle question utilise un type de réponse déjà supporté : curseur entier 1 à 5, ou collection pour les cases à cocher, ou choix unique. Aucune réponse libre nouvelle n'est introduite hors du cas d'usage existant.
6. Le score par dimension continue d'être calculé pour les 6 piliers, sans erreur et sans dimension vide, y compris quand certaines nouvelles questions sont laissées sans réponse.
7. Une réponse manquante à une nouvelle question est tolérée et traitée comme une réponse partielle, sans bloquer la progression ni la soumission.
8. L'étape de confirmation et le pré-remplissage de la taille d'entreprise fonctionnent exactement comme avant.
9. Le score global, les poids des 6 dimensions et la formule de triangulation restent inchangés par rapport à la situation actuelle.
10. Chaque nouvelle question est rattachée à un pilier Cisco et à une justification de référence, comme les questions existantes du référentiel.

## Hors scope

- Refonte du scoring global ou changement de la formule de triangulation.
- Modification des poids des 6 dimensions.
- Création d'une 7e dimension ou de toute dimension hors des 6 piliers Cisco.
- Questionnaire adaptatif ou branchant, questions conditionnelles.
- Refonte de l'étape de cas d'usage prioritaire.
- Adaptation du questionnaire invité raccourci de la spec 02 multi-respondent. L'impact est signalé en question ouverte, pas traité ici.
- Nouvelles sources de signaux externes.

## Risques et questions ouvertes

- **Question** : combien de questions ajouter exactement, et sur quelles dimensions au-delà des trois identifiées ? | Décision attendue : arbitrage final dans le plan, en respectant la cible de robustesse de 2 questions minimum par dimension.
- **Question** : quelle cible de temps et de nombre de questions retenir pour assumer le compromis rapidité contre fiabilité ? | Décision attendue : valeur de référence proposée ici (12 à 16 questions, 6 à 7 minutes), à confirmer.
- **Risque** : étoffer le solo dégrade l'avantage des 5 minutes. | Mitigation : limiter strictement le renfort aux dimensions sous-couvertes et mesurer le temps de complétion sur un parcours type.
- **Risque** : les nouvelles questions cassent le calcul du score par dimension ou la soumission si le typage diverge de la spec 05. | Mitigation : réutiliser uniquement les types de réponse déjà validés et vérifier l'absence de régression sur le scoring.
- **Risque** : l'agrégation par dimension doit accueillir de nouvelles questions. | Mitigation : ajuster l'agrégation interne d'une dimension est permis, mais sans toucher aux poids globaux ni à la formule. Toute modification de poids exige une décision explicite séparée.
- **Question** : faut-il répercuter le renfort sur le questionnaire invité raccourci de la spec 02, qui dérive du solo ? | Décision attendue : à trancher dans une spec dédiée, hors de celle-ci.

## Références

- `specs/00-foundations/QUESTIONNAIRE.md` : questionnaire actuel et mapping aux dimensions.
- `specs/00-foundations/SCORING.md` : formule, poids des dimensions, calcul par dimension. Le renfort ne doit pas modifier les poids ni la formule globale.
- `specs/05-questionnaire-scoring-fix/spec.md` : typage des réponses. Les nouvelles questions doivent s'y conformer.
- `specs/09-profil-entreprise-questionnaire/spec.md` : étape de confirmation et pré-remplissage de la taille. À ne pas casser.
- `specs/02-multi-respondent/spec.md` : questionnaire invité raccourci dérivé du solo. Impact à signaler, pas à traiter ici.
- Cisco AI Readiness Index 2025 : référentiel des 6 piliers.
- AI-CAM, Bruton et al. 2023 : niveaux de maturité.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code.
