# Design system : Editorial ivoire et bordeaux

## Statut

Source de vérité unique de l'identité visuelle de Lunatech AI Audit. Ce document fait foi pour toutes les surfaces produit : pages web et rapport PDF. Toute spec touchant au rendu, assets statiques, rapport PDF, futures pages, doit s'y référer plutôt que redéfinir des couleurs ou des polices en local. Les jetons ci dessous sont alignés sur l'identité de marque Lunatech telle que définie sur le site officiel. Leurs valeurs exactes restent ajustables en phase plan, mais la direction visuelle, elle, est figée.

Cette version remplace la direction précédente "Editorial sombre et or". L'ancien thème reposait sur un fond encre et un accent or, plus un logo placeholder bleu et jaune. Ces choix ne correspondaient pas à la marque réelle. La direction validée est désormais une base claire ivoire avec un accent bordeaux signature, alignée sur l'identité Lunatech.

## Contexte et intention

Lunatech offre cet audit à ses clients. Le rendu doit refléter un positionnement haut de gamme et la marque réelle de Lunatech : un partenaire AI sérieux, établi depuis 1993, pas un quiz en ligne. La direction retenue est "Editorial ivoire et bordeaux", un thème clair premium.

Principes directeurs :

- Fond papier ivoire chaud, qui donne une impression de revue éditoriale soignée et met le contenu en valeur.
- Typographie serif éditoriale pour les titres, à fort caractère, posée sur un sans serif sobre pour le corps.
- Bordeaux comme couleur signature : accent des filets, des détails, des chiffres mis en scène et de certains éléments d'action. Usage maîtrisé, présent mais jamais criard.
- Sections sombres ponctuelles en contrepoint, fond presque noir chaud, pour rythmer la lecture sans casser la cohérence.
- Beaucoup de respiration, du whitespace généreux, des filets fins plutôt que des bordures épaisses.
- Sobriété assumée. Pas de surcharge, pas de dégradés tape à l'oeil hors du logo, pas d'ombres lourdes.

L'objectif est qu'un dirigeant qui découvre l'outil, puis ouvre le PDF, perçoive une seule et même identité cohérente du début à la fin, et reconnaisse la marque Lunatech.

## Palette

Les valeurs sont les jetons de marque. Les usages priment, mais les hex sont ceux de l'identité officielle.

| Jeton | Hex | Usage |
|---|---|---|
| Papier (fond principal) | #F4EEE4 | Fond des pages web et des pages claires du PDF. Ivoire chaud. |
| Papier chaud | #FAF5EC | Variante de fond plus chaude, blocs et zones de lecture. Sert aussi de texte clair sur fond sombre. |
| Papier pâle | #ECE3D5 | Fond de section légèrement contrasté, séparations douces. |
| Blanc | #FFFFFF | Cartes et panneaux posés sur le papier, surfaces de contenu dense. |
| Bordeaux (accent signature) | #7A2436 | Accent premium principal : filets, détails de titres, liens, boutons, chiffres mis en scène. La couleur d'identité du produit. |
| Bordeaux profond | #4E1722 | Variante foncée du bordeaux : survols, états appuyés, contrastes forts. |
| Bordeaux clair | #D89AA6 | Variante claire : accents discrets sur fond sombre, détails secondaires. |
| Teinte bordeaux | rgba(122, 36, 54, 0.08) | Voile très léger pour fonds de mise en avant, surlignage discret. |
| Encre (texte principal) | #1E1815 | Texte courant sur fond papier. Presque noir, chaud. |
| Encre douce | #3B312C | Texte secondaire, intertitres sur fond clair. |
| Gris légende | #8C7E73 | Légendes, métadonnées, mentions discrètes. |
| Gris légende clair | #A89B91 | Variante plus claire du gris légende. |
| Pâle | #D6CABB | Filets très discrets, séparateurs sur fond clair. |
| Nuit | #1A1411 | Fond des sections sombres ponctuelles et du pied de page. |
| Nuit douce | #2A211C | Surfaces posées sur les sections sombres. |

Accents secondaires de catégorie, usage parcimonieux pour différencier des blocs ou des cas, jamais comme couleur dominante : Forest #2F5A40, Midnight #2A3F6E, Copper #A85525.

Règles d'emploi :

- Le bordeaux est l'accent signature. On l'utilise pour les filets, les détails, les liens et les chiffres, et de façon maîtrisée en aplat sur des blocs forts. Il porte l'identité, on ne le noie pas sous d'autres couleurs.
- Sur fond papier, le texte porteur d'information est en encre. Le bordeaux convient au texte d'accent et aux liens, son contraste sur papier étant suffisant.
- Les sections sombres en nuit sont un contrepoint ponctuel, pas la base. Le texte y passe en papier chaud.
- Les accents de catégorie restent rares et au service de la lecture, jamais décoratifs gratuits.

## Logo et marque Lunatech

Le logo Lunatech fait partie intégrante du thème. Il signe l'identité de bout en bout, de la barre supérieure web à la couverture du PDF, et n'est pas optionnel.

Le logo est une tuile à coins arrondis en dégradé rouge radial, du rouge vif #EA212E au rouge profond #9B0F17 en passant par #AE151E, portant une marque géométrique blanche, un carré ouvert prolongé d'une barre. Il s'accompagne du wordmark "LUNATECH" et de la mention "Est. 1993". Le rouge vif du logo et le bordeaux signature de la mise en page sont deux registres voisins mais distincts : le logo garde son rouge de marque, la mise en page signe au bordeaux. On ne recolore pas le logo pour épouser le bordeaux.

L'asset officiel fourni est le lockup horizontal en variante réversée : tuile rouge, wordmark et baseline en blanc. Cette variante est faite pour un fond sombre. Sur le fond papier clair du thème, le wordmark blanc serait illisible. On dispose donc de deux variantes : l'original `static/img/lunatech-logo.svg` à wordmark blanc pour les fonds sombres (couverture PDF), et `static/img/lunatech-logo-ink.svg` à wordmark encre pour les fonds clairs (barre supérieure web). La variante encre recolore le seul wordmark via un `<style>` interne au SVG (classe `.lb_path`), la tuile gardant son rouge de marque dans les deux cas.

Règles d'emploi :

- **Intégrité** : le logo garde son dégradé rouge et sa marque blanche. Pas de déformation, pas de recoloration, pas d'ombre lourde. Le wordmark "LUNATECH Est. 1993" reste en encre sur fond clair.
- **Placement** : en barre supérieure des pages web et en haut de la couverture du PDF. Respiration généreuse autour, jamais collé au titre ni écrasé contre un bord. La tuile reste compacte, le wordmark à côté.
- **Sur fond sombre** : sur une section nuit, la tuile rouge reste lisible telle quelle, le wordmark passe en papier chaud.
- **Chemin stable** : le logo est chargé via `/assets/lunatech-logo.svg` côté PDF, fichier virtuel servi au moteur Typst, et via `static/img/lunatech-logo.svg` côté web. L'asset officiel, lockup horizontal tuile rouge à wordmark blanc, est désormais en place à ce chemin. Le placeholder bleu et jaune de l'ancien thème a été remplacé. Toute future variante, par exemple à wordmark sombre, doit conserver ce chemin et le câblage.

## Typographie

Deux familles de marque, un contraste fort entre les deux.

- **Titres** : Instrument Serif, la serif éditoriale de la marque Lunatech, avec Newsreader puis Georgia en repli. Porte les titres de page, les grands chiffres mis en scène et les intertitres importants.
- **Corps** : DM Sans, le sans serif de la marque. Porte le texte courant, les listes, les libellés d'interface, les légendes.
- **Mono** : JetBrains Mono pour les éléments techniques ponctuels, code, identifiants, valeurs brutes, liens tokenisés.
- **Labels et eyebrows** : Space Grotesk, en capitales avec interlettrage large (letter-spacing 0.16em), pour les kickers, intertitres de section, badges de niveau et entêtes de colonnes. Aligné sur le site Lunatech. Sur le web, Space Grotesk et JetBrains Mono sont chargées via Google Fonts ; Instrument Serif et DM Sans restent self-hosted en woff2.

Échelle indicative, à affiner au plan, exprimée en intentions :

- Titre de page : très grand, serif Instrument Serif, fort caractère.
- Section : grand, serif.
- Sous section : moyen, serif ou DM Sans selon densité.
- Corps : DM Sans, taille de lecture confortable.
- Légende et mention : DM Sans, plus petit, en gris légende.

Principes :

- Le contraste entre la serif éditoriale et le sans serif sobre est volontaire et structurant. Il porte une grande partie de l'effet premium.
- Interlignage généreux sur le corps de texte pour la respiration.
- Pas d'em dash dans les contenus rendus. Pas d'emoji.

## Principes de mise en page

- **Respiration** : marges et espacements généreux. Le whitespace est un élément de design à part entière, pas du vide à combler.
- **Filets bordeaux fins** : on sépare et on structure avec des filets fins en bordeaux plutôt que des bordures épaisses ou des boîtes lourdes.
- **Contraste typographique** : titres serif éditoriaux posés sur du corps DM Sans sobre.
- **Hiérarchie claire** : une seule idée mise en avant par zone. On guide l'oeil, on ne le sature pas.
- **Sobriété** : peu d'effets, peu de couleurs simultanées, pas de surcharge décorative.

## Composants clés

Description en intention. Le rendu reste libre, mais la stack de visualisation est imposée par `CLAUDE.md` et ne se renégocie pas au niveau du design system : côté web, les graphiques s'appuient sur Chart.js chargé en CDN, posé sur HTMX et Alpine.js ; côté PDF, les graphiques sont des SVG générés par Plotters côté Rust puis compilés dans le template Typst. Aucun calcul de visualisation côté Typst, qui ne fait que la mise en page. Le design system fixe l'aspect, ces deux moteurs fixent le support. La cohérence visuelle entre Chart.js et Plotters, palette et sobriété identiques, est une contrainte de rendu, pas une liberté.

- **Logo Lunatech** : voir la section Logo et marque. Posé en barre supérieure web et en haut de couverture PDF, tuile rouge à marque blanche, wordmark en encre. Chemin stable, placeholder hérité à remplacer par le logo officiel.
- **Barre supérieure** : sur fond papier clair, sobre, logo Lunatech en variante encre, filet bordeaux fin en séparation, comme l'entête du site Lunatech. Discrète, elle ne vole pas la vedette au contenu.
- **Eyebrows et kickers** : courte étiquette en capitales Space Grotesk interlettrées (0.16em), en bordeaux ou gris légende, précédée d'un court filet bordeaux en tête. Pose le contexte au-dessus d'un titre.
- **Hero (page d'accueil)** : grand titre serif sur fond papier, beaucoup de respiration autour, un accent bordeaux sous forme de filet ou de détail, un appel à l'action clair en bordeaux.
- **Boutons** : action principale lisible et contrastée, fond bordeaux et texte papier chaud, survol en bordeaux profond. Action secondaire en style ghost : fond transparent, bordure et texte en encre, survol en voile papier chaud. L'état de focus reste visible et distinct, anneau ou contour bordeaux net.
- **Cartes et panneaux** : surfaces blanches ou papier chaud posées sur le fond papier, séparées par des filets bordeaux ou pâle fins, intérieur aéré.
- **Sections sombres** : blocs en nuit pour rythmer la page, texte en papier chaud, accent bordeaux clair, en contrepoint ponctuel.
- **Pied de page** : bloc en nuit pleine largeur, filet bordeaux fin en séparation haute, texte clair discret, comme le pied de page du site Lunatech.
- **Jauge de score** : visualisation premium et sobre du score sur 100, cohérente entre web et PDF. Le bordeaux marque la valeur atteinte, le reste reste discret sur le fond clair. Rendue via Chart.js sur le web et via un SVG Plotters embarqué dans le Typst pour le PDF, avec la même palette des deux côtés.
- **Radar des 6 piliers** : tracé lisible sur fond clair, axes et libellés en encre, surface du profil en accent bordeaux maîtrisé. Cohérent avec la jauge. Même double moteur, Chart.js sur le web et SVG Plotters dans le Typst pour le PDF. Les barres comparatives client contre médiane sectorielle suivent la même règle côté PDF.
- **Badges (niveau de maturité, percentile, drapeau de gap)** : éléments compacts, lisibles, couleur d'accent choisie selon le sens, bordeaux pour le premium neutre, accent de catégorie pour distinguer, jamais l'information portée par la seule couleur.

## Accessibilité

- L'encre (#1E1815) sur fond papier (#F4EEE4) offre un contraste élevé pour la lecture courante. À valider au plan contre les seuils WCAG AA.
- Le bordeaux (#7A2436) sur papier convient au texte d'accent et aux liens. Pour de longs paragraphes, préférer l'encre.
- Le gris légende sert uniquement à du texte secondaire de petite importance, jamais à de l'information critique, son contraste étant plus faible.
- Sur les sections sombres en nuit, le texte passe en papier chaud pour garder un contraste suffisant.
- L'information ne doit jamais reposer sur la seule couleur. Un drapeau de gap, par exemple, s'accompagne d'un libellé texte.
- Les états de focus interactifs sont visibles et signalés par un accent contrasté, bordeaux profond ou contour net.

## Application différenciée web et PDF

Même identité, deux supports, quelques ajustements assumés.

- **Web** : fond papier par défaut, rendu interactif via HTMX et Alpine.js, états de focus, responsive du mobile au desktop. Les graphiques sont rendus par Chart.js chargé en CDN. La couleur de marque reste pilotable côté serveur via la variable de marque existante, l'habillage s'appuie sur cette variable plutôt que sur des couleurs codées en dur quand c'est pertinent.
- **PDF** : même palette ivoire et bordeaux, mêmes principes de respiration et de filets, mêmes titres serif. Les graphiques ne sont pas du Chart.js mais des SVG générés par Plotters côté Rust, puis compilés dans le template Typst. Le rendu doit rester visuellement cohérent avec les graphiques web malgré ce moteur distinct.
- **Polices embarquées** : aligner le PDF sur cette identité impose d'embarquer Instrument Serif pour les titres et DM Sans pour le corps, en plus de l'éventuel mono. Cela augmente la taille du fichier. La cible reste sous 3 Mo. Le choix des graisses embarquées et leur poids exact se tranchent en phase plan de la mise à jour du rapport PDF.
- Certaines sections du PDF peuvent passer en fond sombre nuit pour le rythme, à condition de garder les mêmes accents et la même typographie. Ce choix est tranché au plan.

## Références

- `CLAUDE.md` : conventions bilingue FR par défaut, pas d'em dash, pas d'emoji, stack imposée Chart.js web et Plotters / Typst PDF.
- **`https://acceptance.lunatech.com`** : référence vivante de l'UX. Source de vérité des jetons de couleur, de la typographie de marque, des composants (boutons, eyebrows, barre supérieure, pied de page) et du logo. En cas d'écart, le site tranche et ce document est mis à jour. Site derrière authentification HTTP basic, identifiants hors dépôt.
- `.claude/agents/ux-designer.md` : agent qui audite et aligne l'UI sur cette identité et sur le site, à invoquer pour toute passe UI.
- `static/img/lunatech-logo.svg` : logo officiel à wordmark blanc, pour fonds sombres (couverture PDF).
- `static/img/lunatech-logo-ink.svg` : variante à wordmark encre, pour fonds clairs (barre supérieure web).
- `templates/report/sections/cover.typ` : placement du logo sur la couverture du PDF via le chemin virtuel `/assets/lunatech-logo.svg`.
- `templates/report/theme.typ` : jetons couleur et échelle typographique appliquant ce design system au PDF.
- `static/css/styles.css` : application web de cette identité (palette, polices Space Grotesk et JetBrains Mono, composants).
- `specs/00-foundations/ARCHITECTURE.md` : structure `static/`, frontend léger, surfaces produit.
- `specs/00-foundations/SCORING.md` : 6 piliers Cisco, score sur 100, niveaux AI-CAM, gap de perception, éléments visualisés.
- `specs/04-assets-statiques/spec.md` : application web de cette identité.
- `specs/01-pdf-report/spec.md` : application PDF de cette identité.
