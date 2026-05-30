# Plan V1.1 : alignement du rapport PDF sur le theme luxe "Editorial sombre et or"

**Spec** : `specs/01-pdf-report/spec.md` section "Evolution V1.1 : alignement theme luxe"
**Source de verite visuelle** : `specs/00-foundations/DESIGN_SYSTEM.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Intention

La V1 du rapport PDF est livree et fonctionnelle : 7 sections, Inter en police unique, couleurs de marque pilotables, jauge et graphiques SVG sur fond blanc. Cette V1.1 ne refait pas le contenu. Elle accorde uniquement l'habillage du PDF au design system "Editorial sombre et or", deja figeu pour le web, afin qu'un dirigeant percoive une seule identite continue entre la page web et le PDF qu'il garde et partage.

Le perimetre est strictement l'habillage :

- fond de page encre, texte clair, filets et details or, titres en serif display ;
- embarquement d'une police serif (Playfair Display) en plus d'Inter ;
- variante de couleurs de graphiques lisible sur fond sombre.

La logique du World, de `pdf::build`, du modele de donnees JSON injecte et du decoupage en 7 sections reste inchangee. Seuls les polices embarquees, les templates Typst et `charts.rs` evoluent.

## Decision 1 : fond sombre encre, retenu

On retient le fond encre pour le PDF, conformement au design system qui designe explicitement l'encre #0E0F13 comme "fond de couverture et de sections sombres du PDF" et qui pose comme intention une identite coherente web et PDF.

| Option | Avantages | Inconvenients | Verdict |
|---|---|---|---|
| Fond encre (retenu) | Coherence directe avec le web, effet premium editorial, filets or mis en valeur, fidele au design system | Forte consommation d'encre a l'impression sur papier, contraste a valider WCAG | Retenu |
| Fond clair ivoire #FAFAF7 | Economique a imprimer, lecture longue confortable | S'eloigne du rendu web sombre, perd l'effet premium immediat a l'ouverture | Reporte en variante optionnelle |

Compromis assume et documente : un PDF a fond encre plein consomme beaucoup d'encre si l'utilisateur l'imprime. Le livrable est d'abord pense pour un partage ecran (email, COMEX, lecture sur poste), ou le fond sombre sert l'effet premium. Pour ne pas fermer la porte a l'usage impression, le theme expose un drapeau de mode clair (voir Decision 3) qui bascule sur la variante ivoire #FAFAF7 avec memes accents or et memes titres serif. La variante claire n'est pas activee en V1.1 par defaut, elle est preparee dans le theme pour un arbitrage ulterieur a l'usage, sans nouvelle refonte.

Contrainte d'accessibilite a verifier en phase tests : texte clair #F4F4EF sur encre #0E0F13 doit franchir le seuil WCAG AA pour le corps. Le gris legende reste reserve aux mentions secondaires. L'or n'est jamais utilise comme couleur de texte porteur d'information, seulement filets, details et grands chiffres de mise en scene ou son contraste a ete verifie.

## Decision 2 : embarquement de la police serif Playfair Display 600 et 700

Les deux TTF sont deja deposes sous `assets/fonts/PlayfairDisplay-SemiBold.ttf` (poids 600) et `assets/fonts/PlayfairDisplay-Bold.ttf` (poids 700), licence OFL (voir `assets/fonts/OFL.txt`). On les ajoute a la table `EMBEDDED` de `src/report/fonts.rs` pour que le `FontBook` du World les expose a Typst.

Justification du choix Playfair Display plutot qu'une autre serif :

- le design system propose Cormorant ou Playfair Display ; Playfair Display offre un contraste editorial fort et une excellente lisibilite aux grandes tailles de titre, ce qui sert les grands chiffres mis en scene (score sur 100) ;
- licence OFL, deja presente dans le projet, pas de nouvelle dependance ni de telechargement reseau ;
- deux poids suffisent (600 pour les sous-titres serif, 700 pour les titres de page et grands chiffres), on evite la sur-embarquement.

Impact taille : les deux TTF pesent environ 107 Ko bruts (53 700 + 53 772 octets). Embarques bruts dans le binaire, ils s'ajoutent aux 267 Ko des 4 Inter, soit environ 374 Ko de polices dans le binaire. Dans le PDF final, Typst sous-ensemble les glyphes reellement utilises, donc l'empreinte des serif dans le fichier reste de l'ordre de quelques Ko a quelques dizaines de Ko. Le PDF reste tres largement sous la cible de 3 Mo.

Le test existant `total_embarque_sous_deux_mega_octets` (seuil 2 Mo) reste vrai (374 Ko << 2 Mo), on le conserve. Les tests qui figent le nombre de faces et la famille (voir Decision 4 cote tests) doivent etre mis a jour.

Familles : "Playfair Display" pour les titres et grands chiffres, "Inter" conserve pour le corps, les listes, les libellis et les legendes.

## Decision 3 : jetons et helpers dans theme.typ

`templates/report/theme.typ` recoit les nouveaux jetons couleur du design system, en variables Typst, en remplacant la palette claire actuelle (`lunatech-ink` clair, `lunatech-light`, `lunatech-muted`) par une palette sombre. La couleur de marque pilotable (`data.branding.primary_color`, passee en `brand`) est conservee pour les elements interactifs ou pilotables, mais l'habillage structurel s'appuie sur les jetons du design system.

Nouveaux jetons (valeurs de reference du design system) :

```
#let ink      = rgb("#0E0F13")  // fond principal encre
#let surface  = rgb("#14151A")  // cartes et panneaux poses sur l'encre
#let gold      = rgb("#C9A961")  // accent or : filets, details, grands chiffres
#let blue      = rgb("#0B5FFF")  // accent interactif : liens, focus
#let yellow    = rgb("#FFD43B")  // alerte ponctuelle, usage rare
#let ivory      = rgb("#FAFAF7")  // fond clair de la variante optionnelle
#let text-light = rgb("#F4F4EF")  // texte principal sur fond encre
#let text-muted = rgb("#A9ABA3")  // gris legende, clair desature, mentions
```

Familles et echelle :

```
#let serif-family = "Playfair Display"  // titres et grands chiffres
#let font-family   = "Inter"              // corps, conserve
```

Helpers a faire evoluer (memes signatures, habillage change) :

- `section-title` : passe en `serif-family`, poids 700, fill `text-light`, suivi d'un filet or fin (`line(length: 100%, stroke: 0.5pt + gold)`) pour la respiration editoriale. Le parametre `color` est conserve mais sa valeur par defaut devient `text-light` ; l'accent or porte le filet, pas le texte.
- `subsection-title` : `serif-family` poids 600, fill `text-light`.
- `caption-text` : Inter, fill `text-muted` (gris legende), inchange en intention.
- `pill` : sur fond sombre, fond `surface`, bordure fine or, texte `text-light` ou couleur d'accent selon le sens (or premium neutre, bleu interactif, jaune alerte). On abandonne le `color.lighten(80%)` qui supposait un fond clair.
- nouveau helper `rule-gold()` : un filet or fin reutilisable (separateurs de section, sous le header).

Pose du fond de page : c'est dans `templates/report/report.typ` que se pose le fond et la couleur de texte par defaut, pas dans le theme (le theme ne porte que les jetons et helpers). Dans `report.typ` :

```
#set page(paper: "a4", margin: (...), fill: ink, header: ..., footer: ...)
#set text(font: "Inter", size: size-body, fill: text-light, lang: "fr")
```

Le `set page(fill: ink)` est l'ajout central : la V1 n'avait aucun fill de page. La couleur de texte par defaut bascule de `lunatech-ink` (sombre) vers `text-light` (clair). Un drapeau `#let light-mode = false` en tete de theme permet de basculer fond et texte vers ivoire / encre pour la variante impression, sans dupliquer les helpers.

## Decision 4 : graphiques lisibles sur fond sombre dans charts.rs

Probleme : les SVG radar et barres sont aujourd'hui dessines avec un fond blanc (`area.fill(&WHITE)`), une grille gris moyen `RGBColor(150,150,150)` et un texte gris fonce `RGBColor(60,60,60)`. Poses sur une page encre, le fond blanc ferait une dalle blanche disgracieuse et le texte fonce serait illisible.

Approche retenue : ajouter un constructeur `ChartTheme::dark()` (ou un champ `background` plus un constructeur sombre) qui fournit des couleurs alignees sur le design system, en gardant la marque pilotable.

| Element du graphique | Couleur V1 (fond clair) | Couleur V1.1 (fond sombre) |
|---|---|---|
| Fond du SVG | blanc opaque | transparent ou encre #0E0F13 |
| Grille et axes | gris moyen | clair discret, rgba clair faible opacite |
| Texte des libelles | gris fonce | texte clair #F4F4EF |
| Profil radar (remplissage et contour) | primaire de marque | or #C9A961 |
| Barre client | primaire de marque | or #C9A961 ou bleu pilotable |
| Barre mediane | secondaire de marque | gris clair desature (mediane neutre, lisible) |

Points de conception :

- Ajouter un champ `background` au struct `ChartTheme` (aujourd'hui `primary`, `secondary`, `grid`, `text`) afin que le fond ne soit plus code en dur a `WHITE` dans `radar_svg` et `comparison_bars_svg`. On remplace les deux `area.fill(&WHITE)` par `area.fill(&theme.background)`. Pour un fond reellement transparent on peut omettre le fill ; le plus simple et le plus deterministe est de remplir avec l'encre pour eviter les surprises de compositing Typst sur le SVG embarque.
- `ChartTheme::dark()` construit les couleurs adaptees au fond sombre. Comme `from_config` reste utile pour la marque pilotable, on conserve les deux : `from_config` lit primaire et secondaire de la config, `dark()` impose la palette du design system pour le rendu sombre. Une variante `dark_from_config(config)` peut garder la primaire pilotable pour la barre client tout en forcant grille, texte et fond sombres ; a trancher au moment du code selon le besoin de pilotabilite. Recommandation : `dark()` pur pour la coherence visuelle, la pilotabilite de marque restant exposee mais non requise par defaut.
- Les constantes `GRID_COLOR` et `TEXT_COLOR` neutres restent pour le mode clair (variante ivoire) et pour la retrocompatibilite des tests. On ajoute des constantes sombres dediees (par exemple `GRID_COLOR_DARK`, `TEXT_COLOR_DARK`, `INK_BACKGROUND`, `GOLD`).
- La mediane en gris clair desature plutot qu'en jaune evite la confusion avec l'alerte et reste lisible sur encre tout en restant neutre face au profil or.

Impact sur les tests charts existants : les tests qui figent les couleurs attendues (`radar_svg_utilise_couleur_primaire` attend `#0B5FFF`, `comparison_bars_svg_utilise_couleurs_du_theme` attend `#0B5FFF` et `#FFD43B`, `comparison_bars_svg_avec_mediane_differe_de_sans` attend `#FFD43B`) sont ecrits autour du theme bleu/jaune. Ils restent valides tant qu'ils construisent un `theme()` bleu/jaune en local. Il faut ajouter des tests dedies au theme sombre : presence de l'or `#C9A961`, presence du texte clair `#F4F4EF`, fond encre, absence de blanc opaque dans la sortie sombre, et determinisme du rendu sombre. La fonction de dessin reste pure et deterministe.

## Decision 5 : revue de l'habillage des composants et des 7 sections

Aucune refonte de contenu. On revoit uniquement la lisibilite sur fond sombre, les filets or, les titres serif, la jauge or et les badges.

`templates/report/components.typ` :

- `header` : filet or fin en separation (au lieu de `lunatech-light`), texte en `text-muted`, sobre.
- `footer` : filet or fin en separation, mention en `text-muted` centree.
- `score-gauge` : piste de fond en `surface` (au lieu de `lunatech-light` clair), portion remplie en or `gold` (la valeur atteinte marquee en or, le reste discret sur fond sombre, fidele au design system), valeur numerique en serif `gold` ou `text-light`. Le parametre `color` est conserve mais sa valeur par defaut devient `gold`.
- `partial-banner` : bandeau lisible sur fond sombre, fond `surface`, filet gauche or ou jaune (l'alerte ponctuelle peut utiliser le jaune avec parcimonie), texte `text-light`. On garde le libelle texte (l'information ne repose jamais sur la seule couleur).

Les 7 sections (revue d'habillage uniquement, pas de changement de structure ni de champs JSON) :

| Section | Ajustements |
|---|---|
| `cover.typ` | Titre `Audit AI-Readiness` en serif 700 sur encre, nom de societe en serif 600, filet or de respiration, blocs d'identification en `text-light` et labels en `text-muted`. Logo Lunatech : verifier qu'il rend sur fond sombre (variante claire du logo si besoin, meme chemin virtuel `/assets/lunatech-logo.svg`). |
| `summary.typ` | Grand chiffre du score en serif `gold`, encarts `message` sur fond `surface` avec filet or, libelles d'encart en accent (or premium, gris pour l'ecart), texte clair. |
| `score.typ` | Titres serif, jauge or (via le composant), `pill` du gap sur fond surface avec accent selon la zone. Le signe et la valeur du gap restent un libelle texte. |
| `dimensions.typ` | Titres serif, radar et barres en variante sombre (Decision 4), alt-text en `caption-text` `text-muted`, paragraphes par dimension en `text-light`, score en serif `gold`. |
| `usecase.typ` | Encart absence en `surface` + filet or, jauge de faisabilite or, puces de conditions avec bullet or, texte clair. |
| `action_plan.typ` | Titre `Plan d'action 30 - 60 - 90 jours` en serif (deja sans em dash), badges d'effort en `pill` sur surface, titres d'action en serif 600 ou Inter semibold selon densite, accompagnement en `caption-text`. |
| `methodology.typ` | Titre serif, references en `text-light`, liens en bleu interactif `blue` (distinction or decoratif vs bleu cliquable), url en `caption-text`. |

## Architecture

Aucun nouveau module Rust. Les fichiers touches :

```
src/
└── report/
    ├── fonts.rs    (modifie : +2 faces Playfair Display dans EMBEDDED, tests maj)
    └── charts.rs   (modifie : ChartTheme +background, ChartTheme::dark(), fond non code en dur, tests sombres)

templates/report/
├── theme.typ        (modifie : jetons sombres, serif-family, helpers serif, filets or, light-mode)
├── report.typ        (modifie : set page fill ink, set text fill text-light, font Inter conserve)
├── components.typ    (modifie : header/footer filets or, jauge or, banner sur sombre)
└── sections/
    ├── cover.typ        (modifie : habillage)
    ├── summary.typ      (modifie : habillage)
    ├── score.typ        (modifie : habillage)
    ├── dimensions.typ  (modifie : habillage + charts sombres)
    ├── usecase.typ      (modifie : habillage)
    ├── action_plan.typ  (modifie : habillage)
    └── methodology.typ  (modifie : habillage)

assets/fonts/
├── PlayfairDisplay-SemiBold.ttf  (existant, a embarquer)
└── PlayfairDisplay-Bold.ttf      (existant, a embarquer)
```

Le World (`with_virtual_source`, `with_report_templates`) et `report::pdf::build` ne changent pas de logique : ils consomment la liste `EMBEDDED` via `embedded_fonts()` et les memes chemins virtuels de templates.

## Modele de donnees

Aucun changement de schema, aucune migration SQL, aucun changement du JSON injecte dans `sys.inputs`. Les structs Rust impactees :

```rust
// src/report/charts.rs : un champ ajoute
pub struct ChartTheme {
    pub primary: RGBColor,
    pub secondary: RGBColor,
    pub grid: RGBColor,
    pub text: RGBColor,
    pub background: RGBColor, // nouveau : remplace le WHITE code en dur
}

// nouveau constructeur, sans toucher from_config
impl ChartTheme {
    pub fn dark() -> ChartTheme { /* palette design system : or, grille claire, texte clair, fond encre */ }
}
```

## API surface

Aucune route HTTP modifiee. `/audit/:id/report.pdf` inchangee. Surface publique Rust : ajout de `ChartTheme::dark()` et du champ `background` (doc-comment `///` requis sur chaque pub item, conventions du projet).

## Dependances nouvelles

Aucune. Playfair Display est un asset deja present, pas un crate. Pas de nouveau crate Cargo.

## Flux principal

Inchange en logique, seul l'habillage du rendu change.

```
GET /audit/:id/report.pdf
  -> handler
  -> charge audit + scores + benchmark
  -> charts::radar_svg / comparison_bars_svg avec ChartTheme::dark()  (SVG sombres)
  -> serialise data JSON (inchange)
  -> pdf::build
       World expose EMBEDDED (4 Inter + 2 Playfair Display)  <- change
       compile report.typ (set page fill ink, texte clair)    <- change
       sections rendues en habillage sombre                    <- change
  -> octets PDF
  -> Content-Disposition audit-ai-<siren>-<YYYYMMDD>.pdf  (inchange)
```

## Erreurs

Aucune nouvelle variante d'`AppError`. On reutilise `AppError::Pdf` (police illisible, deja en place dans `load_fonts`) et `AppError::Chart` (couleur ou rendu SVG). Le chemin sans panic est conserve dans `load_fonts` ; le seul panic tolere reste l'init au demarrage via `embedded_fonts()` avec message FR clair, conforme aux conventions.

## Stratégie de tests

- **Unit fonts** (`fonts.rs`) : mettre a jour les tests qui figent l'etat de la table. `load_fonts_renvoie_exactement_quatre_fontes` devient 6. `les_quatre_graisses_sont_distinctes` devient une verification des graisses Inter plus les deux poids Playfair (600, 700). `chaque_fonte_appartient_a_la_famille_inter` est scindee : les faces Inter valent "Inter", les faces serif valent "Playfair Display". Ajouter un test qui verifie la presence d'au moins une face "Playfair Display". `total_embarque_sous_deux_mega_octets` reste vert (374 Ko). `aucune_fonte_italique_embarquee` reste valable (on embarque des droites).
- **Unit charts** (`charts.rs`) : conserver les tests du theme bleu/jaune (theme local). Ajouter, pour `ChartTheme::dark()` : presence de l'or `#C9A961` dans radar et barres, presence du texte clair `#F4F4EF`, presence du fond encre, absence de blanc opaque `#FFFFFF` dans la sortie sombre, determinisme octet pour octet, et non panic sur cas limites (zeros, centaines, mediane absente).
- **Integration PDF** : recompiler le PDF complet a partir d'un audit complet de test, verifier le nombre de pages (8 a 12 maintenu), la taille (< 3 Mo), l'ouverture sans erreur, la presence des metadonnees, et que la police Playfair Display est bien sous-ensemble dans le fichier (presence de la famille dans les ressources du PDF). Verifier l'absence d'em dash dans le rendu texte.
- **Visuel manuel** : generer un sample PDF, controler a l'oeil la lisibilite du texte clair sur encre, des graphiques sombres (grille discrete, profil or, mediane grise), des filets or et des titres serif. Valider le contraste texte clair sur encre contre WCAG AA.
- **Non-regression** : determinisme global maintenu (ident Auto, timestamp None) ; deux compilations successives produisent un PDF identique. Le test de determinisme PDF existant doit rester vert apres re-baseline si la baseline est figee.

## Migration et compatibilite

- Pas de migration SQL, pas de changement de donnees, pas de changement de route ni de contrat JSON.
- Impact code : `charts.rs` gagne un champ public `background` ; tout site de construction d'un `ChartTheme` (notamment dans le handler du rapport et les tests) doit fournir ce champ. C'est le seul point de rupture de compilation a traiter.
- La V1 (`plan.md`) n'est pas modifiee, ce plan vit a cote.
- Determinisme et budget < 3 Mo preserves. 8 a 12 pages maintenues, l'habillage ne change pas la pagination de maniere significative ; a verifier en integration.

## Decoupage en taches propose (pour /tasks)

1. Embarquer Playfair Display 600 et 700 dans `EMBEDDED` de `fonts.rs`, mettre a jour les tests fonts (nombre de faces, familles, presence serif).
2. Ajouter le champ `background` et le constructeur `ChartTheme::dark()` dans `charts.rs`, remplacer les `area.fill(&WHITE)` par `theme.background`, ajouter les constantes sombres et les tests charts sombres.
3. Introduire les jetons sombres et la famille serif dans `theme.typ`, faire evoluer les helpers (`section-title`, `subsection-title`, `caption-text`, `pill`, nouveau `rule-gold`, drapeau `light-mode`).
4. Poser le fond de page encre et le texte clair par defaut dans `report.typ`.
5. Accorder `components.typ` (header, footer, jauge or, banner) au fond sombre.
6. Accorder les 7 sections (habillage : titres serif, filets or, textes clairs, charts sombres dans `dimensions.typ`).
7. Brancher `ChartTheme::dark()` dans le handler du rapport et corriger les sites de construction du theme.
8. Integration : recompiler un PDF complet, valider page count, taille, metadonnees, sous-ensemble serif, sample visuel, contraste WCAG.

## Estimation

- Taille : environ 30 a 50 lignes de Rust modifiees ou ajoutees (fonts.rs et charts.rs, hors tests), environ 60 a 80 lignes de tests Rust mis a jour ou ajoutes, environ 150 a 200 lignes de Typst remaniees sur theme, report, components et les 7 sections.
- Effort : environ 6 a 9 heures cumulees, dont une part notable sur le reglage visuel fin (filets, contraste, charts sombres) et la validation WCAG.
- Nombre de taches estimees : environ 8.

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code sur cette V1.1.
