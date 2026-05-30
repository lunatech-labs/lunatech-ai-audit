# Spec : Assets statiques V1 (styles, radar, favicon)

**ID** : 04-assets-statiques
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

Les templates HTML de l'application existent déjà (`templates/base.html`, `home.html`, `questionnaire.html`, `results.html`). Ils référencent trois assets qui n'existent pas encore dans le dossier `static/` :

- une feuille de style `/static/css/styles.css`,
- un script `/static/js/radar.js`,
- aucun favicon n'est encore déclaré dans `base.html`.

Sans ces fichiers, les pages s'affichent sans mise en forme, le radar de la page résultats reste un canvas vide, et le navigateur réclame un favicon absent. Cette spec couvre la livraison de ces assets pour que le parcours utilisateur soit présentable en V1. Elle concerne l'équipe produit et front qui prépare la première démonstration aux clients Lunatech.

## Problème

L'application sert des pages fonctionnelles mais sans identité visuelle ni rendu graphique. Concrètement :

- les pages d'accueil, questionnaire et résultats apparaissent en HTML brut, sans couleurs ni grille, ce qui décrédibilise un outil offert à des clients.
- le canvas `#radar` de la page résultats porte déjà les scores des 6 piliers en `data-scores`, mais rien ne lit ces données ni ne dessine le graphe. L'utilisateur ne visualise pas son profil de maturité.
- l'absence de favicon produit une requête en erreur et un onglet navigateur générique, peu professionnel.

L'objectif est de rendre la V1 présentable et cohérente avec l'identité Lunatech, sans entamer un design system complet.

## Solution proposée

Livrer trois assets statiques alignés sur le markup et les conventions déjà en place.

### Identité visuelle

Une feuille de style qui habille l'ensemble des pages avec l'identité Lunatech : palette, typographie, espacements, mise en forme des composants déjà nommés dans les templates (barre supérieure, hero, étapes, cartes, listes de dimensions, plan 30-60-90, bouton de téléchargement). La couleur de marque est déjà injectée par les templates via une variable de marque sur certains éléments. La feuille de style doit respecter cette variable plutôt que coder la couleur en dur, pour que la marque reste pilotable depuis le serveur.

Le rendu doit être lisible sur mobile et sur desktop. Le français est la langue par défaut. Aucun texte n'est ajouté par les assets eux mêmes au delà de ce que portent déjà les templates.

### Radar de maturité

Un script qui, au chargement de la page résultats, lit les scores portés par le canvas `#radar` et dessine un radar à 6 axes correspondant aux 6 piliers Cisco. Les libellés des axes sont affichés en français par défaut. Si les données sont absentes ou invalides, le script échoue proprement sans casser le reste de la page.

### Favicon

Un favicon aux couleurs Lunatech, déclaré dans le gabarit de base, qui s'affiche dans l'onglet du navigateur sur toutes les pages.

## User stories

1. En tant que **client qui découvre l'outil**, je veux **des pages mises en forme et cohérentes**, pour **avoir confiance dans le sérieux de l'audit offert**.
2. En tant qu'**utilisateur qui termine son audit**, je veux **voir mon profil de maturité sous forme de radar à 6 axes**, pour **comprendre d'un coup d'oeil mes forces et mes écarts**.
3. En tant qu'**utilisateur sur mobile**, je veux **une mise en page lisible sans zoom ni défilement horizontal**, pour **réaliser l'audit depuis mon téléphone**.
4. En tant qu'**administrateur Lunatech**, je veux **que la couleur de marque reste pilotée par le serveur**, pour **personnaliser l'habillage sans modifier la feuille de style**.
5. En tant que **visiteur**, je veux **un favicon identifiable dans mon onglet**, pour **retrouver l'outil parmi mes onglets ouverts**.

## Acceptance criteria

1. Quand l'utilisateur ouvre n'importe quelle page de l'application, alors la feuille de style chargée depuis `/static/css/styles.css` s'applique et les pages ne sont plus en HTML brut.
2. La barre supérieure, le hero de la page d'accueil, les étapes, les cartes, la liste des dimensions, le plan 30-60-90 et le bouton de téléchargement PDF sont mis en forme (déjà présents comme classes dans les templates) et alignés visuellement.
3. La couleur de marque visible sur les éléments concernés provient de la variable injectée par le serveur. Si le serveur change cette couleur, l'habillage change sans modification de la feuille de style.
4. Sur une largeur d'écran mobile, le contenu reste lisible et il n'y a pas de défilement horizontal.
5. Quand l'utilisateur ouvre la page résultats, alors un radar à 6 axes est dessiné dans le canvas `#radar`.
6. Les 6 axes du radar correspondent, dans l'ordre, aux 6 piliers Cisco : Stratégie, Données, Infrastructure, Talents, Gouvernance, Culture. Les libellés sont affichés en français par défaut.
7. Le radar lit ses valeurs depuis le data-attribute `data-scores` du canvas. Ce data-attribute contient une liste de 6 nombres, chacun sur l'échelle 0 à 100 (échelle de SCORING.md), dans l'ordre des 6 piliers ci dessus. Les valeurs tracées correspondent à celles affichées dans la liste textuelle des dimensions de la même page.
8. L'échelle du radar va de 0 à 100, cohérente avec le score sur 100 affiché sur la page.
9. Si le canvas `#radar` est absent, vide, ou si `data-scores` est manquant ou invalide, le script ne génère pas d'erreur bloquante et le reste de la page reste utilisable.
10. Un favicon Lunatech est déclaré dans le gabarit de base et s'affiche dans l'onglet du navigateur sur toutes les pages. La requête du favicon ne renvoie plus d'erreur.
11. Aucun em dash et aucun emoji n'apparaissent dans le rendu produit par les assets.

## Hors scope

- Refonte ou création d'un design system complet (tokens, librairie de composants documentée).
- Mode sombre (dark mode), non demandé en V1.
- Thèmes personnalisables au delà de la couleur de marque déjà injectée par le serveur.
- Gestion ou bundling de la dépendance Chart.js : elle est déjà chargée via CDN dans `base.html`.
- Toute autre visualisation (barres de comparaison benchmark, courbes), seul le radar des 6 piliers est couvert ici.
- Animations avancées et micro interactions complexes.
- Internationalisation des libellés du radar au delà du français par défaut. Le support anglais des libellés sera traité avec la bascule de langue globale, hors de cette spec.
- Modification du markup ou de la logique des templates existants, sauf l'ajout de la déclaration du favicon dans le gabarit de base.

## Risques et questions ouvertes

- **Risque** : le format ou l'ordre du `data-scores` du canvas pourrait diverger entre template et script. | Mitigation : figer le contrat dans les acceptance criteria 6 et 7 (6 valeurs, échelle 0 à 100, ordre des piliers identique à la liste textuelle).
- **Risque** : Chart.js chargé en `defer` via CDN pourrait ne pas être prêt quand le script s'exécute. | Mitigation : le script doit attendre que la page et la dépendance soient prêtes avant de dessiner, et échouer proprement sinon (critère 9).
- **Question** : faut il un favicon multi tailles (icône classique plus version haute résolution) ou un seul fichier suffit il pour la V1 ? | Décision attendue : produit, au moment du `/plan`.
- **Question** : la palette exacte et la typographie Lunatech sont elles déjà disponibles dans une charte interne à reprendre ? | Décision attendue : Nicolas fournit la charte ou valide une palette par défaut au `/plan`.

## Références

- `specs/00-foundations/ARCHITECTURE.md` : frontend léger Askama plus HTMX plus Chart.js via CDN, structure `static/`, flux utilisateur et page résultats.
- `specs/00-foundations/SCORING.md` : 6 piliers Cisco et échelle de score sur 100 affichée sur le radar.
- `CLAUDE.md` : conventions bilingue FR par défaut, pas d'em dash, pas d'emoji.
- `templates/base.html`, `templates/results.html` : markup existant qui consomme `styles.css`, `radar.js` et le canvas `#radar` avec `data-scores`.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code.
