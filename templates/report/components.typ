// components.typ
// Composants reutilisables du rapport PDF, "Editorial ivoire et bordeaux" :
// en-tete, pied de page, jauge de score et bandeau d'audit partiel, habilles pour
// le fond papier clair (filets bordeaux fins, texte encre). Importe le theme pour
// les couleurs et les tailles. Tous les textes utilisateur sont localises (passes
// par data.strings depuis les sections), sans em dash ni emoji.

#import "/theme.typ": *

// En-tete de page : titre du document a gauche, nom de la societe a droite,
// separes par un filet bordeaux fin. Le titre est localise (passe par report.typ
// depuis data.strings). A passer a `set page(header: ...)`.
#let header(title, company-name) = {
  block(
    width: 100%,
    stroke: (bottom: 0.5pt + bordeaux),
    inset: (bottom: 4pt),
    grid(
      columns: (1fr, auto),
      align: (left, right),
      caption-text(title),
      caption-text(company-name),
    ),
  )
}

// Pied de page : mention legale Lunatech centree sur filet bordeaux fin, et
// reference d'audit LUNA (spec 03, AC 26) en zone gauche. La reference par defaut
// est vide pour rester retro-compatible avec les appels qui ne la passent pas.
// Sans em dash (regle Lunatech). A passer a `set page(footer: ...)`.
#let footer(mention, reference: "") = {
  block(
    width: 100%,
    stroke: (top: 0.5pt + bordeaux),
    inset: (top: 4pt),
    grid(
      columns: (1fr, auto, 1fr),
      align: (left, center, right),
      caption-text(reference),
      caption-text(mention),
      [],
    ),
  )
}

// Jauge de score sur 100, sobre sur fond clair (DESIGN_SYSTEM.md) : piste de fond
// en papier contraste, portion atteinte en bordeaux, valeur numerique en serif.
// Fonctionne pour tout score de 0 a 100. `color` reste parametrable ; defaut
// bordeaux.
#let score-gauge(score, color: bordeaux) = {
  // On borne la valeur dans [0, 100] pour rester robuste aux entrees.
  let value = calc.max(0, calc.min(100, score))
  let ratio = value / 100

  grid(
    columns: (1fr, auto),
    column-gutter: 12pt,
    align: (horizon, horizon),
    // Piste de fond papier contraste avec la portion remplie en bordeaux.
    box(
      width: 100%,
      height: 14pt,
      fill: paper-pale,
      stroke: 0.5pt + hairline,
      radius: 7pt,
      box(
        width: ratio * 100%,
        height: 14pt,
        fill: color,
        radius: 7pt,
      ),
    ),
    // Valeur numerique sur 100, serif bordeaux.
    text(
      font: serif-family,
      size: size-h2,
      fill: color,
      [#value / 100],
    ),
  )
}

// Bandeau visible signalant un audit partiel, lisible sur fond clair : fond papier
// contraste, filet gauche bordeaux, texte encre. Le libelle texte porte
// l'information, jamais la seule couleur. `title` (amorce en gras) et `body`
// (invitation) sont localises (data.strings.report.partial). Sans em dash ni emoji.
#let partial-banner(title, body) = {
  block(
    width: 100%,
    fill: paper-pale,
    stroke: (left: 3pt + bordeaux),
    radius: 4pt,
    inset: (x: 12pt, y: 10pt),
    above: 8pt,
    below: 8pt,
    {
      text(
        font: font-family,
        size: size-body,
        weight: "semibold",
        fill: ink,
        title,
      )
      h(6pt)
      text(
        font: font-family,
        size: size-body,
        fill: ink,
        body,
      )
    },
  )
}
