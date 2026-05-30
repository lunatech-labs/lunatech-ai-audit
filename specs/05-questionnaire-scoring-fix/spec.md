# Spec : Correctif typage des réponses du questionnaire dans le scoring

**ID** : 05-questionnaire-scoring-fix
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

Le parcours de bout en bout est fonctionnel : saisie du SIREN, enrichissement automatique, questionnaire en 3 étapes, puis page de résultats et rapport PDF. Lors d'un test réel sur l'entreprise Danone, un écart sérieux est apparu. Avec des réponses moyennes à hautes saisies dans le questionnaire, le score affiché en sortie est de 25 sur 100, soit un niveau de maturité Initial alors que les réponses correspondent à un profil nettement plus avancé.

Ce score est le coeur de la valeur livrée au client. Un score faux décrédibilise tout l'audit, le rapport PDF et la suite commerciale. Cette spec concerne l'équipe produit et l'ingénieur qui pilotera le plan de correction.

## Problème

Le score affiché ne reflète pas les réponses déclarées par l'utilisateur. La partie déclarative du score, qui pèse 40 pour cent du score global selon `specs/00-foundations/SCORING.md`, est en réalité ignorée. Seuls les signaux externes issus de l'enrichissement et le score de faisabilité du cas d'usage contribuent. Le déclaratif tombe à zéro.

La cause racine se situe dans le passage du questionnaire vers le scoring. Les réponses sont persistées dans un format de type incompatible avec ce qu'attend le calcul des dimensions.

1. **Sliders persistés en chaînes de caractères.** Les champs de formulaire transmis par le navigateur sont fusionnés bruts dans les réponses stockées. Les valeurs de slider arrivent donc en texte, par exemple "4" et non 4. Le calcul des dimensions auto-évaluées attend un entier. Sur une valeur texte, la conversion en entier échoue et la dimension retombe à zéro. Toutes les dimensions alimentées par un slider sont touchées : stratégie, données, talents, culture.

2. **Cases à cocher non agrégées en collection.** Les questions à choix multiples comme la stack technique et la gouvernance sont émises par le navigateur sous forme de clés répétées. La désérialisation actuelle ne conserve qu'une seule valeur, en texte, au lieu de la liste complète des cases cochées. Le calcul attend une collection dont il compte les éléments. Sur une valeur texte unique, le compte échoue et la dimension retombe à zéro. Les dimensions infrastructure et gouvernance sont touchées.

Exemple constaté, réponses réellement stockées pour l'audit Danone :

```
{"q3_stage":"4","q4_roadmap":"3","q5_data":"3","q6_stack":"cloud",
 "q7_talents":"3","q8_governance":"charte","q9_culture":"4","q10_budget":"3"}
```

Les sliders sont en texte et les cases multiples réduites à une seule valeur. Le rapport PDF de démonstration ne montre pas le défaut car ses données ont été écrites à la main avec les bons types, entiers et collections. Le bug n'apparaît que sur un audit réellement rempli via le questionnaire.

## Solution proposée

Un audit rempli via le questionnaire doit produire un score qui reflète fidèlement les réponses déclarées. Le résultat attendu, exprimé en termes utilisateur :

- Une réponse de slider sur l'échelle 1 à 5 est interprétée comme un niveau, quel que soit le format de transmission du formulaire. Un slider haut produit une dimension haute, pas une dimension à zéro.
- Une question à choix multiples est interprétée comme l'ensemble des cases cochées. Cocher plusieurs cases produit un score plus élevé que cocher une seule case.

La spec ne prescrit pas l'implémentation. Plusieurs pistes sont possibles et le choix revient à la phase plan :

- normaliser le type des réponses au moment de la sauvegarde de l'étape, avant persistance, pour stocker des entiers et des collections,
- ou rendre le calcul des dimensions tolérant au type, en acceptant un entier comme une chaîne numérique et une valeur unique comme une collection à un élément,
- ou faire évoluer le parsing du formulaire pour regrouper nativement les clés répétées en collection et typer les sliders.

Quelle que soit la piste, le comportement observable décrit dans les critères d'acceptation doit être respecté, et la robustesse de la dégradation gracieuse conservée.

## User stories

1. En tant qu'**utilisateur qui remplit le questionnaire**, je veux **que mes réponses de slider comptent dans mon score**, pour **obtenir une évaluation fidèle à ce que j'ai déclaré**.
2. En tant qu'**utilisateur qui coche plusieurs cases**, je veux **que chaque case cochée pèse dans mon score**, pour **valoriser la richesse de mon environnement technique et de ma gouvernance**.
3. En tant que **client qui reçoit son résultat**, je veux **un score global cohérent avec mes réponses**, pour **avoir confiance dans l'audit et dans Lunatech**.
4. En tant qu'**ingénieur produit**, je veux **un test qui simule une soumission réelle et vérifie le score**, pour **éviter que la régression revienne sans être détectée**.

## Acceptance criteria

1. Quand un questionnaire est soumis avec des sliders à 4 et à 5, alors les dimensions auto-évaluées correspondantes obtiennent des scores élevés cohérents avec l'échelle, pas zéro. Vérifiable par un test qui simule la soumission puis lit le score obtenu.
2. Quand une question à choix multiples comme la stack technique ou la gouvernance reçoit plusieurs cases cochées, alors le score de cette dimension est proportionnel au nombre de cases cochées, pas zéro.
3. Quand une question à choix multiples reçoit une seule case cochée, alors le score correspond à une case, pas zéro.
4. Pour un audit réellement rempli avec des réponses moyennes à hautes, le score global est cohérent et nettement supérieur au cas constaté de 25 sur 100. Le résultat n'est pas dégénéré par un déclaratif ignoré.
5. La part déclarative contribue effectivement au score global, conformément au poids de 40 pour cent défini dans `specs/00-foundations/SCORING.md`. Pour deux audits identiques sauf des réponses déclarées plus hautes, l'audit aux réponses plus hautes obtient un score global strictement plus élevé.
6. Quand une réponse attendue est manquante ou invalide, alors la dimension concernée se dégrade proprement vers un score neutre, sans interruption ni erreur bloquante, conformément à la dégradation gracieuse de `CLAUDE.md`.
7. Aucune régression sur le rapport PDF, sur la page de résultats et sur l'audit de démonstration issu du seed. Ils continuent de produire le même résultat qu'avant le correctif.
8. Le correctif n'altère ni les poids, ni les formules, ni les seuils de maturité. Seule l'interprétation du type des réponses change.

## Hors scope

- Refonte du questionnaire ou ajout de questions.
- Changement du référentiel de scoring : poids des dimensions, formule globale, pondération 60 sur 40 déclaré sur externe, seuils AI-CAM. Seul le typage et le parsing des réponses est en cause.
- Modification du calcul des signaux externes ou de la faisabilité du cas d'usage, qui fonctionnent déjà sur les bons types.
- Le thème visuel et le rendu des pages, couverts par `specs/04-assets-statiques/spec.md` et `specs/00-foundations/DESIGN_SYSTEM.md`.
- Toute évolution du format JSON exposé en dehors de ce qui est nécessaire pour corriger le typage des réponses.

## Risques et questions ouvertes

- **Risque** : un correctif appliqué uniquement à la sauvegarde laisserait les audits déjà stockés avec des réponses mal typées. | Mitigation : décider en phase plan si le calcul doit aussi tolérer l'ancien format, ou si une reprise des données existantes est nécessaire. Le seed de démonstration sert de cas de non régression.
- **Risque** : un correctif appliqué uniquement au calcul laisserait des réponses mal typées en base, source d'ambiguïté pour d'autres consommateurs futurs. | Mitigation : trancher au plan l'endroit de la correction, idéalement au plus tôt dans le flux, à la sauvegarde.
- **Question** : où placer la correction parmi les trois pistes proposées, sauvegarde, calcul tolérant, ou parsing du formulaire ? | Décision attendue : phase plan.
- **Question** : faut il borner ou valider la liste des valeurs autorisées pour les cases à cocher au moment de la sauvegarde ? | Décision attendue : phase plan, sans élargir le scope au delà du typage.
- **Risque** : une valeur de slider hors de l'échelle 1 à 5 pourrait fausser le score. | Mitigation : confirmer que le cas hors échelle se dégrade vers un score neutre, conforme au critère 6.

## Références

- `src/routes/questionnaire.rs` : sauvegarde de l'étape et structure de formulaire qui fusionne les champs bruts.
- `src/scoring/dimensions.rs` : calcul des dimensions à partir des réponses, conversion des sliders et comptage des cases à cocher.
- `src/scoring/mod.rs` : calcul global, mix déclaré sur externe, faisabilité du cas d'usage.
- `specs/00-foundations/SCORING.md` : formats attendus des réponses, poids des dimensions, formule globale, niveaux AI-CAM.
- `CLAUDE.md` : dégradation gracieuse, conventions de sortie, pas d'em dash, pas d'emoji.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code une fois cette spec relue et validée.
