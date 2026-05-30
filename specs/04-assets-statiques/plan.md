# Plan : Assets statiques V1 (styles, radar, favicon)

**Spec** : `specs/04-assets-statiques/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Vue d'ensemble de l'approche

La feature ne touche presque pas au Rust. Le service statique est deja en place dans `main.rs` (`nest_service("/static", ServeDir::new("static"))`), et les templates referencent deja `/static/css/styles.css`, `/static/js/radar.js` et le canvas `#radar` avec son `data-scores`. Le travail consiste donc a livrer trois fichiers d'assets et a ajouter une seule ligne de declaration favicon dans `base.html`.

Trois livrables :

1. Une feuille de style CSS vanilla qui habille les classes deja presentes dans les quatre templates, avec une palette pilotee par variables CSS et respect de la variable de marque injectee par le serveur.
2. Un script `radar.js` qui lit `data-scores` sur le canvas `#radar`, attend que Chart.js (charge en CDN avec `defer`) soit pret, dessine un radar a 6 axes, et echoue proprement si les donnees sont absentes ou invalides.
3. Un favicon aux couleurs Lunatech, place dans `static/`, declare une seule fois dans `base.html`.

Aucun bundler, aucun framework CSS, aucun ajout de dependance Rust ou JS. Chart.js reste en CDN comme aujourd'hui.

## Architecture

Pas de nouveau module Rust. Arborescence des fichiers crees ou modifies :

```
static/                         (cree, vide aujourd'hui)
├── css/
│   └── styles.css              (cree)  feuille de style globale
├── js/
│   └── radar.js                (cree)  rendu du radar Chart.js
├── favicon.svg                 (cree)  favicon vectoriel principal
└── favicon.ico                 (cree)  repli pour anciens navigateurs

templates/
└── base.html                   (modifie) ajout des deux balises <link rel="icon">

src/main.rs                     (inchange) ServeDir sert deja /static
```

Decision sur la question ouverte de la spec (favicon mono ou multi taille) : un `favicon.svg` vectoriel comme source principale (net a toute resolution, leger, pilotable en couleur) plus un `favicon.ico` de repli pour les navigateurs anciens et l'onglet par defaut. Deux fichiers suffisent pour la V1, pas de jeu complet d'icones PWA (hors scope).

## Modele de donnees

Aucune struct ni table. Le seul contrat de donnees est le `data-attribute` du canvas, deja emis par `results.html` :

```html
<canvas id="radar" width="400" height="400"
        data-scores='[strategie, donnees, infra, talents, gouvernance, culture]'>
```

Contrat fige (acceptance criteria 6 et 7, aligne SCORING.md) :

| Index | Pilier Cisco | Libelle radar (FR) | Echelle |
|---|---|---|---|
| 0 | Strategy | Strategie | 0 a 100 |
| 1 | Data | Donnees | 0 a 100 |
| 2 | Infrastructure | Infrastructure | 0 a 100 |
| 3 | Talent | Talents | 0 a 100 |
| 4 | Governance | Gouvernance | 0 a 100 |
| 5 | Culture | Culture | 0 a 100 |

L'ordre et les libellés sont identiques a la liste textuelle `.dim-list` de `results.html`, ce qui garantit que les valeurs tracees correspondent aux valeurs affichees.

## API surface

Aucun endpoint nouveau. Les assets sont servis par le `ServeDir` existant :

| Methode | Path | Sert |
|---|---|---|
| GET | /static/css/styles.css | feuille de style |
| GET | /static/js/radar.js | script radar |
| GET | /static/favicon.svg | favicon vectoriel |
| GET | /static/favicon.ico | favicon de repli |

## Decisions techniques

### CSS : variables et pilotage de la marque

Structure de `styles.css` en sections commentees (commentaires en francais) :

1. `:root` : variables de design (couleurs neutres, typographie, rayons, espacements, ombres).
2. Reset leger et base (box-sizing, body, typographie).
3. Layout (`.container`, `.topbar`, `.footer`).
4. Composants par page, dans l'ordre des templates : `.hero` et `.audit-start` (home), `.how` et `.steps`, `.trust` et `.cards`, `.step-page` et `.progress-bar` et `.step-form` (questionnaire), `.results` et `.score-big` et `.dim-list` et `.plan` et `.btn-pdf` (resultats).
5. Media queries mobile en fin de fichier.

Pilotage de la marque (acceptance criterion 3). Les templates posent deja la couleur de deux facons :

- `base.html` declare `style="--brand: {{ primary_color }}"` sur `.topbar`.
- plusieurs elements recoivent la couleur en inline direct (`.score-big` en `color`, `.btn-pdf` et le bouton questionnaire en `background`, `.progress-bar` en `background`).

Le CSS ne doit jamais coder la couleur de marque en dur. Strategie retenue :

- definir `--brand` au niveau `:root` avec une valeur de repli neutre (par exemple le bleu Lunatech par defaut), pour le cas ou le serveur n'injecterait rien.
- comme `--brand` est aussi pose sur `.topbar` par le serveur, le CSS qui consomme `var(--brand)` sur les enfants de la topbar (`.logo-dot`, `.brand-sub`, `.nav-link:hover`) heritera de la valeur serveur.
- pour les elements hors topbar deja stylises en inline par les templates (bouton PDF, score, barre de progression), l'inline du template gagne deja sur le CSS, donc le CSS ne fait que fournir un repli `var(--brand)` coherent et ne se bat pas avec l'inline.

Resultat observable : si le serveur change `primary_color`, la topbar et tout ce qui herite de `--brand` changent sans toucher au CSS, et les elements en inline suivent aussi puisqu'ils lisent `primary_color` cote template. Aucune couleur de marque ecrite en dur dans `styles.css`.

Pas de framework, CSS vanilla, grille via Flexbox et CSS Grid natifs.

### Responsive (acceptance criterion 4)

- `box-sizing: border-box` global, `img`/`canvas` en `max-width: 100%`.
- le `<meta viewport>` est deja present dans `base.html`.
- `.container` avec largeur max et marges fluides.
- breakpoint unique autour de 720px : passage des grilles multi colonnes (`.cards`, `.steps`, `.input-row`) en colonne simple, reduction des paddings, taille de `.score-big` adaptee.
- le canvas radar a `width`/`height` 400 en attributs, donc on le borne en CSS avec `max-width: 100%; height: auto;` pour eviter tout debordement horizontal sur petit ecran.

### radar.js : lecture du data-attribute et instanciation Chart.js

Le script est charge avec `defer` en bas de `results.html`, apres le chargement `defer` de Chart.js dans `base.html`. Les deux scripts `defer` s'executent dans l'ordre du document apres parsing, mais pour etre robuste (risque identifie dans la spec, criteres 9) le script ne suppose pas que `Chart` est forcement pret et se protege.

Logique, en JS vanilla sans dependance ajoutee :

```
1. point d'entree sur DOMContentLoaded (ou immediat si deja charge)
2. recuperer le canvas #radar ; s'il est absent, sortir silencieusement
3. lire l'attribut data-scores ; s'il est manquant ou vide, sortir silencieusement
4. JSON.parse dans un try/catch ; sur erreur, journaliser en console.warn et sortir
5. valider : tableau de longueur 6, chaque element fini et borne 0 a 100 ; sinon sortir
6. verifier la presence de window.Chart ; si absent, attendre proprement
   (petit polling borne dans le temps, ou ecoute) puis abandonner apres delai max
7. instancier un Chart de type 'radar' avec :
   - labels FR fixes dans l'ordre des 6 piliers
   - une serie unique (les 6 scores)
   - echelle radiale min 0, max 100, pas de 20
   - couleur de la serie alignee sur la marque (lue via getComputedStyle de --brand
     sur la topbar, avec repli neutre si vide), sans coder de couleur en dur metier
```

Points de decision :

- **Attente de Chart.js** : plutot qu'un `setTimeout` arbitraire, on teste `window.Chart` et, s'il manque, on attend via un court polling borne (par exemple 10 tentatives a intervalle court) puis on abandonne avec un `console.warn`. Cela couvre le criteres 9 et le risque CDN de la spec sans introduire de dependance ni de fragilite.
- **Pas de unwrap JS implicite** : tout `JSON.parse` est dans `try/catch`, toute sortie anticipee est silencieuse cote utilisateur (rien ne casse la page), journalisee en console pour le debug.
- **Lecture de la couleur de marque** : `getComputedStyle(document.querySelector('.topbar')).getPropertyValue('--brand')` pour rester pilote serveur, avec repli neutre. Aucun em dash, aucun emoji dans les libellés ni les messages console.
- **Echelle 0 a 100** : `scales.r.min = 0`, `scales.r.max = 100` (criteres 8), coherent avec le `/100` affiche.

### Favicon : format et declaration

- `static/favicon.svg` : SVG minimal aux couleurs Lunatech (un disque ou monogramme simple reprenant la pastille `.logo-dot`). Vectoriel, leger, net partout.
- `static/favicon.ico` : repli 32x32 pour navigateurs sans support SVG d'icone et pour la requete `/favicon.ico` racine.
- declaration dans `base.html`, dans le `<head>`, juste apres la balise `<title>` :

```html
<link rel="icon" type="image/svg+xml" href="/static/favicon.svg">
<link rel="icon" type="image/x-icon" href="/static/favicon.ico">
```

C'est la seule modification de markup autorisee par la spec (hors scope interdit le reste).

### Service Axum

Aucune modification. `ServeDir::new("static")` monte sur `/static` sert deja css, js et les deux favicons. La requete favicon ne renverra plus 404 des que les fichiers existent et sont declares (criteres 10). Note : certains navigateurs demandent encore `/favicon.ico` a la racine ; la declaration explicite des `<link rel="icon">` dans `base.html` couvre toutes les pages servies par l'app, ce qui satisfait le criteres. Si on veut aussi taire la requete racine `/favicon.ico` hors page (rare), ce serait une route Axum supplementaire, mais c'est hors scope V1 et non demande.

## Points d'integration avec les templates Askama

| Template | Classe ou hook consomme | Action |
|---|---|---|
| base.html | `.topbar`, `.brand`, `.logo-dot`, `.footer`, `--brand` | styler ; ajouter les 2 `<link rel="icon">` |
| home.html | `.hero`, `.badge`, `.lead`, `.audit-start`, `.input-row`, `.hint`, `.how`, `.steps`, `.step-num`, `.trust`, `.cards`, `.card` | styler |
| questionnaire.html | `.step-page`, `.progress-wrap`, `.progress-bar`, `.progress-label`, `.step-form`, `.form-actions` | styler |
| results.html | `.results`, `.results-header`, `.kicker`, `.score-big`, `.level`, `.gap`, `.dimensions`, `.dim-list`, `.plan`, `.cta`, `.btn-pdf`, `#radar` | styler ; le JS lit `#radar[data-scores]` |

Aucune classe inventee : le CSS cible exclusivement les selecteurs deja presents dans le markup. Aucun texte ajoute par les assets.

## Erreurs

Aucune variante `AppError` a ajouter. La feature est purement front (CSS, JS, fichiers statiques). La gestion d'erreur du radar est cote client : sorties silencieuses et `console.warn`, jamais d'exception bloquante (criteres 9).

## Stratégie de vérification

Verification observable, criterion par criterion :

| AC | Verification |
|---|---|
| 1 | `cargo run`, ouvrir `/` : les pages ne sont plus en HTML brut. `curl -I /static/css/styles.css` renvoie 200. |
| 2 | Inspecter visuellement home, questionnaire, results : topbar, hero, etapes, cartes, dim-list, plan 30-60-90 et bouton PDF mis en forme et alignes. |
| 3 | Lancer avec une `primary_color` differente en config, recharger : la marque change sans editer `styles.css`. Verifier qu'aucune couleur de marque n'est en dur dans le fichier. |
| 4 | DevTools en largeur mobile (par exemple 360px) sur les trois pages : aucun scroll horizontal, texte lisible. |
| 5 | Ouvrir une page resultats avec un audit complet : un radar est dessine dans `#radar`. |
| 6 | Verifier les 6 libelles d'axes dans l'ordre Strategie, Donnees, Infrastructure, Talents, Gouvernance, Culture, en francais. |
| 7 | Comparer les valeurs tracees aux valeurs de `.dim-list` : identiques. Modifier `data-scores` et observer le trace suivre. |
| 8 | Verifier que l'echelle radiale va de 0 a 100. |
| 9 | Retirer ou corrompre `data-scores`, retirer le canvas, simuler Chart.js absent : la page reste utilisable, un `console.warn` apparait, pas d'erreur bloquante. |
| 10 | Onglet navigateur affiche le favicon sur les trois pages. `curl -I /static/favicon.svg` et `/static/favicon.ico` renvoient 200, plus de 404 favicon dans les logs. |
| 11 | Recherche d'em dash et d'emoji dans `styles.css` et `radar.js` : aucun. |

Verifications automatisables possibles (non bloquantes pour la V1) : un test d'integration Axum qui `GET /static/css/styles.css` et `/static/js/radar.js` et assert 200 plus content-type. Le rendu du radar lui meme reste verifie manuellement (canvas, pas de DOM testable simplement sans navigateur headless, hors scope V1).

## Risques techniques et arbitrages

| Risque ou arbitrage | Decision |
|---|---|
| Chart.js en `defer` pas pret a l'execution de radar.js | Polling borne sur `window.Chart` puis abandon propre avec `console.warn`. Pas de dependance ajoutee. |
| Divergence ordre ou format `data-scores` template vs script | Contrat fige dans ce plan (tableau de 6, ordre des piliers, echelle 0 a 100), identique a `.dim-list`. radar.js valide la longueur et les bornes. |
| Couleur de marque codee en dur par erreur | CSS consomme `var(--brand)` avec repli `:root` ; JS lit `--brand` via getComputedStyle. Verification AC 3 et 11. |
| Debordement horizontal du canvas 400px sur mobile | `max-width: 100%; height: auto` sur `#radar`. |
| Favicon multi taille | Arbitrage : SVG vectoriel plus un `.ico` de repli, pas de set PWA complet (hors scope). |
| Palette et typographie Lunatech | Question ouverte de la spec. Arbitrage par defaut : palette sobre pilotee par `--brand` plus neutres gris, typographie system-ui en pile de polices (pas de webfont externe, performance et zero dependance). A valider par Nicolas ; si une charte existe, ajuster les valeurs `:root` sans changer la structure. |

## Estimation

- Taille : environ 250 a 350 lignes de CSS, environ 60 a 90 lignes de JS, un SVG de favicon court, 2 lignes de template. Zero ligne de Rust.
- Effort : environ 4 a 6 heures (l'essentiel sur le CSS responsive et la verification visuelle).
- Nombre de taches estimees : environ 5 a 6 (favicon, structure CSS et variables, styles par page, responsive, radar.js, declaration favicon dans base.html).

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code.
