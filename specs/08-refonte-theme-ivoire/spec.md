# Spec : Refonte du thème vers l'identité ivoire et bordeaux

**ID** : 08-refonte-theme-ivoire
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

L'identité visuelle du produit a été redéfinie. Le design system, source de vérité unique dans `specs/00-foundations/DESIGN_SYSTEM.md`, est passé de la direction "Editorial sombre et or" à la direction "Editorial ivoire et bordeaux", alignée sur la marque réelle de Lunatech telle que définie sur le site officiel. La palette, la typographie et le logo ont changé.

Or le code applique encore l'ancienne direction. Le thème PDF dans `templates/report/theme.typ` utilise un fond encre et un accent or, les polices Playfair Display et Inter. Les graphiques du rapport sont générés par un thème sombre dans `src/report/charts.rs`. Le CSS web dans `static/css/styles.css` suit l'ancienne palette. Le logo embarqué dans `static/img/lunatech-logo.svg` est un placeholder bleu et jaune qui ne correspond plus à la marque. Il y a donc un écart entre la spec validée et le rendu réel.

Cette spec concerne l'équipe produit, l'ingénieur qui réalignera le code, et la cohérence entre la promesse de marque et ce que voit le client.

## Problème

Le client voit aujourd'hui un rendu qui n'est pas celui de la marque Lunatech. Tant que le code n'est pas réaligné, le rapport PDF et les pages web affichent un thème sombre or, avec un faux logo, alors que la marque est claire, ivoire, avec un bordeaux signature et un logo rouge à marque blanche. Cet écart décrédibilise l'audit, qui est censé refléter une seule identité cohérente du site au PDF.

Les valeurs cibles, couleurs, polices et logo, sont déjà arrêtées dans le design system. Le manque est purement l'application de ces valeurs aux surfaces de rendu, web et PDF, sans régression fonctionnelle.

## Solution proposée

Le rendu web et PDF reflète l'identité ivoire et bordeaux définie dans le design system. Exprimé en termes observables :

- Les pages web et le rapport PDF utilisent la palette ivoire et bordeaux : fond papier clair, texte encre, accent bordeaux signature, sections sombres ponctuelles en contrepoint, conformément à la table de jetons du design system.
- Les titres sont en serif éditoriale Instrument Serif, le corps en DM Sans, sur les deux supports. Le PDF embarque les polices nécessaires en restant sous la cible de taille de fichier.
- Les graphiques du rapport, jauge, radar, barres comparatives, sont rendus sur fond clair avec l'accent bordeaux, cohérents entre Chart.js côté web et Plotters côté PDF.
- Le logo affiché est le logo officiel Lunatech, tuile rouge à marque blanche et wordmark, en barre supérieure web et sur la couverture du PDF. Le placeholder bleu et jaune est remplacé.

La spec ne prescrit pas l'implémentation. Le découpage exact des jetons, le choix des graisses de police embarquées, la stratégie de mode clair par défaut côté PDF et la fourniture de l'asset logo officiel reviennent à la phase plan. La direction et les valeurs, elles, sont figées par le design system.

## User stories

1. En tant que **client qui découvre l'outil puis ouvre le PDF**, je veux **une identité visuelle unique et cohérente**, pour **percevoir un partenaire AI sérieux et reconnaître la marque Lunatech**.
2. En tant que **client**, je veux **voir le vrai logo Lunatech**, pour **avoir confiance dans l'origine du document**.
3. En tant que **responsable de marque Lunatech**, je veux **que le rendu respecte la charte ivoire et bordeaux**, pour **garantir la cohérence de marque sur toutes les surfaces**.
4. En tant qu'**ingénieur produit**, je veux **une seule source de vérité appliquée au code**, pour **éviter les couleurs et polices codées en dur divergentes**.

## Acceptance criteria

1. Les pages web rendent la palette ivoire et bordeaux du design system : fond papier clair, texte encre, accent bordeaux. Aucune surface ne conserve l'ancien fond encre or par défaut.
2. Le rapport PDF rend la même palette ivoire et bordeaux, fond clair par défaut, accent bordeaux, sections sombres seulement en contrepoint ponctuel.
3. Les titres sont en Instrument Serif et le corps en DM Sans, sur le web et dans le PDF. Le PDF embarque ces polices et reste sous la cible de taille de fichier de 3 Mo.
4. La jauge de score, le radar des 6 piliers et les barres comparatives sont rendus sur fond clair avec l'accent bordeaux, cohérents visuellement entre le web et le PDF.
5. Le logo affiché en barre supérieure web et sur la couverture du PDF est le logo officiel Lunatech, tuile rouge à marque blanche, et non le placeholder bleu et jaune.
6. Aucune couleur ni police de l'ancienne direction sombre or ne subsiste en dur dans le code de rendu. Les valeurs proviennent des jetons du design system.
7. Aucune régression fonctionnelle : le PDF reste valide, dans sa fourchette de pagination, le SIREN est toujours sanitize dans le nom de fichier, la page de résultats et l'audit de démonstration continuent de fonctionner.
8. Le contraste du texte sur fond clair respecte les seuils d'accessibilité visés par le design system. Aucune information ne repose sur la seule couleur.
9. Aucun texte rendu ne contient d'em dash ni d'emoji.

## Hors scope

- Modification du design system lui même. Les valeurs et la direction sont déjà figées dans `specs/00-foundations/DESIGN_SYSTEM.md`. Cette spec applique, elle ne redéfinit pas.
- Changement de contenu du rapport, des sections, du scoring ou du questionnaire. Seul le rendu visuel change.
- Création graphique du logo officiel. La spec suppose que l'asset officiel est fourni. Sa production ou sa validation finale par la marque est hors code.
- Refonte de la structure de mise en page ou de la composition des sections au delà de l'application de la palette et des polices.
- Ajout de nouvelles pages ou de nouveaux composants.

## Risques et questions ouvertes

- **Risque** : embarquer deux nouvelles familles de polices peut faire dépasser la cible de 3 Mo du PDF. | Mitigation : limiter les graisses embarquées au strict nécessaire, à trancher au plan.
- **Risque** : le passage d'un fond sombre à un fond clair peut casser des contrastes ou des éléments pensés pour le sombre, notamment les graphiques. | Mitigation : revoir le thème des graphiques pour le fond clair, valider l'accessibilité.
- **Risque** : des couleurs ou polices codées en dur peuvent subsister à des endroits non évidents. | Mitigation : recenser au plan tous les points de rendu, web et PDF, qui portent des valeurs visuelles.
- **Question** : le PDF bascule-t-il en mode clair par défaut, l'actuel drapeau de mode clair étant désactivé ? | Décision attendue : phase plan.
- **Tranché** : l'asset logo officiel est fourni et en place dans `static/img/lunatech-logo.svg`, lockup horizontal tuile rouge à wordmark blanc.
- **Risque** : l'asset officiel est la variante réversée, wordmark blanc, pensée pour un fond sombre. Sur le fond papier clair du thème, le wordmark blanc serait illisible. | Mitigation : soit poser le logo sur un élément sombre en barre supérieure et en couverture, soit obtenir la variante à wordmark sombre pour les fonds clairs. À trancher au plan.
- **Question** : faut-il conserver une variante sombre optionnelle, ou supprimer entièrement l'ancien thème ? | Décision attendue : phase plan.

## Références

- `specs/00-foundations/DESIGN_SYSTEM.md` : source de vérité de la palette, des polices et du logo. Direction "Editorial ivoire et bordeaux".
- `templates/report/theme.typ` : jetons couleur et échelle typographique du PDF à réaligner.
- `templates/report/sections/cover.typ` : couverture portant le logo.
- `src/report/charts.rs` : thème des graphiques, à passer en fond clair bordeaux.
- `src/report/fonts.rs` : polices embarquées dans le PDF, à compléter avec Instrument Serif et DM Sans.
- `static/css/styles.css` : palette et polices web à réaligner.
- `static/img/lunatech-logo.svg` : asset logo, placeholder à remplacer.
- `specs/01-pdf-report/spec.md` et `specs/04-assets-statiques/spec.md` : specs de rendu impactées.
- `CLAUDE.md` : stack imposée, dégradation gracieuse, pas d'em dash, pas d'emoji.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code une fois cette spec relue et validée. Vérifier au préalable la disponibilité de l'asset logo officiel.
