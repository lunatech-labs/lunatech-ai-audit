# Tasks : Refonte du theme vers l'identite ivoire et bordeaux

**Spec** : `specs/08-refonte-theme-ivoire/spec.md`
**Plan** : `specs/08-refonte-theme-ivoire/plan.md`
**Total** : 12 taches, estimees ~8 a 12 heures.

## Legende

- [ ] tache a faire
- [x] tache completee

Ordre global : polices et graphiques d'abord (fondation partagee), puis PDF (tests les plus contraignants), puis web, puis validation.

---

### T-08-01 Deposer les polices Instrument Serif et DM Sans

**Description** : Recuperer depuis Google Fonts (OFL) Instrument Serif Regular et DM Sans en Regular, Medium, SemiBold, Bold. Deposer les TTF dans `assets/fonts/` (embarquement PDF) et les WOFF2 dans `static/fonts/` (web). Completer `assets/fonts/OFL.txt` avec la mention des deux familles. Aucun code Rust ici.
**Fichiers** : `assets/fonts/InstrumentSerif-Regular.ttf`, `assets/fonts/DMSans-Regular.ttf`, `assets/fonts/DMSans-Medium.ttf`, `assets/fonts/DMSans-SemiBold.ttf`, `assets/fonts/DMSans-Bold.ttf`, `static/fonts/*.woff2`, `assets/fonts/OFL.txt`
**Depend de** : aucune
**Critere d'acceptation** : les 5 TTF et les 5 WOFF2 existent dans le depot, non vides, et `OFL.txt` mentionne Instrument Serif et DM Sans. Verifiable par `ls -l` et lecture du fichier de licence.
**Effort estime** : ~30 min

- [ ] Realisee

---

### T-08-02 Embarquer les nouvelles polices dans fonts.rs

**Description** : Remplacer la table `EMBEDDED` de `src/report/fonts.rs` (4 Inter + 2 Playfair) par 1 Instrument Serif (400) + 4 DM Sans (400, 500, 600, 700), via `include_bytes!` sur les TTF de T-08-01. Adapter les tests de comptage et de familles : seuils a 5 faces, familles attendues `"Instrument Serif"` et `"DM Sans"`, graisses DM Sans `[400, 500, 600, 700]` et Instrument Serif `[400]`. Renommer les tests `*_inter_et_playfair` et `au_moins_une_face_playfair_display`.
**Fichiers** : `src/report/fonts.rs`
**Depend de** : T-08-01
**Critere d'acceptation** : `cargo test --lib report::fonts` passe. `embedded_fonts()` renvoie exactement 5 faces, le total reste sous 2 Mo, au moins une face de chaque famille est presente.
**Effort estime** : ~45 min

- [ ] Realisee

---

### T-08-03 Theme clair des graphiques dans charts.rs

**Description** : Ajouter le constructeur `ChartTheme::light_paper()` et les constantes claires (`PAPER_BACKGROUND` #F4EEE4, `BORDEAUX` #7A2436, `GRID_COLOR_PAPER`, `TEXT_COLOR_PAPER` #1E1815, `MEDIAN_COLOR_PAPER` #8C7E73) dans `src/report/charts.rs`. Doc-comment `///` sur le constructeur. Faire muter les tests sombres (`dark_*`, `*_sombre_*`) en tests clairs verifiant la presence du bordeaux et du fond papier, l'encre des libelles, la mediane en gris legende, et le determinisme. Conserver `dark()` derriere `#[allow(dead_code)]`.
**Fichiers** : `src/report/charts.rs`
**Depend de** : aucune
**Critere d'acceptation** : `cargo test --lib report::charts` passe. Le SVG du radar clair contient `#7A2436` et `#F4EEE4`, pas de fond encre opaque, et deux rendus identiques sont egaux octet pour octet.
**Effort estime** : ~45 min

- [ ] Realisee

---

### T-08-04 Table de jetons ivoire et bordeaux dans theme.typ

**Description** : Remplacer dans `templates/report/theme.typ` les jetons sombres par la table du design system (paper, paper-warm, paper-pale, white, bordeaux + deep/light, ink, ink-soft, muted, muted-light, hairline, night, night-soft). Passer `light-mode = true`, `page-fill = paper`, `body-fill = ink`. Mettre `serif-family = "Instrument Serif"` et `font-family = "DM Sans"`. Renommer `rule-gold` en `rule-accent` (filet bordeaux), passer le defaut de `pill` et de `section-title` au bordeaux, retirer les titres en `weight: "bold"` (Instrument Serif n'a que Regular). Adapter dans `src/report/typst_env.rs` les trois tests referencant `gold`/`blue` (`theme_et_components_compilent_via_le_world`, `tous_les_composants_du_theme_compilent`, `score_gauge_compile_aux_bornes_et_hors_bornes`) pour utiliser `bordeaux`, et reecrire le commentaire sur les graisses Inter dans `world_resout_library_book_et_main_sans_panic`.
**Fichiers** : `templates/report/theme.typ`, `src/report/typst_env.rs`
**Depend de** : T-08-02
**Critere d'acceptation** : `cargo test --lib report::typst_env` passe. `theme.typ` ne contient plus les hex sombres (#0E0F13, #C9A961) ni d'em dash, et les composants compilent avec `color: bordeaux`.
**Effort estime** : ~50 min

- [ ] Realisee

---

### T-08-05 Fond papier et texte encre dans report.typ

**Description** : Dans `templates/report/report.typ`, basculer `set page(fill: ...)` sur `page-fill` (papier) et `set text(fill: ...)` sur `body-fill` (encre), au lieu du fond encre actuel. Ne pas changer la logique d'injection `sys.inputs` ni l'ordre des sections.
**Fichiers** : `templates/report/report.typ`
**Depend de** : T-08-04
**Critere d'acceptation** : le rapport compile via le World (`cargo test --lib report::typst_env`) et le fond de page rendu est le papier clair, pas l'encre. Pas d'em dash.
**Effort estime** : ~15 min

- [ ] Realisee

---

### T-08-06 Habillage clair des composants partages

**Description** : Accorder `templates/report/components.typ` au theme clair : header et footer sur filets bordeaux fins, jauge de score en bordeaux sur fond clair, bandeau d'audit partiel lisible sur fond clair. Conserver les signatures des helpers.
**Fichiers** : `templates/report/components.typ`
**Depend de** : T-08-04
**Critere d'acceptation** : `tous_les_composants_du_theme_compilent` passe, la jauge utilise le bordeaux, aucun reste de fond sombre par defaut, pas d'em dash.
**Effort estime** : ~40 min

- [ ] Realisee

---

### T-08-07 Couverture en bloc nuit portant le logo

**Description** : Dans `templates/report/sections/cover.typ`, poser la couverture comme un bloc sombre `night` (#1A1411) portant le logo SVG blanc, le titre et le bloc d'identification en texte clair `paper-warm`, conformement a la Decision 6 du plan. Garder `image("/assets/lunatech-logo.svg")` (chemin inchange), ajuster la largeur si besoin (130 a 150pt).
**Fichiers** : `templates/report/sections/cover.typ`
**Depend de** : T-08-04, T-08-06
**Critere d'acceptation** : `le_logo_est_enregistre_au_chemin_attendu_par_la_couverture` et `le_rapport_complet_integre_le_logo_de_couverture` passent. Le logo blanc est pose sur un fond nuit lisible. Pas d'em dash.
**Effort estime** : ~40 min

- [ ] Realisee

---

### T-08-08 Habillage clair des sections de contenu

**Description** : Accorder au theme clair les sections `summary.typ`, `score.typ`, `usecase.typ`, `action_plan.typ` et `methodology.typ` (liens en bordeaux). Texte encre sur papier, filets et accents bordeaux, gris legende pour les mentions secondaires.
**Fichiers** : `templates/report/sections/summary.typ`, `templates/report/sections/score.typ`, `templates/report/sections/usecase.typ`, `templates/report/sections/action_plan.typ`, `templates/report/sections/methodology.typ`
**Depend de** : T-08-04, T-08-06
**Critere d'acceptation** : `rapport_complet_contient_les_chaines_cles` et `templates_report_sans_em_dash` passent. Aucune couleur sombre par defaut ne subsiste, les liens de methodologie sont en bordeaux.
**Effort estime** : ~50 min

- [ ] Realisee

---

### T-08-09 Section dimensions en habillage clair avec graphiques clairs

**Description** : Accorder `templates/report/sections/dimensions.typ` au theme clair. Les SVG radar et barres y sont injectes : verifier qu'ils s'integrent visuellement sur fond papier (les SVG eux-memes sont produits clairs par T-08-03 une fois le handler branche en T-08-10).
**Fichiers** : `templates/report/sections/dimensions.typ`
**Depend de** : T-08-04, T-08-06
**Critere d'acceptation** : `rapport_complet_contient_les_deux_svg` passe (>= 2 images), la section rend en clair sans fond sombre residuel, pas d'em dash.
**Effort estime** : ~30 min

- [ ] Realisee

---

### T-08-10 Brancher le theme clair des graphiques dans le handler PDF

**Description** : Remplacer dans la construction du rapport (`src/report/data.rs`, ou le handler `src/routes/report.rs` selon le point d'appel reel a verifier) l'appel a `ChartTheme::dark()` par `ChartTheme::light_paper()` pour `radar_svg` et `comparison_bars_svg`.
**Fichiers** : `src/report/data.rs`
**Depend de** : T-08-03
**Critere d'acceptation** : `cargo test --lib` passe et le PDF genere embarque des graphiques sur fond papier avec profil bordeaux. Verifiable par les tests de couleur de charts et la recompilation complete.
**Effort estime** : ~15 min

- [ ] Realisee

---

### T-08-11 Refonte web : styles.css, base.html, Chart.js

**Description** : Dans `static/css/styles.css`, remplacer la palette `:root` sombre par la palette claire (paper, ink, bordeaux et derives), renommer `--gold` en `--bordeaux`, retirer `--blue`/`--yellow`, repli `--brand` au bordeaux, `body` en fond papier texte encre, `@font-face` Instrument Serif + DM Sans pointant vers `static/fonts/`, filets et boutons bordeaux, classe `.section-night` de contrepoint. Dans `templates/base.html`, remplacer la pastille `.logo-dot` et le texte par le SVG officiel dans une topbar a fond sombre. Aligner la palette Chart.js (bordeaux #7A2436, fond papier, axes encre, mediane #8C7E73) sur la table de couleurs.
**Fichiers** : `static/css/styles.css`, `templates/base.html`, le JS d'initialisation Chart.js (dans `static/` ou un template)
**Depend de** : T-08-01
**Critere d'acceptation** : la page d'accueil et la page de resultats rendent en ivoire et bordeaux, le logo officiel apparait sur une topbar sombre, les polices DM Sans et Instrument Serif sont chargees, aucun reste de bleu interactif. Verifiable visuellement via `/audit/demo/result` et la home.
**Effort estime** : ~50 min

- [ ] Realisee

---

### T-08-12 Integration et validation

**Description** : Recompiler un PDF complet et valider : 8 a 12 pages, taille < 3 Mo, ouverture sans erreur, sous-ensembles Instrument Serif et DM Sans presents, aucun em dash dans le rendu. Verifier la non regression de `/audit/demo/result` et de la page de resultats, le SIREN toujours sanitize dans le nom de fichier, le determinisme PDF. Controler le contraste WCAG AA encre sur papier et bordeaux sur papier, et la coherence visuelle web/PDF des graphiques.
**Fichiers** : aucun (validation), correctifs ponctuels si un critere echoue
**Depend de** : T-08-02, T-08-03, T-08-04, T-08-05, T-08-06, T-08-07, T-08-08, T-08-09, T-08-10, T-08-11
**Critere d'acceptation** : `cargo test` complet vert, PDF de demo conforme (pages, taille, polices, pas d'em dash), pages web conformes au design system, contraste WCAG AA verifie.
**Effort estime** : ~40 min

- [ ] Realisee

---

## Suite

Pour demarrer l'implementation, lancer `/implement T-08-01` dans Claude Code.
