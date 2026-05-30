# Plan : Assets statiques V1, theme luxe "Editorial sombre et or"

**Spec** : `specs/04-assets-statiques/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30 (revision theme luxe)
**Source de verite visuelle** : `specs/00-foundations/DESIGN_SYSTEM.md`

## Vue d'ensemble de l'approche

Cette feature ne touche presque pas au Rust. Le service statique existe deja dans `main.rs` (`ServeDir::new("static")` monte sur `/static`), et les templates referencent deja `/static/css/styles.css`, `/static/js/radar.js` et le canvas `#radar` avec son `data-scores`. Le travail consiste a livrer les fichiers d'assets et a ajouter dans le `<head>` de `base.html` les declarations de police et de favicon.

La revision par rapport au plan precedent : la feuille de style n'est plus un habillage sobre neutre mais l'application fidele du theme luxe "Editorial sombre et or" defini dans `DESIGN_SYSTEM.md`. Cela impose trois changements majeurs :

1. une palette de jetons CSS issue directement du design system (encre, surface, or, bleu, jaune, ivoire, texte clair, gris legende), au lieu d'une palette grise generique ;
2. une vraie typographie a deux familles avec contraste fort : une serif display pour les titres et Inter pour le corps, au lieu d'une pile `system-ui` ;
3. un radar et des composants pensés pour un fond encre sombre, pas pour un fond clair.

Trois livrables :

1. `static/css/styles.css` : theme luxe complet, jetons en variables CSS, marque pilotee par la variable serveur `--brand`.
2. `static/js/radar.js` : lit `data-scores` sur `#radar`, attend Chart.js (CDN, `defer`), dessine un radar a 6 axes lisible sur fond sombre, degrade proprement.
3. un favicon vectoriel coherent avec le theme, declare dans `base.html`.

Aucun bundler, aucun framework CSS, aucune dependance Rust ou JS ajoutee. Chart.js reste en CDN comme aujourd'hui.

## Architecture

Pas de nouveau module Rust. Arborescence creee ou modifiee :

```
static/                          (existe, contient deja img/lunatech-logo.svg)
├── css/
│   └── styles.css               (cree)  theme luxe complet
├── js/
│   └── radar.js                 (cree)  rendu radar Chart.js sur fond sombre
├── fonts/                       (cree)  police serif self-hosted, voir Typographie
│   ├── <serif>-600.woff2        (cree)  un seul poids display
│   └── <serif>-700.woff2        (cree)  optionnel, second poids
├── favicon.svg                  (cree)  favicon vectoriel principal
└── favicon.ico                  (cree)  repli anciens navigateurs

templates/
└── base.html                    (modifie) ajout dans <head> :
                                  - @font-face servi via styles.css (pas de balise)
                                  - 2 balises <link rel="icon">

src/main.rs                      (inchange) ServeDir sert deja /static
```

Decision sur la question ouverte favicon (mono ou multi taille) : un `favicon.svg` vectoriel comme source principale (net a toute resolution, leger, couleur pilotable) plus un `favicon.ico` 32x32 de repli pour les navigateurs sans support SVG et la requete racine `/favicon.ico`. Deux fichiers suffisent pour la V1, pas de jeu complet d'icones PWA (hors scope).

## Modele de donnees

Aucune struct ni table. Le seul contrat de donnees est le `data-attribute` du canvas, deja emis par `results.html` :

```html
<canvas id="radar" width="400" height="400"
        data-scores='[strategie, donnees, infra, talents, gouvernance, culture]'>
```

Contrat fige (acceptance criteria 11 a 13, aligne SCORING.md) :

| Index | Pilier Cisco | Libelle radar (FR) | Echelle |
|---|---|---|---|
| 0 | Strategy | Strategie | 0 a 100 |
| 1 | Data | Donnees | 0 a 100 |
| 2 | Infrastructure | Infrastructure | 0 a 100 |
| 3 | Talent | Talents | 0 a 100 |
| 4 | Governance | Gouvernance | 0 a 100 |
| 5 | Culture | Culture | 0 a 100 |

L'ordre et les libelles sont identiques a la liste textuelle `.dim-list` de `results.html`, ce qui garantit que les valeurs tracees correspondent aux valeurs affichees (AC 12).

## API surface

Aucun endpoint nouveau. Les assets sont servis par le `ServeDir` existant :

| Methode | Path | Sert |
|---|---|---|
| GET | /static/css/styles.css | feuille de style theme luxe |
| GET | /static/js/radar.js | script radar |
| GET | /static/fonts/<serif>-*.woff2 | police serif self-hosted |
| GET | /static/favicon.svg | favicon vectoriel |
| GET | /static/favicon.ico | favicon de repli |

## Dependances nouvelles

| Crate ou asset | Version | Justification |
|---|---|---|
| Aucune dependance Rust ou JS | n/a | Feature purement front, Chart.js deja en CDN. |
| Police serif display (fichiers woff2) | OFL | Voir section Typographie. Self-hosted sous `static/fonts`, pas un crate. |

Inter est deja embarque dans le projet (mentionne dans `DESIGN_SYSTEM.md` et utilise par le PDF). On reutilise la meme source pour le web, sans la re-telecharger.

## Decisions techniques

### Typographie : police serif retenue et mode de chargement

Le design system impose deux familles avec un contraste fort : serif display pour les titres, Inter pour le corps. Il propose Cormorant ou Playfair Display.

Comparaison des deux candidates :

| Critere | Cormorant (Garamond) | Playfair Display |
|---|---|---|
| Caractere | Elegant, fin, tres litteraire, contraste eleve | Contraste tres eleve, didone, affirme, "magazine" |
| Lisibilite a grande taille | Bonne, mais deliee fine | Excellente, taillee pour le display |
| Lisibilite a taille moyenne | Faiblit, trop fine | Tient mieux |
| Grands chiffres mis en scene (score, etapes) | Fins, peuvent manquer de presence | Forts, presence affirmee, ideaux pour le `.score-big` |
| Licence | OFL | OFL |
| Coherence avec le ton "partenaire AI serieux" | Tres litteraire, un peu fragile | Editorial premium et assertif |

**Decision : Playfair Display, poids 600 (semibold) pour titres et intertitres, 700 (bold) pour le grand chiffre de score.** Justification : le rendu doit poser de grands chiffres mis en scene (score sur 100, numeros d'etapes) et de gros titres de section. Playfair Display, didone a fort contraste, tient mieux ces usages display et porte un ton editorial premium assertif, plus en phase avec "un partenaire AI serieux, pas un quiz" que la finesse plus fragile de Cormorant. On limite a un ou deux poids pour le budget reseau.

Mode de chargement : **self-host sous `static/fonts/`, pas de CDN Google Fonts.** Pese des deux options :

| Option | Avantages | Inconvenients |
|---|---|---|
| Google Fonts via `<link>` | Zero fichier a gerer, cache navigateur partage en theorie | Dependance externe (le design system et la philosophie projet visent zero dependance externe), requete tierce bloquante pour le rendu des titres, fuite d'IP vers Google, FOUT plus marque si le CDN est lent, incoherence avec le PDF qui embarque ses polices |
| Self-host woff2 sous `static/fonts` | Aucune dependance externe, servi par le meme `ServeDir`, controle du `font-display`, coherence totale avec le PDF qui embarque deja Inter et embarquera la serif en V1.1, pas de fuite reseau | Deux a quatre fichiers woff2 a deposer (environ 30 a 60 Ko chacun en sous-set latin) |

Justification de l'arbitrage : la spec produit pousse vers zero dependance externe (c'est la regle pour le PDF, et la coherence web/PDF est un objectif explicite du design system). Le web peut tolerer un CDN, mais le cout d'un self-host est faible (quelques woff2) et le benefice est reel : pas de tiers, rendu maitrise, et la meme police serif servira au PDF V1.1. On charge la serif via `@font-face` dans `styles.css` avec `font-display: swap` pour eviter un texte invisible (FOIT). Inter est deja disponible dans le projet et reutilise de la meme maniere. On peut sous-setter en latin pour reduire le poids.

Pile de polices en repli :

```css
--font-serif: "Playfair Display", Georgia, "Times New Roman", serif;
--font-body: "Inter", system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
```

Echelle typographique (intentions, valeurs exactes a affiner a l'implementation) :

| Role | Famille | Intention |
|---|---|---|
| Titre de page (`h1`, `.score-big`) | serif | tres grand, contraste marque |
| Section (`h2`) | serif | grand |
| Sous section (`h3`) | serif ou Inter selon densite | moyen |
| Corps (`p`, listes, labels) | Inter | lecture confortable, interlignage genereux |
| Legende et mention (`.hint`, `.progress-label`, `.action-mapping`, footer) | Inter | plus petit, gris legende |

### CSS : jetons du design system et pilotage de la marque

Structure de `styles.css` en sections commentees (commentaires en francais), dans cet ordre :

1. **Jetons (`:root`)** : couleurs du design system, typographie, espacements, rayons, filets, transitions.
2. **`@font-face`** : declaration de la serif self-hosted (et d'Inter si non deja globale), `font-display: swap`.
3. **Reset leger et base** : `box-sizing: border-box`, `body` sur fond encre et texte clair, typographie de base, liens.
4. **Layout** : `.container`, `.topbar`, `.footer`.
5. **Composants par page**, dans l'ordre des templates (voir section Composants).
6. **Responsive** : media queries mobile en fin de fichier.

Jetons couleur, mappes 1 pour 1 sur le design system :

```css
:root {
  --ink:        #0E0F13;  /* fond principal des pages */
  --surface:    #14151A;  /* cartes, panneaux poses sur l'encre */
  --gold:       #C9A961;  /* accent premium : filets, details, bordures */
  --blue:       #0B5FFF;  /* accent interactif : liens, focus, actions */
  --yellow:     #FFD43B;  /* accent secondaire ponctuel, jamais dominant */
  --ivory:      #FAFAF7;  /* surface claire si besoin (peu utilise en V1) */
  --text:       #F4F4EF;  /* texte courant sur fond encre */
  --muted:      #A8A89F;  /* gris legende, mentions secondaires non critiques */
  --brand:      var(--blue);  /* repli si le serveur n'injecte rien */
  /* filets, espacements, rayons */
  --rule:       1px solid rgba(201, 169, 97, 0.35); /* filet or fin */
  --space:      1rem;
  --radius:     6px;
}
```

Pilotage de la marque (AC 7). Les templates posent deja la couleur de deux facons :

- `base.html` declare `style="--brand: {{ primary_color }}"` sur `.topbar` (cascade vers les enfants).
- plusieurs elements recoivent la couleur en inline direct : `.score-big` en `color`, `.btn-pdf` et le bouton questionnaire en `background`, `.progress-bar` en `background`.

Strategie : le CSS ne code jamais la couleur de marque en dur. On definit `--brand` au niveau `:root` avec repli sur le bleu Lunatech. Le CSS consomme `var(--brand)` la ou la marque doit apparaitre hors topbar (etat de focus interactif, accent d'action), et herite de la valeur serveur dans la topbar. Pour les elements deja stylises en inline par les templates, l'inline gagne sur le CSS, donc le CSS ne fournit qu'un repli coherent et ne se bat pas avec l'inline. Resultat : si le serveur change `primary_color`, la marque change sans toucher au CSS, et aucune couleur de marque n'est ecrite en dur dans `styles.css`.

Distinction or contre bleu (AC 5 et 6) : l'or (`--gold`) est reserve aux filets, bordures et details decoratifs, jamais en aplat de fond large. Le bleu (`--brand` / `--blue`) signale l'interactif : liens, etats de focus, actions. Le jaune (`--yellow`) reste un accent ponctuel. Cette separation semantique est tenue au niveau des jetons pour eviter de confondre decor et action.

Mode sombre par defaut (AC 3) : `body { background: var(--ink); color: var(--text); }`. Pas de theme clair alternatif (hors scope). Les rares zones claires eventuelles (non requises en V1) s'appuieraient sur `--ivory` en gardant les memes accents.

Pas de framework, CSS vanilla, grilles via Flexbox et CSS Grid natifs.

### Composants a habiller selon le design system

Liste basee sur les classes reelles des templates. Rendu attendu de chacun selon "Editorial sombre et or" :

| Composant (classes reelles) | Template | Rendu attendu |
|---|---|---|
| `.topbar`, `.brand`, `.logo-dot`, `.brand-name`, `.brand-sub`, `.nav-link` | base.html | Barre sobre sur encre, separee du contenu par un filet or fin en bas. `.brand-name` en Inter semibold clair, `.brand-sub` ("AI Audit") en gris legende ou or discret. `.logo-dot` petite pastille en `var(--brand)`. `.nav-link` clair, hover en bleu. Discrete, elle ne vole pas la vedette. |
| `.footer` | base.html | Filet or fin en separation haute, texte gris legende en Inter petit, beaucoup de respiration. |
| `.hero`, `.hero-content`, `.badge`, `.lead` | home.html | Grand titre serif `h1` a fort contraste sur encre, respiration genereuse autour. `.badge` compact, filet or ou fond surface, texte clair. `.lead` en Inter, interligne genereux, gris legende clair. Un filet or sous le hero comme detail premium. |
| `.audit-start`, `.input-row`, `input`, `button`, `.hint` | home.html | Formulaire aere. `label` en Inter. `input` sur fond surface, bordure filet or fin, focus en bleu (anneau visible). `button` action principale contrastee, bordure ou detail or admis, etat interactif et focus en bleu. `.hint` gris legende petit. |
| `.how`, `.steps`, `.step-num`, `h3` | home.html | `.steps` en grille aeree (4 colonnes desktop, 1 colonne mobile). `.step-num` grand chiffre serif mis en scene, accent or, sur fond surface ou cercle a filet or. `h3` serif moyen. |
| `.trust`, `.cards`, `.card` | home.html | Cartes = surfaces sombres (`--surface`) posees sur l'encre, separees par filets or fins, interieur aere. `h3` serif. Pas d'ombre lourde. |
| `.step-page`, `.progress-wrap`, `.progress-bar`, `.progress-label` | questionnaire.html | `.progress-wrap` rail discret sur surface, `.progress-bar` remplie en `var(--brand)` (deja pose en inline par le template). `.progress-label` gris legende. Titre d'etape `h2` serif. |
| `.step-form`, `label`, `select`, `input[type=range]`, `textarea`, `.form-actions` | questionnaire.html | Champs sur surface, filets or fins, focus bleu visible. `input[type=range]` stylise sobrement (piste surface, curseur or ou bleu). `.form-actions button` action principale, focus bleu. Respiration verticale entre champs. |
| `.results`, `.results-header`, `.kicker`, `h1`, `.score-big`, `.level`, `.gap` | results.html | `.kicker` gris legende en capitales discretes. `h1` serif grand. `.score-big` tres grand chiffre serif (Playfair 700), couleur `var(--brand)` posee en inline par le template, le `/100` en plus petit gris legende. `.level` libelle de maturite, badge or neutre. `.gap` mention chiffree, `<strong>` accentue (or pour neutre, ou jaune si gap d'alerte, mais toujours accompagne du libelle texte, AC accessibilite). |
| `.dimensions`, `.dim-list`, `#radar` | results.html | `.dim-list` liste aeree, chaque ligne separee par un filet or fin, libelle a gauche en Inter, valeur `/100` a droite. `#radar` canvas centre, borne en largeur (voir Radar). Jauge de score et radar coherents visuellement. |
| `.plan`, `.action-list`, `.action-item`, `.action-head`, `.action-title`, `.action-effort`, `.action-desc`, `.action-mapping` | results.html | Sections 30 / 60 / 90 avec `h3` serif. Chaque `.action-item` = panneau surface a filet or fin, `.action-title` clair semibold, `.action-effort` badge compact (or neutre), `.action-desc` corps Inter, `.action-mapping` gris legende petit (reference methodo). |
| `.cta`, `.btn-pdf` | results.html | `.btn-pdf` bouton de telechargement proeminent, fond `var(--brand)` (inline template), texte clair contraste, focus bleu visible, detail or admis en bordure. |

Aucune classe inventee : le CSS cible exclusivement les selecteurs deja presents dans le markup. Aucun texte n'est ajoute par les assets (AC 16, hors scope markup).

### Radar : techno, lecture du data-attribute, rendu sur fond sombre

Techno : **Chart.js, deja charge via CDN dans `base.html` avec `defer`.** On ne reimplemente pas un dessin canvas maison : Chart.js fournit deja le type `radar` avec axes, grille radiale, libelles et echelle 0 a 100, et il est deja une dependance du projet. Reimplementer a la main serait de l'over-engineering pour un seul graphe.

Le script est charge avec `defer` en bas de `results.html`, apres le chargement `defer` de Chart.js dans `base.html`. Pour rester robuste (risque CDN identifie dans la spec, AC 14), le script ne suppose pas que `Chart` est pret et se protege.

Logique, en JS vanilla sans dependance ajoutee :

```
1. point d'entree sur DOMContentLoaded (ou immediat si deja charge)
2. recuperer le canvas #radar ; absent -> sortie silencieuse
3. lire data-scores ; manquant ou vide -> sortie silencieuse
4. JSON.parse dans un try/catch ; erreur -> console.warn et sortie
5. valider : tableau de longueur 6, chaque element fini et borne 0 a 100 ; sinon sortie
6. verifier window.Chart ; absent -> polling borne (ex 10 tentatives a intervalle court)
   puis abandon propre avec console.warn
7. instancier un Chart type 'radar' aux couleurs du design system (voir ci dessous)
```

Couleurs du radar alignees sur le design system, sur fond encre sombre (AC 10) :

| Element du radar | Couleur | Source |
|---|---|---|
| Lignes de grille radiale | gris desature tres discret, ex `rgba(244,244,239,0.12)` | derive de `--text` |
| Lignes d'axe | filet discret meme registre | derive `--text` |
| Libelles d'axes (pointLabels) | texte clair `#F4F4EF` | `--text` |
| Graduations (ticks 0..100) | gris legende, fond transparent | `--muted` |
| Contour du profil | or `#C9A961` ou `var(--brand)` lu via getComputedStyle | `--gold` / `--brand` |
| Remplissage du profil | or translucide, ex `rgba(201,169,97,0.18)` | `--gold` accent maitrise |
| Points | or pleins, petits | `--gold` |

Lecture de la couleur de marque : `getComputedStyle(document.querySelector('.topbar')).getPropertyValue('--brand')` avec repli neutre, pour rester pilote serveur. Le profil peut s'appuyer sur l'or (accent premium maitrise) tout en gardant la coherence avec la jauge de score.

Configuration d'echelle : `scales.r.min = 0`, `scales.r.max = 100`, `ticks.stepSize = 20` (AC 13), coherent avec le `/100` affiche. Legende masquee (un seul jeu de donnees, libelle inutile). Aucun em dash ni emoji dans les libelles ni les messages console (AC 16).

Degradation propre (AC 14) : toute sortie anticipee est silencieuse cote utilisateur (rien ne casse la page), journalisee en `console.warn` pour le debug. Le reste de la page resultats (score, dimensions textuelles, plan, bouton PDF) reste pleinement utilisable meme sans radar.

### Responsive et accessibilite

Responsive (AC 9) :

- `box-sizing: border-box` global, `img` et `canvas` en `max-width: 100%`.
- `<meta viewport>` deja present dans `base.html`.
- `.container` largeur max et marges fluides.
- breakpoint principal autour de 720px : grilles multi colonnes (`.cards`, `.steps`, `.input-row`) en colonne simple, paddings reduits, `.score-big` adapte.
- `#radar` (attributs 400x400) borne en CSS par `max-width: 100%; height: auto;` pour eviter tout debordement horizontal sur mobile.

Accessibilite, contrastes verifies contre WCAG AA sur fond encre `#0E0F13` (calculs effectues au plan) :

| Paire | Ratio | Verdict AA |
|---|---|---|
| Texte clair `#F4F4EF` sur encre | 17.4:1 | OK texte normal (seuil 4.5) |
| Texte clair sur surface `#14151A` | 16.5:1 | OK |
| Or `#C9A961` sur encre | 8.5:1 | OK pour texte, filets et details |
| Bleu `#0B5FFF` sur encre | 3.7:1 | Insuffisant pour texte normal, OK pour grand texte, composants UI et anneaux de focus (seuil 3:1) |
| Jaune `#FFD43B` sur encre | 13.4:1 | OK |
| Gris legende `#A8A89F` sur encre | 8.0:1 | OK pour mentions secondaires |

Consequences pour l'implementation :

- Le texte courant reste en `--text` (largement AA). Le gris legende `--muted` est reserve aux mentions non critiques (AC 8 et design system). On vise un gris a contraste confortable (le `#A8A89F` indicatif passe AA pour du texte secondaire ; valeur exacte ajustable, mais ne pas descendre sous 4.5:1 pour tout texte significatif).
- Le bleu pur `--blue` ne porte pas de texte courant sur fond encre (3.7:1). On l'utilise pour les anneaux de focus, les composants interactifs et les grands elements (seuil 3:1 respecte). Pour un lien en texte courant qui doit etre lisible, soit on l'eclaircit, soit on combine couleur et soulignement plutot que la couleur seule.
- Etats de focus visibles et signales en bleu (AC accessibilite design system) : `:focus-visible` avec un anneau bleu net (`outline` ou `box-shadow`) sur liens, boutons, champs. Jamais de `outline: none` sans remplacement.
- L'information ne repose jamais sur la seule couleur : un drapeau de gap s'accompagne toujours de son libelle texte (deja porte par le markup).
- L'or sur fond sombre sert aux filets et details ; pour tout texte porteur d'information, on privilegie `--text`.

### Favicon : format et declaration

- `static/favicon.svg` : SVG minimal coherent avec le theme luxe. Fond encre `#0E0F13`, monogramme ou pastille en or `#C9A961` (et accent bleu Lunatech), reprenant l'esprit de la `.logo-dot` mais sur fond sombre pour coller au theme. Vectoriel, leger, net partout.
- `static/favicon.ico` : repli 32x32 pour navigateurs sans support SVG d'icone et pour la requete racine `/favicon.ico`.
- declaration dans `base.html`, dans le `<head>`, apres `<title>` :

```html
<link rel="icon" type="image/svg+xml" href="/static/favicon.svg">
<link rel="icon" type="image/x-icon" href="/static/favicon.ico">
```

C'est la seule modification de markup HTML autorisee par la spec (le reste du markup est hors scope). Le chargement de la police passe par `@font-face` dans `styles.css`, deja liee, donc aucune balise `<link>` de police a ajouter dans `base.html`.

### Service Axum

Aucune modification. `ServeDir::new("static")` sert deja css, js, fonts et favicons. La requete favicon ne renvoie plus 404 des que les fichiers existent et sont declares (AC 15). Si on voulait taire la requete racine `/favicon.ico` hors page, ce serait une route Axum supplementaire, mais c'est hors scope V1 et non demande.

## Points d'integration avec les templates Askama

| Template | Hooks consommes | Action |
|---|---|---|
| base.html | `.topbar`, `.brand`, `.logo-dot`, `.brand-name`, `.brand-sub`, `.nav-link`, `.footer`, `--brand` | styler ; ajouter les 2 `<link rel="icon">` |
| home.html | `.hero`, `.hero-content`, `.badge`, `.lead`, `.audit-start`, `.input-row`, `.hint`, `.how`, `.steps`, `.step-num`, `.trust`, `.cards`, `.card` | styler |
| questionnaire.html | `.step-page`, `.progress-wrap`, `.progress-bar`, `.progress-label`, `.step-form`, `.form-actions` | styler |
| results.html | `.results`, `.results-header`, `.kicker`, `.score-big`, `.level`, `.gap`, `.dimensions`, `.dim-list`, `.plan`, `.action-*`, `.cta`, `.btn-pdf`, `#radar` | styler ; le JS lit `#radar[data-scores]` |

Aucune classe inventee, aucun texte ajoute par les assets.

## Erreurs

Aucune variante `AppError` a ajouter. La feature est purement front (CSS, JS, fichiers statiques). La gestion d'erreur du radar est cote client : sorties silencieuses et `console.warn`, jamais d'exception bloquante (AC 14).

## Lien avec le rapport PDF (01 V1.1)

L'alignement du rapport PDF Typst sur le theme "Editorial sombre et or" (meme palette encre et or, memes filets, titres serif) est une feature distincte, traitee dans la **V1.1 du rapport PDF** (`specs/01-pdf-report/spec.md`). Elle impose d'embarquer une police serif display dans le template `.typ`, avec un budget de taille de fichier sous 3 Mo, et de trancher le poids exact a son propre plan. **Cet alignement PDF n'est pas dans le perimetre du present plan 04.** Note de coherence utile pour la V1.1 : la police serif retenue ici (Playfair Display) et son sous-set sont les memes que l'on embarquerait cote PDF, ce qui garantit l'identite visuelle unique web et PDF voulue par le design system.

## Decoupage en taches (preparation /tasks)

1. Deposer la police serif (Playfair Display, poids 600 et 700, woff2 sous-set latin) dans `static/fonts/`, sous licence OFL, et noter la provenance.
2. Creer `static/css/styles.css` : section jetons `:root` (palette design system, typographie, espacements, filets) et `@font-face` serif plus Inter, `font-display: swap`.
3. Reset leger plus base (body encre et texte clair, liens, typographie de base, focus visible global).
4. Layout : `.topbar` (filet or, marque, nav), `.container`, `.footer`.
5. Composants home : hero, badge, lead, formulaire `.audit-start`, `.how` plus `.steps` plus `.step-num`, `.trust` plus `.cards`.
6. Composants questionnaire : `.step-page`, barre de progression, `.step-form`, champs, `.form-actions`.
7. Composants resultats : entete et `.score-big`, `.dim-list`, `.plan` plus `.action-*`, `.cta` plus `.btn-pdf`.
8. Responsive : breakpoint 720px, bornage du `#radar`, verification absence de scroll horizontal.
9. Creer `static/js/radar.js` : lecture et validation de `data-scores`, attente bornee de Chart.js, instanciation du radar aux couleurs du design system, degradation propre.
10. Creer `static/favicon.svg` et `static/favicon.ico` au theme sombre et or.
11. Modifier `base.html` : ajouter les 2 `<link rel="icon">` dans le `<head>`.
12. Verification de bout en bout (voir Strategie de tests).

## Strategie de tests

Verification observable, par acceptance criterion :

| AC | Verification |
|---|---|
| 1 | `cargo run`, ouvrir `/` : pages plus en HTML brut. `curl -I /static/css/styles.css` renvoie 200. |
| 2 | Inspection visuelle home, questionnaire, results : topbar, hero, etapes, cartes, dim-list, plan 30-60-90, bouton PDF mis en forme et alignes selon le design system. |
| 3 | `body` sur fond encre `#0E0F13`, texte courant clair `#F4F4EF` (DevTools computed styles). |
| 4 | Titres rendus en Playfair Display (serif), corps en Inter ; contraste typographique visible. Verifier le chargement des woff2 (onglet Network, 200). |
| 5 | Filets or fins entre zones, aucun aplat or de fond large (inspection visuelle). |
| 6 | Liens, boutons, focus en bleu ; jaune absent comme couleur dominante. |
| 7 | Lancer avec une `primary_color` differente : la marque change sans editer `styles.css`. Grep : aucune couleur de marque en dur dans le fichier. |
| 8 | Contrastes texte clair sur encre, or et gris legende verifies AA (voir tableau accessibilite). Focus bleu a 3:1 minimum. |
| 9 | DevTools largeur mobile (360px) sur les trois pages : aucun scroll horizontal, texte lisible. |
| 10 | Page resultats avec audit complet : radar dessine dans `#radar`, lisible sur fond sombre (axes et libelles clairs, profil or). |
| 11 | 6 libelles d'axes dans l'ordre Strategie, Donnees, Infrastructure, Talents, Gouvernance, Culture, en francais. |
| 12 | Valeurs tracees identiques a `.dim-list`. Modifier `data-scores` et observer le trace suivre. |
| 13 | Echelle radiale de 0 a 100, pas de 20. |
| 14 | Retirer ou corrompre `data-scores`, retirer le canvas, simuler Chart.js absent : page utilisable, `console.warn` present, pas d'erreur bloquante. |
| 15 | Favicon affiche dans l'onglet sur les trois pages. `curl -I /static/favicon.svg` et `/static/favicon.ico` renvoient 200, plus de 404 favicon. |
| 16 | Recherche d'em dash et d'emoji dans `styles.css`, `radar.js`, `favicon.svg` : aucun. |

Verifications automatisables possibles (non bloquantes V1) : test d'integration Axum `GET /static/css/styles.css`, `/static/js/radar.js`, `/static/fonts/*.woff2`, favicons, assert 200 plus content-type. Le rendu du radar reste verifie manuellement (canvas, pas de DOM testable sans navigateur headless, hors scope V1).

## Risques techniques et arbitrages

| Risque ou arbitrage | Decision |
|---|---|
| Chargement de la police serif (dependance, fuite reseau) | Self-host woff2 sous `static/fonts`, pas de CDN Google Fonts. Coherence web/PDF et zero dependance externe. |
| FOUT / FOIT au chargement de la serif | `font-display: swap` ; pile de repli serif (Georgia, Times) proche en metriques ; sous-set latin pour reduire le poids. |
| Contraste insuffisant sur fond sombre | Contrastes calcules au plan (tableau accessibilite). Bleu pur reserve focus et UI (3:1), pas au texte courant. Gris legende reserve aux mentions non critiques. |
| Poids du CSS | CSS vanilla, pas de framework, jetons partages, structure unique. Cible environ 350 a 500 lignes, reste leger. |
| Chart.js en `defer` pas pret a l'execution de radar.js | Polling borne sur `window.Chart` puis abandon propre avec `console.warn`. Aucune dependance ajoutee. |
| Divergence ordre ou format `data-scores` template vs script | Contrat fige (6 valeurs, ordre des piliers, echelle 0 a 100), identique a `.dim-list`. radar.js valide longueur et bornes. |
| Couleur de marque codee en dur par erreur | CSS consomme `var(--brand)` avec repli `:root` ; JS lit `--brand` via getComputedStyle. Verification AC 7 et 16. |
| Debordement horizontal du canvas 400px sur mobile | `max-width: 100%; height: auto` sur `#radar`. |
| Or employe en grand aplat par erreur | L'or est cantonne aux filets, bordures et details au niveau des jetons et des regles. Verification AC 5. |

## Estimation

- Taille : environ 400 a 550 lignes de CSS (theme luxe, plus riche que l'habillage neutre precedent), environ 70 a 100 lignes de JS, un SVG de favicon court, 2 lignes de template, plus les fichiers woff2 deposes. Zero ligne de Rust.
- Effort : environ 6 a 9 heures (l'essentiel sur le CSS du theme luxe, la typographie, le radar sur fond sombre et la verification visuelle plus contraste).
- Nombre de taches estimees : environ 12 (voir Decoupage en taches).

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code.
