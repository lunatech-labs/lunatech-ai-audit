# Tasks : Assets statiques V1 (styles, radar, favicon)

**Spec** : `specs/04-assets-statiques/spec.md`
**Plan** : `specs/04-assets-statiques/plan.md`
**Total** : 7 tâches, estimées ~4 à 6 heures.

## Légende

- [ ] tâche à faire
- [x] tâche complétée

---

### T-04-01 Fondations CSS (variables, reset, layout)

**Description** : Créer `static/css/styles.css` avec la section `:root` (variables de design : palette neutre, typographie system-ui en pile de polices, rayons, espacements, ombres), un reset léger (`box-sizing: border-box`, base body et typographie, `img`/`canvas` en `max-width: 100%`), et le layout global commun à toutes les pages : `.container`, `.topbar` (avec `.brand`, `.logo-dot`, `.brand-sub`, `.nav-link`), `.footer`. La couleur de marque est consommée via `var(--brand)` avec un repli neutre défini au `:root`, jamais codée en dur. Commentaires en français.
**Fichiers** : `static/css/styles.css`
**Dépend de** : aucune
**Critère d'acceptation** : `cargo run` puis `curl -I http://localhost:PORT/static/css/styles.css` renvoie 200. La topbar et le footer sont mis en forme et alignés sur toutes les pages. Aucune couleur de marque en dur dans le fichier (recherche manuelle), `var(--brand)` utilisé sur les éléments de la topbar.
**Effort estimé** : ~45 min

- [ ] Réalisée

---

### T-04-02 Styles page d'accueil

**Description** : Styler les classes de `home.html` déjà présentes dans le markup : `.hero`, `.badge`, `.lead`, `.audit-start`, `.input-row`, `.hint`, `.how`, `.steps`, `.step-num`, `.trust`, `.cards`, `.card`. Grilles via Flexbox et CSS Grid natifs. Aucune classe inventée, aucun texte ajouté.
**Fichiers** : `static/css/styles.css`
**Dépend de** : T-04-01
**Critère d'acceptation** : Ouvrir `/` : le hero, les étapes, les cartes et la zone de démarrage d'audit sont mis en forme et alignés visuellement, plus aucun HTML brut.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-04-03 Styles page questionnaire

**Description** : Styler les classes de `questionnaire.html` : `.step-page`, `.progress-wrap`, `.progress-bar`, `.progress-label`, `.step-form`, `.form-actions`. La barre de progression respecte la couleur de marque telle que posée par le template (le CSS fournit un repli `var(--brand)` cohérent sans se battre avec l'inline du template).
**Fichiers** : `static/css/styles.css`
**Dépend de** : T-04-01
**Critère d'acceptation** : Ouvrir une étape du questionnaire : la barre de progression, le formulaire et les actions sont mis en forme et lisibles.
**Effort estimé** : ~35 min

- [ ] Réalisée

---

### T-04-04 Styles page résultats

**Description** : Styler les classes de `results.html` : `.results`, `.results-header`, `.kicker`, `.score-big`, `.level`, `.gap`, `.dimensions`, `.dim-list`, `.plan`, `.cta`, `.btn-pdf`, et le conteneur du canvas `#radar`. Borner le canvas avec `max-width: 100%; height: auto;` pour éviter tout débordement. L'échelle visuelle du score reste cohérente avec le `/100`.
**Fichiers** : `static/css/styles.css`
**Dépend de** : T-04-01
**Critère d'acceptation** : Ouvrir une page résultats : le score, la liste des dimensions, le plan 30-60-90 et le bouton PDF sont mis en forme et alignés. Le canvas ne déborde pas horizontalement.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-04-05 Responsive mobile

**Description** : Ajouter en fin de `styles.css` la media query mobile (breakpoint unique autour de 720px) : passage des grilles multi colonnes (`.cards`, `.steps`, `.input-row`) en colonne simple, réduction des paddings, adaptation de la taille de `.score-big`. Le `<meta viewport>` est déjà présent dans `base.html`.
**Fichiers** : `static/css/styles.css`
**Dépend de** : T-04-02, T-04-03, T-04-04
**Critère d'acceptation** : DevTools en largeur 360px sur home, questionnaire et résultats : contenu lisible, aucun défilement horizontal.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-04-06 Script radar.js

**Description** : Créer `static/js/radar.js` en JS vanilla. Au chargement (DOMContentLoaded ou immédiat si déjà prêt) : récupérer le canvas `#radar` (sortie silencieuse si absent), lire `data-scores` (sortie silencieuse si manquant), `JSON.parse` dans un try/catch, valider un tableau de 6 nombres finis bornés 0 à 100, attendre `window.Chart` via un polling borné puis abandonner avec `console.warn` si absent, instancier un Chart de type `radar` avec les 6 libellés FR fixes (Stratégie, Données, Infrastructure, Talents, Gouvernance, Culture), une série unique, échelle radiale `min: 0, max: 100, pas de 20`, couleur de série lue via `getComputedStyle` de `--brand` sur `.topbar` avec repli neutre. Aucune sortie bloquante, aucun em dash, aucun emoji.
**Fichiers** : `static/js/radar.js`
**Dépend de** : aucune
**Critère d'acceptation** : Page résultats : radar à 6 axes dessiné dans `#radar`, axes dans l'ordre des piliers Cisco en français, échelle 0 à 100, valeurs identiques à `.dim-list`. Corrompre/retirer `data-scores` ou le canvas : la page reste utilisable, un `console.warn` apparaît, aucune erreur bloquante.
**Effort estimé** : ~50 min

- [ ] Réalisée

---

### T-04-07 Favicon et déclaration dans base.html

**Description** : Créer `static/favicon.svg` (SVG minimal aux couleurs Lunatech, reprenant la pastille `.logo-dot`) et `static/favicon.ico` (repli 32x32). Ajouter dans le `<head>` de `base.html`, juste après `<title>`, les deux balises `<link rel="icon">` (svg puis ico). C'est la seule modification de markup autorisée par la spec.
**Fichiers** : `static/favicon.svg`, `static/favicon.ico`, `templates/base.html`
**Dépend de** : aucune
**Critère d'acceptation** : `curl -I /static/favicon.svg` et `/static/favicon.ico` renvoient 200. Le favicon s'affiche dans l'onglet sur les trois pages, plus de 404 favicon dans les logs.
**Effort estimé** : ~30 min

- [ ] Réalisée

---

## Suite

Pour démarrer l'implémentation, lancer `/implement T-04-01` dans Claude Code.
