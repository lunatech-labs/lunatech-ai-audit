# Design system : Editorial sombre et or

## Statut

Source de vérité unique de l'identité visuelle de Lunatech AI Audit. Ce document fait foi pour toutes les surfaces produit : pages web et rapport PDF. Toute spec touchant au rendu (assets statiques, rapport PDF, futures pages) doit s'y référer plutôt que redéfinir des couleurs ou des polices en local. Les jetons ci dessous sont la référence validée. Leurs valeurs exactes restent ajustables en phase plan, mais la direction visuelle, elle, est figée.

## Contexte et intention

Lunatech offre cet audit à ses clients. Le rendu doit refléter un positionnement haut de gamme : un partenaire AI sérieux, pas un quiz en ligne. La direction retenue est "Editorial sombre et or", un thème luxe.

Principes directeurs :

- Fond encre profond, presque noir, qui donne une impression premium et met le contenu en valeur.
- Typographie serif à fort contraste pour les titres, comme une revue éditoriale soignée.
- Accents or pour les filets, les détails et certains éléments d'action sur fond sombre.
- Beaucoup de respiration, du whitespace généreux, des filets fins plutôt que des bordures épaisses.
- Sobriété assumée. Pas de surcharge, pas de dégradés tape à l'oeil, pas d'ombres lourdes.

L'objectif est qu'un dirigeant qui découvre l'outil, puis ouvre le PDF, perçoive une seule et même identité cohérente du début à la fin.

## Palette

Les valeurs sont des références. Les usages priment sur les hex exacts.

| Jeton | Hex | Usage |
|---|---|---|
| Encre (fond principal) | #0E0F13 | Fond des pages web, fond de couverture et de sections sombres du PDF. |
| Surface sombre | #14151A | Cartes, panneaux et blocs posés sur le fond encre. |
| Or | #C9A961 | Accent premium : filets fins, détails de titres, boutons et bordures sur fond sombre. Usage maîtrisé, jamais en aplats larges. |
| Bleu Lunatech | #0B5FFF | Accent interactif : liens, états de focus, éléments cliquables qui doivent se distinguer de l'or décoratif. |
| Jaune Lunatech | #FFD43B | Accent secondaire, usage parcimonieux : mise en avant ponctuelle, jamais comme couleur dominante. |
| Ivoire | #FAFAF7 | Fond clair quand une surface claire est nécessaire (zones de lecture longue, pages claires du PDF si retenu). |
| Texte clair sur sombre | #F4F4EF | Couleur de texte principale sur fond encre. |
| Gris légende | ton clair désaturé dérivé de l'ivoire | Légendes, mentions secondaires, métadonnées discrètes. |

Règles d'emploi :

- L'or est un accent, pas une couleur de fond. On l'utilise pour des filets, des bordures et des détails, pas pour remplir de grandes zones.
- On distingue l'or (décoratif, premium) du bleu (interactif). Un élément cliquable se signale par le bleu ou un état clair, pas seulement par l'or, pour ne pas confondre décor et action.
- Le jaune Lunatech reste rare. Il sert à attirer l'oeil sur un point précis, pas à habiller une section entière.

## Typographie

Deux familles, un contraste fort entre les deux.

- **Titres** : une police serif display à fort contraste, libre de droits (licence OFL ou équivalent). Candidates proposées : Cormorant ou Playfair Display. Le choix final et le poids retenu sont tranchés en phase plan. Cette police porte les titres de page, les grands chiffres mis en scène et les intertitres importants.
- **Corps** : Inter, déjà embarqué dans le projet. Porte le texte courant, les listes, les libellés d'interface, les légendes.

Échelle indicative (à affiner au plan, exprimée en intentions pas en pixels figés) :

- Titre de page : très grand, serif, contraste marqué.
- Section : grand, serif.
- Sous section : moyen, serif ou Inter selon densité.
- Corps : Inter, taille de lecture confortable.
- Légende et mention : Inter, plus petit, en gris légende.

Principes :

- Le contraste typographique entre serif display et Inter est volontaire et structurant. Il porte une grande partie de l'effet premium.
- Interlignage généreux sur le corps de texte pour la respiration.
- Pas d'em dash dans les contenus rendus. Pas d'emoji.

## Principes de mise en page

- **Respiration** : marges et espacements généreux. Le whitespace est un élément de design à part entière, pas du vide à combler.
- **Filets or fins** : on sépare et on structure avec des filets fins en or plutôt que des bordures épaisses ou des boîtes lourdes.
- **Contraste typographique** : titres serif à fort contraste posés sur du corps Inter sobre.
- **Hiérarchie claire** : une seule idée mise en avant par zone. On guide l'oeil, on ne le sature pas.
- **Sobriété** : peu d'effets, peu de couleurs simultanées, pas de surcharge décorative.

## Composants clés

Description en intention, pas en implémentation.

- **Barre supérieure** : sur fond encre, sobre, marque Lunatech, filet or fin en séparation. Discrète, elle ne vole pas la vedette au contenu.
- **Hero (page d'accueil)** : grand titre serif sur fond encre, beaucoup de respiration autour, un accent or sous forme de filet ou de détail, un appel à l'action clair en bleu interactif.
- **Boutons** : action principale lisible et contrastée. Sur fond sombre, un bouton peut s'appuyer sur l'or pour la bordure ou le détail, mais l'état interactif et le focus se signalent en bleu.
- **Cartes et panneaux** : surfaces sombres posées sur l'encre, séparées par des filets or fins, intérieur aéré.
- **Jauge de score** : visualisation premium et sobre du score sur 100, cohérente entre web et PDF. L'or marque la valeur atteinte, le reste reste discret sur le fond sombre.
- **Radar des 6 piliers** : tracé lisible sur fond sombre, axes et libellés en texte clair, surface du profil en accent maîtrisé. Cohérent avec la jauge.
- **Badges (niveau de maturité, percentile, drapeau de gap)** : éléments compacts, lisibles, couleur d'accent choisie selon le sens (or pour le premium neutre, bleu pour l'interactif, jaune pour l'alerte ponctuelle).

## Accessibilité

- Le texte clair (#F4F4EF) sur fond encre (#0E0F13) doit offrir un contraste suffisant pour la lecture courante. À valider au plan contre les seuils WCAG AA.
- Le gris légende sert uniquement à du texte secondaire de petite importance, jamais à de l'information critique, car son contraste est plus faible.
- L'or sur fond sombre convient aux filets et aux détails. Pour du texte porteur d'information, vérifier le contraste avant emploi, sinon préférer le texte clair.
- L'information ne doit jamais reposer sur la seule couleur. Un drapeau de gap, par exemple, s'accompagne d'un libellé texte.
- Les états de focus interactifs sont visibles et signalés en bleu Lunatech.

## Application différenciée web et PDF

Même identité, deux supports, quelques ajustements assumés.

- **Web** : fond encre par défaut, rendu interactif, états de focus, responsive du mobile au desktop. La couleur de marque reste pilotable côté serveur via la variable de marque existante, l'habillage s'appuie sur cette variable plutôt que sur des couleurs codées en dur quand c'est pertinent.
- **PDF** : même palette encre et or, mêmes principes de respiration et de filets, mêmes titres serif. Le PDF n'embarque aujourd'hui qu'Inter. Aligner le PDF sur cette identité impose d'embarquer une police serif display supplémentaire, ce qui augmente la taille du fichier. La cible reste sous 3 Mo. La décision d'embarquer la police serif et son poids exact se tranche en phase plan de la V1.1 du rapport PDF.
- Certaines pages du PDF peuvent passer sur fond clair (ivoire) pour la lecture longue, à condition de garder les mêmes accents et la même typographie. Ce choix est tranché au plan.

## Références

- `CLAUDE.md` : conventions bilingue FR par défaut, pas d'em dash, pas d'emoji.
- `specs/00-foundations/ARCHITECTURE.md` : structure `static/`, frontend léger, surfaces produit.
- `specs/00-foundations/SCORING.md` : 6 piliers Cisco, score sur 100, niveaux AI-CAM, gap de perception, éléments visualisés (jauge, radar, badges).
- `specs/04-assets-statiques/spec.md` : application web de cette identité.
- `specs/01-pdf-report/spec.md` : application PDF de cette identité, voir la section d'alignement V1.1.
