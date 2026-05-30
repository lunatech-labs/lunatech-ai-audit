# Plan : Refonte du theme vers l'identite ivoire et bordeaux

**Spec** : `specs/08-refonte-theme-ivoire/spec.md`
**Source de verite visuelle** : `specs/00-foundations/DESIGN_SYSTEM.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Intention

La refonte n'ajoute aucune fonctionnalite. Elle remplace l'habillage "Editorial sombre et or" par "Editorial ivoire et bordeaux", sur les deux supports, web et PDF, en gardant inchanges la logique applicative, le modele de donnees, les routes, le scoring, les 7 sections du rapport et la pagination 8 a 12 pages.

Le perimetre est strictement visuel :

- palette ivoire et bordeaux, fond papier clair par defaut, encre pour le texte, bordeaux signature en filets et details, sections nuit en contrepoint ponctuel ;
- polices Instrument Serif (titres) et DM Sans (corps), embarquees cote PDF sous 3 Mo ;
- graphiques Plotters et Chart.js sur fond clair, profil et valeur en bordeaux ;
- logo officiel Lunatech pose sur un element sombre pour rester lisible.

La logique du World, de `report::pdf::build`, du JSON injecte et le decoupage en sections ne change pas. Seuls evoluent les polices embarquees, `theme.typ`, `components.typ`, les sections, `charts.rs`, `styles.css`, `base.html` et la fourniture des polices web et PDF.

## Decision 1 : mode clair par defaut cote PDF

Le drapeau `light-mode` de `theme.typ` passe a `true` et devient la base, non plus une variante reportee. Le design system designe le papier #F4EEE4 comme fond par defaut du PDF et l'encre comme texte. On inverse donc la decision 1 du plan v1.1 (`specs/01-pdf-report/plan-v1.1-theme-luxe.md`).

| Option | Avantages | Inconvenients | Verdict |
|---|---|---|---|
| Fond papier clair par defaut (retenu) | Fidele au design system, economique a l'impression, lecture longue confortable, coherent avec le web clair | Effet d'ouverture moins spectaculaire que le sombre | Retenu |
| Garder le sombre par defaut | Effet premium immediat | Contredit le design system, incoherent avec le web clair cible | Rejete |

On conserve neanmoins le mecanisme de bascule par drapeau (un seul point a inverser), mais sans plus le surdimensionner : le mode sombre devient le contrepoint ponctuel applique a des blocs precis (couverture, sections nuit, barre logo), pas un mode global de page. Concretement, le fond de page est papier, et les blocs sombres sont poses localement via des conteneurs `block(fill: nuit)`. La couverture est le principal bloc sombre, car elle porte le logo a wordmark blanc (voir Decision 6).

Contrainte d'accessibilite a verifier en phase tests : encre #1E1815 sur papier #F4EEE4 doit franchir WCAG AA pour le corps. Le bordeaux #7A2436 sur papier convient au texte d'accent et aux liens, a verifier aussi. Le gris legende reste reserve aux mentions secondaires. Sur les blocs nuit, le texte passe en papier chaud #FAF5EC.

## Decision 2 : table de jetons et strategie de renommage dans theme.typ

`templates/report/theme.typ` recoit la nouvelle table de jetons du design system. Le point sensible est le renommage : des tests de `typst_env.rs` referencent en dur les jetons `gold` et `blue` (appels `#score-gauge(.., color: gold)`, `#pill(.., color: blue)`). Renommer ou supprimer ces identifiants casse la compilation des tests.

Strategie retenue : remplacer franchement les jetons par les noms du nouveau systeme et mettre a jour les tests qui les referencent, plutot que de garder des alias trompeurs. Un alias `gold` pointant vers du bordeaux serait un piege de maintenance (nom mensonger). Le cout est borne : trois sites de test a adapter (voir section Tests).

Nouveaux jetons (valeurs du design system) :

```
// Fonds clairs
#let paper       = rgb("#F4EEE4")  // fond principal papier ivoire
#let paper-warm  = rgb("#FAF5EC")  // zones de lecture, texte clair sur fond sombre
#let paper-pale  = rgb("#ECE3D5")  // fond de section legerement contraste
#let white       = rgb("#FFFFFF")  // cartes et panneaux denses

// Accent signature
#let bordeaux       = rgb("#7A2436")  // accent principal : filets, details, liens, chiffres
#let bordeaux-deep  = rgb("#4E1722")  // survols, etats appuyes, contrastes forts
#let bordeaux-light = rgb("#D89AA6")  // accents discrets sur fond sombre
// teinte voilee gere via .transparentize / fill direct, pas de jeton rgba fige

// Encres et gris
#let ink        = rgb("#1E1815")  // texte principal sur papier
#let ink-soft   = rgb("#3B312C")  // texte secondaire, intertitres
#let muted      = rgb("#8C7E73")  // legendes, metadonnees
#let muted-light= rgb("#A89B91")  // variante claire du gris legende
#let hairline   = rgb("#D6CABB")  // filets tres discrets sur fond clair

// Sections sombres ponctuelles
#let night      = rgb("#1A1411")  // fond des blocs sombres et pied
#let night-soft = rgb("#2A211C")  // surfaces posees sur les blocs sombres
```

Renommages structurants par rapport au theme sombre actuel :

| Ancien jeton | Devient | Note |
|---|---|---|
| `ink` (fond encre #0E0F13) | `night` (#1A1411) | l'encre n'est plus le fond, c'est le contrepoint sombre |
| `surface` (#14151A) | `night-soft` (#2A211C) ou `white` selon contexte | surfaces sur fond clair = white, sur fond sombre = night-soft |
| `gold` (#C9A961) | `bordeaux` (#7A2436) | accent signature, le filet structurel passe au bordeaux |
| `blue` (#0B5FFF) | `bordeaux` (lien) ou accent de categorie | le bleu interactif n'existe plus, les liens passent au bordeaux |
| `yellow` (#FFD43B) | accent de categorie `copper` #A85525 pour l'alerte | usage parcimonieux, jamais dominant |
| `ivory` / `text-light` / `text-muted` | `paper` / `paper-warm` / `muted` | inversion clair |

Drapeau et derives :

```
#let light-mode = true                        // base claire par defaut (Decision 1)
#let page-fill  = if light-mode { paper } else { night }
#let body-fill  = if light-mode { ink }   else { paper-warm }
```

Familles et echelle :

```
#let serif-family = "Instrument Serif"  // titres et grands chiffres (etait Playfair Display)
#let font-family  = "DM Sans"           // corps (etait Inter)
```

Helpers a faire evoluer (memes signatures, habillage change) :

- `rule-gold` renomme en `rule-accent`, filet fin bordeaux. On documente le renommage ; aucun test ne le referencait en dur, c'est un helper interne aux sections.
- `section-title(body, color: body-fill)` : `serif-family`, fill `ink` par defaut, suivi d'un `rule-accent` (filet bordeaux fin). Le defaut de `color` reste `body-fill` (donc encre en mode clair).
- `subsection-title` : `serif-family`, fill `ink`.
- `caption-text` : `font-family` (DM Sans), fill `muted`.
- `pill(body, color: bordeaux)` : sur fond clair, fond `white` ou `paper-warm`, bordure fine `color`, texte `ink`. Defaut de `color` passe de `gold` a `bordeaux`. Sur un bloc sombre, une variante de fond `night-soft` reste possible via le parametre.

Pose du fond : aujourd'hui pose dans `report.typ` via `set page(fill: ink)`. On bascule `set page(fill: page-fill)` (papier) et `set text(fill: body-fill)` (encre). Les blocs sombres ponctuels sont poses localement, pas via le fill de page.

## Decision 3 : polices Instrument Serif et DM Sans, source et graisses

### Provenance et licence

Instrument Serif et DM Sans sont publiees sous licence OFL (SIL Open Font License 1.1), comme Inter et Playfair Display deja presents. On les recupere depuis Google Fonts (depot officiel `googlefonts/`), au format TTF pour l'embarquement PDF et WOFF2 pour le web. Le fichier `assets/fonts/OFL.txt` couvre deja Inter et Playfair sous OFL ; on ajoute la mention des deux nouvelles familles dans ce meme fichier de licence. Pas de nouveau crate, pas de telechargement reseau au runtime, assets figes dans le depot.

### Graisses a embarquer cote PDF (contrainte 3 Mo)

Instrument Serif n'existe qu'en une graisse Regular (400) plus son italique. C'est une serif a contraste fort pensee pour les titres. Les anciens helpers utilisaient des graisses serif 600 et 700 (Playfair), qui n'existent pas en Instrument Serif. Decision : on embarque Instrument Serif Regular (400) uniquement, et les helpers de titre cessent de demander `weight: "bold"`. Le caractere editorial vient du dessin de la serif, pas de la graisse. C'est conforme au design system qui parle de "serif a fort caractere", pas de serif grasse.

DM Sans couvre le corps avec plusieurs graisses. On embarque Regular (400), Medium (500), SemiBold (600) et Bold (700) pour couvrir corps, accents, sous-titres et mises en valeur, en parite avec ce qu'Inter offrait.

| Famille | Graisses embarquees | Role | Poids brut estime |
|---|---|---|---|
| Instrument Serif | Regular 400 | Titres, grands chiffres, intertitres serif | ~40 a 60 Ko |
| DM Sans | Regular 400, Medium 500, SemiBold 600, Bold 700 | Corps, listes, libelles, legendes, mises en valeur | ~4 x 60 a 90 Ko |

Total brut estime entre 280 et 420 Ko, du meme ordre que les 374 Ko actuels (4 Inter + 2 Playfair). Typst sous-ensemble les glyphes utilises dans le PDF final, l'empreinte reelle dans le fichier reste de l'ordre de quelques dizaines de Ko. Le PDF reste largement sous 3 Mo. Le test `total_embarque_sous_deux_mega_octets` (seuil 2 Mo) reste vrai et est conserve.

Inter et Playfair Display sont retires de la table `EMBEDDED`. Leurs TTF restent dans `assets/fonts/` sans etre references, ou sont supprimes en fin de lot pour eviter du poids mort ; a trancher au moment du code selon les autres usages eventuels.

### Impact sur fonts.rs et le FontBook

`src/report/fonts.rs` : la table `EMBEDDED` passe de (4 Inter + 2 Playfair) a (1 Instrument Serif + 4 DM Sans), soit 5 faces. `embedded_fonts()` et le cache `OnceLock` ne changent pas de logique. Le `FontBook` de `typst_env.rs` se construit toujours depuis `embedded_fonts()`, aucun changement de code la-bas, mais un test y depend de l'index 3 (voir Tests).

## Decision 4 : theme clair des graphiques Plotters dans charts.rs

Les SVG sont aujourd'hui dessines pour le fond encre via `ChartTheme::dark()` (fond #0E0F13, profil or, texte clair). Sur fond papier, il faut un theme clair ivoire et bordeaux. On ajoute un constructeur `ChartTheme::light_paper()` (ou on reactive et reoutille `from_config`), et on bascule le handler du rapport dessus.

| Element du graphique | Theme sombre actuel | Theme clair ivoire (cible) |
|---|---|---|
| Fond du SVG | encre #0E0F13 | papier #F4EEE4 |
| Grille et axes | gris clair desature mix 0.5 | encre desaturee / hairline #D6CABB, faible opacite |
| Texte des libelles | clair #F4F4EF | encre #1E1815 |
| Profil radar et barre client | or #C9A961 | bordeaux #7A2436 |
| Barre mediane | gris clair #8C8E88 | gris legende #8C7E73 (neutre, lisible sur papier) |

Points de conception :

- On garde le champ `background` du struct `ChartTheme` (deja present). Le fond n'est plus code en dur.
- Ajouter des constantes claires dediees : `PAPER_BACKGROUND` (#F4EEE4), `BORDEAUX` (#7A2436), `GRID_COLOR_PAPER`, `TEXT_COLOR_PAPER` (#1E1815), `MEDIAN_COLOR_PAPER` (#8C7E73).
- `ChartTheme::dark()` peut etre conserve pour d'eventuels blocs sombres du PDF qui porteraient un graphique, ou supprime si aucun bloc sombre ne porte de graphique (les graphiques vivent dans `dimensions.typ`, section claire). Recommandation : conserver `dark()` derriere `#[allow(dead_code)]` comme aujourd'hui pour `from_config`, et exposer `light_paper()` comme constructeur actif par defaut. A trancher au code selon le besoin de garder le chemin sombre.
- Le profil radar bordeaux utilise deja `.mix(0.25).filled()` pour le remplissage et un contour plein : le bordeaux maitrise du design system est respecte (accent, pas aplat criard).

Coherence avec Chart.js (web) : les memes valeurs hex (bordeaux #7A2436 pour la valeur, papier en fond, encre pour les axes, gris legende pour la mediane) sont reprises cote Chart.js dans le JS d'initialisation des graphiques web. La cohabitation des deux moteurs exige une seule table de couleurs de reference, le design system, recopiee aux deux endroits sans divergence.

## Decision 5 : web, styles.css et base.html

`static/css/styles.css` :

- Bloc `:root` : remplacer la palette sombre par la palette claire. `--ink` devient la couleur de texte (#1E1815) et non plus le fond ; introduire `--paper`, `--paper-warm`, `--paper-pale`, `--white`, `--bordeaux`, `--bordeaux-deep`, `--bordeaux-light`, `--ink-soft`, `--muted`, `--hairline`, `--night`, `--night-soft`. Renommer `--gold` en `--bordeaux`, retirer `--blue` et `--yellow` au profit du bordeaux et d'accents de categorie.
- `--brand` : le repli passe du bleu au bordeaux. La variable de marque pilotee par le serveur via `style="--brand: {{ primary_color }}"` sur `.topbar` reste cablee (design system, "couleur de marque pilotable cote serveur"). Si le serveur injecte une couleur, elle prime ; sinon repli bordeaux.
- `body` : `background: var(--paper)`, `color: var(--ink)`.
- `--font-serif` : `"Instrument Serif", Newsreader, Georgia, serif`. `--font-body` : `"DM Sans", system-ui, sans-serif`.
- `@font-face` : remplacer les declarations Playfair Display et Inter par Instrument Serif (400) et DM Sans (400, 500, 600, 700), pointant vers les WOFF2 a deposer dans `static/fonts/`.
- Filets : `--rule` et `--rule-faint` passent du or rgba au bordeaux rgba (ou hairline #D6CABB pour les separations douces). `--gold-soft` devient `--bordeaux-soft` (teinte bordeaux rgba 0.08).
- Boutons `.btn-pdf` : fond bordeaux, texte papier, survol bordeaux profond, focus visible net.
- Sections sombres en contrepoint : prevoir une classe utilitaire `.section-night` (fond `--night`, texte `--paper-warm`, accent `--bordeaux-light`) pour rythmer la page, conforme au design system. Optionnel selon les pages existantes, sans ajout de nouvelle page.

`templates/base.html` :

- La topbar utilise aujourd'hui un `.logo-dot` (pastille CSS) plus du texte, pas le SVG officiel. Decision : remplacer la pastille et le texte par le SVG officiel du logo (`/static/img/lunatech-logo.svg`), pose dans une barre a fond sombre (voir Decision 6). Le markup `<span class="logo-dot">` plus `brand-name` plus `brand-sub` cede la place a un `<img src="/static/img/lunatech-logo.svg" alt="Lunatech AI Audit">` dans un conteneur `.topbar` a fond nuit. Le `style="--brand: {{ primary_color }}"` reste sur la topbar pour la pilotabilite de marque des accents, sans recolorer le logo.

## Decision 6 : logo, placement et variante

L'asset en place (`static/img/lunatech-logo.svg`, 141x40) est la variante reversee : tuile rouge en degrade, wordmark et baseline en `fill="white"`. Sur fond papier clair, le wordmark blanc serait illisible.

Decision retenue : poser le logo sur un element sombre, des deux cotes, plutot que de fabriquer une variante a wordmark sombre. Cela evite de produire et maintenir un second asset, respecte l'integrite du logo (pas de recoloration) et cree un point d'ancrage sombre coherent avec le contrepoint nuit du design system.

- **PDF, couverture** : la couverture devient un bloc sombre `night` (#1A1411) en haut de page, portant le logo, le titre et le bloc d'identification en texte clair `paper-warm`. C'est le principal bloc nuit du document (coherent avec Decision 1). Le reste du PDF est clair.
- **Web, topbar** : la barre superieure passe en fond sombre `night`, le logo SVG blanc y est lisible, le filet de separation reste bordeaux fin.

Aspect ratio : l'ancien logo etait reference en `width: 150pt` sur un ratio 240x64 (~3.75:1). Le nouvel asset est 141x40 (~3.525:1). A `width: 150pt`, la hauteur passe d'environ 40pt a environ 42.5pt, ecart negligeable. On peut conserver `width: 150pt` en couverture, ou reduire a `width: 130pt` pour une tuile plus compacte conforme au principe "tuile compacte, wordmark a cote". A regler visuellement au code. Cote web, dimensionner par `height` (par exemple 28 a 32px) dans `.topbar img` pour un alignement propre.

Si la marque fournit plus tard une variante a wordmark sombre, le chemin virtuel `/assets/lunatech-logo.svg` (PDF) et `/static/img/lunatech-logo.svg` (web) restent stables, seul l'asset change. Le plan ne ferme pas cette porte.

## Architecture

Aucun nouveau module Rust. Fichiers touches :

```
src/
└── report/
    ├── fonts.rs    (modifie : EMBEDDED = 1 Instrument Serif + 4 DM Sans, tests maj)
    └── charts.rs   (modifie : ChartTheme::light_paper(), constantes claires, tests clairs)

templates/report/
├── theme.typ        (modifie : jetons ivoire/bordeaux, light-mode true, serif/sans, helpers)
├── report.typ       (modifie : set page fill paper, set text fill ink)
├── components.typ   (modifie : header/footer filets bordeaux, jauge bordeaux, banner clair)
└── sections/
    ├── cover.typ        (modifie : bloc nuit portant logo + titre, texte clair)
    ├── summary.typ      (modifie : habillage clair)
    ├── score.typ        (modifie : habillage clair)
    ├── dimensions.typ   (modifie : habillage clair + charts clairs)
    ├── usecase.typ      (modifie : habillage clair)
    ├── action_plan.typ  (modifie : habillage clair)
    └── methodology.typ  (modifie : habillage clair, liens bordeaux)

templates/
└── base.html        (modifie : topbar sombre, logo SVG officiel)

static/
├── css/styles.css   (modifie : palette claire, fonts, filets bordeaux, boutons)
├── fonts/           (ajout : InstrumentSerif-Regular.woff2, DMSans-{Regular,Medium,SemiBold,Bold}.woff2)
└── img/lunatech-logo.svg  (deja en place, inchange)

assets/fonts/
├── InstrumentSerif-Regular.ttf  (ajout)
├── DMSans-Regular.ttf           (ajout)
├── DMSans-Medium.ttf            (ajout)
├── DMSans-SemiBold.ttf          (ajout)
├── DMSans-Bold.ttf              (ajout)
└── OFL.txt                      (modifie : mention des deux familles)
```

Le World (`with_virtual_source`, `with_report_templates`, `REPORT_TEMPLATE_SOURCES`, `REPORT_ASSET_FILES`) ne change pas de logique ni de chemins.

## Modele de donnees

Aucun changement de schema, aucune migration SQL, aucun changement du JSON injecte dans `sys.inputs`. Struct Rust impactee, sans nouveau champ :

```rust
// src/report/charts.rs : nouveau constructeur, struct inchange
impl ChartTheme {
    /// Theme clair ivoire et bordeaux : fond papier, profil et barre client en
    /// bordeaux, axes en encre, mediane en gris legende neutre. Pur, deterministe.
    pub fn light_paper() -> ChartTheme { /* palette claire du design system */ }
}
```

## API surface

Aucune route HTTP modifiee. `/audit/:id/report.pdf` et les pages web inchangees en contrat. Surface publique Rust : ajout de `ChartTheme::light_paper()` (doc-comment `///` requis). `ChartTheme::dark()` conserve ou retire selon Decision 4.

## Flux principal

Inchange en logique, seul l'habillage change.

```
GET /audit/:id/report.pdf
  -> handler
  -> charge audit + scores + benchmark
  -> charts::radar_svg / comparison_bars_svg avec ChartTheme::light_paper()  <- change
  -> serialise data JSON (inchange)
  -> pdf::build
       World expose EMBEDDED (1 Instrument Serif + 4 DM Sans)  <- change
       compile report.typ (set page fill paper, texte encre)   <- change
       sections rendues en habillage clair, couverture en bloc nuit  <- change
  -> octets PDF
  -> Content-Disposition audit-ai-<siren>-<YYYYMMDD>.pdf  (inchange, SIREN sanitize)

GET / (et autres pages web)
  -> handler -> template Askama
  -> base.html topbar sombre + logo SVG, fond papier, polices DM Sans / Instrument Serif  <- change
  -> Chart.js initialise avec palette ivoire/bordeaux  <- change
```

## Erreurs

Aucune nouvelle variante d'`AppError`. On reutilise `AppError::Pdf` (police illisible dans `load_fonts`) et `AppError::Chart` (rendu SVG). Le seul panic tolere reste l'init au demarrage via `embedded_fonts()`, avec message FR clair, conforme aux conventions. Pas de `unwrap` ajoute en prod.

## Stratégie de tests

### Tests a adapter (sinon rupture)

- `src/report/fonts.rs` :
  - `load_fonts_renvoie_au_moins_six_fontes` et `load_fonts_renvoie_exactement_six_fontes` : passent a 5 faces (1 Instrument Serif + 4 DM Sans). Ajuster nombre et messages.
  - `embedded_fonts_exerce_le_cache` : seuil de 6 a 5.
  - `chaque_fonte_appartient_a_une_famille_connue` : familles attendues `"Instrument Serif"` ou `"DM Sans"`.
  - `deux_familles_inter_et_playfair` : renommer, attendre le set `{"DM Sans", "Instrument Serif"}`.
  - `au_moins_une_face_playfair_display` : renommer, attendre au moins une face `"Instrument Serif"`.
  - `graisses_par_famille_conformes_au_plan` : DM Sans = `[400, 500, 600, 700]`, Instrument Serif = `[400]`.
  - `aucune_fonte_italique_embarquee` : reste valable, on embarque uniquement des droites.
  - `total_embarque_sous_deux_mega_octets` et `polices_embarquees_non_vides` : restent verts.
- `src/report/typst_env.rs` :
  - `world_resout_library_book_et_main_sans_panic` verifie `world.book().info(3).is_some()`. Avec 5 faces, l'index 3 existe toujours (5 > 4). Le test reste vert sans modification, mais le commentaire mentionnant "les 4 graisses Inter" doit etre reecrit pour mentionner DM Sans.
  - `theme_et_components_compilent_via_le_world` appelle `#score-gauge(72, color: gold)`. Remplacer `gold` par `bordeaux`.
  - `tous_les_composants_du_theme_compilent` appelle `#pill("Niveau 3", color: blue)`. Remplacer `blue` par `bordeaux` (ou un accent de categorie expose).
  - `score_gauge_compile_aux_bornes_et_hors_bornes` appelle `#score-gauge(.., color: gold)`. Remplacer `gold` par `bordeaux`.
  - `theme_et_components_sans_em_dash`, `templates_report_sans_em_dash`, `le_logo_svg_et_la_couverture_sont_sans_em_dash` : restent valables, verifient l'absence d'em dash apres reecriture.
  - `le_logo_est_enregistre_au_chemin_attendu_par_la_couverture` : reste valable tant que `cover.typ` garde `image("/assets/lunatech-logo.svg"`.
  - `le_rapport_complet_integre_le_logo_de_couverture` (>= 3 images) et `rapport_complet_contient_les_deux_svg` (>= 2 images) : restent valables.
  - Tests de pagination 8 a 12 pages (`rapport_complet_compile_et_tient_dans_8_a_12_pages`, `rapport_riche_ne_depasse_pas_douze_pages`, `rapport_minimal_reste_au_moins_huit_pages`, `rapport_partiel_sans_use_case_compile`) : a re-verifier apres habillage. L'habillage ne change pas le volume de contenu, la pagination devrait tenir ; valider en integration.
  - `rapport_complet_contient_les_chaines_cles`, `rapport_partiel_et_complet_different_dans_le_texte` : independants de la couleur, restent valables.
- `src/report/charts.rs` :
  - Le helper de test local `theme()` (bleu/jaune) et les tests `from_config_*`, `parse_hex_*`, `radar_svg_utilise_couleur_primaire` (#0B5FFF), `comparison_bars_svg_utilise_couleurs_du_theme` (#0B5FFF, #FFD43B), `comparison_bars_svg_avec_mediane_differe_de_sans` : restent valables car ils construisent un theme local, independant du theme de production. On les conserve.
  - Tests `dark_*` et `*_sombre_*` : a faire muter en variantes `light_paper`. Renommer en `light_paper_expose_palette_design_system`, `radar_svg_clair_utilise_bordeaux_et_encre`, `radar_svg_clair_a_un_fond_papier_et_pas_d_encre_pleine`, etc. Verifier la presence de `#7A2436` (bordeaux), `#1E1815` (encre, libelles), `#F4EEE4` (fond papier), absence de fond sombre opaque, et determinisme.

### Tests a ajouter

- `charts.rs` : presence du bordeaux dans radar et barres clairs, presence du fond papier, mediane en gris legende #8C7E73 quand benchmark present, determinisme octet pour octet, non panic sur cas limites (zeros, centaines, mediane absente, scores hors bornes).
- `fonts.rs` : presence d'au moins une face `"DM Sans"` et d'au moins une face `"Instrument Serif"`.

### Integration et visuel

- **Integration PDF** : recompiler un PDF complet, verifier 8 a 12 pages, taille < 3 Mo, ouverture sans erreur, presence des familles Instrument Serif et DM Sans sous-ensembles, absence d'em dash dans le rendu.
- **Visuel manuel** : sample PDF et pages web, controler la lisibilite encre sur papier, le contraste bordeaux, le logo blanc sur barre/couverture sombre, les filets bordeaux, les titres serif. Valider WCAG AA encre sur papier et bordeaux sur papier.
- **Non-regression fonctionnelle** : page de resultats et audit de demonstration (`/audit/demo/result`, seed 0002) continuent de rendre sans erreur ; SIREN toujours sanitize dans le nom de fichier ; determinisme PDF maintenu (deux compilations identiques).
- **Coherence web/PDF** : comparer a l'oeil le radar et les barres Chart.js (web) et Plotters (PDF), memes couleurs, meme sobriete.

## Migration et compatibilite

- Pas de migration SQL, pas de changement de donnees, pas de changement de route ni de contrat JSON.
- Rupture de compilation a traiter : le renommage des jetons `gold`/`blue` casse trois tests de `typst_env.rs`, a adapter dans le meme lot que `theme.typ`. Le passage de `EMBEDDED` a 5 faces casse les tests de comptage de `fonts.rs`, a adapter dans le meme lot que `fonts.rs`. Le branchement de `ChartTheme::light_paper()` dans le handler du rapport remplace l'appel a `dark()`.
- Le plan v1.1 (`specs/01-pdf-report/plan-v1.1-theme-luxe.md`) decrit l'etat sombre desormais remplace ; ce plan 08 le supersede sur l'habillage. On ne reecrit pas le plan v1.1, ce plan vit a cote et fait foi pour l'habillage.
- Determinisme et budget < 3 Mo preserves. Pagination 8 a 12 pages a confirmer en integration.

## Decoupage en lots propose (pour /tasks)

Ordre retenu : jetons et polices d'abord (fondation partagee), puis PDF, puis web. Le PDF est traite avant le web car ses tests sont les plus contraignants (jetons figes dans les tests, FontBook, pagination), ce qui verrouille tot la table de couleurs et de polices que le web reutilise ensuite.

1. **Polices** : deposer Instrument Serif et DM Sans en TTF (`assets/fonts/`) et WOFF2 (`static/fonts/`), completer `OFL.txt`. Mettre a jour `EMBEDDED` de `fonts.rs` (5 faces) et adapter les tests fonts.
2. **Graphiques** : ajouter `ChartTheme::light_paper()` et les constantes claires dans `charts.rs`, faire muter les tests sombres en tests clairs, ajouter les tests bordeaux/papier.
3. **Jetons PDF** : introduire la table ivoire/bordeaux dans `theme.typ`, `light-mode = true`, `serif-family`/`font-family`, renommer les helpers (`rule-accent`, `pill` defaut bordeaux), adapter les trois tests de `typst_env.rs` referencant `gold`/`blue`.
4. **Fond et orchestrateur PDF** : `set page(fill: paper)`, `set text(fill: ink)` dans `report.typ`.
5. **Composants PDF** : `components.typ` (header/footer filets bordeaux, jauge bordeaux, banner clair).
6. **Sections PDF** : accorder les 7 sections, couverture en bloc nuit portant le logo, charts clairs dans `dimensions.typ`, liens bordeaux dans `methodology.typ`.
7. **Handler PDF** : brancher `ChartTheme::light_paper()` a la place de `dark()`.
8. **Web** : `styles.css` (palette claire, fonts, filets bordeaux, boutons, topbar sombre), `base.html` (logo SVG officiel dans une topbar sombre), Chart.js avec la palette ivoire/bordeaux.
9. **Integration et validation** : recompiler le PDF complet, valider pages, taille, polices sous-ensembles, demo et resultats web, contraste WCAG, coherence web/PDF.

## Estimation

- Taille : environ 30 a 50 lignes de Rust modifiees (fonts.rs, charts.rs, hors tests), environ 80 a 120 lignes de tests Rust adaptes ou ajoutes, environ 150 a 200 lignes de Typst remaniees (theme, report, components, 7 sections), environ 80 a 120 lignes de CSS remaniees plus le markup topbar de base.html.
- Effort : environ 8 a 12 heures cumulees, dont une part notable sur le reglage visuel fin (filets bordeaux, charts clairs, logo sur barre sombre) et la validation WCAG sur les deux supports.
- Nombre de taches estimees : environ 9.

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code sur cette refonte.
