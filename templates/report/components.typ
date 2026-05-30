// components.typ
// Composants reutilisables du rapport PDF, V1.1 "Editorial sombre et or" :
// en-tete, pied de page, jauge de score et bandeau d'audit partiel, habilles
// pour le fond encre (filets or fins, texte clair). Importe le theme pour les
// couleurs et les tailles. Tous les textes utilisateur sont en francais, sans
// em dash ni emoji.

#import "/theme.typ": *

// En-tete de page : titre du document a gauche, nom de la societe a droite,
// separes par un filet or fin. A passer a `set page(header: ...)`.
#let header(company-name) = {
  block(
    width: 100%,
    stroke: (bottom: 0.5pt + gold),
    inset: (bottom: 4pt),
    grid(
      columns: (1fr, auto),
      align: (left, right),
      caption-text("Audit AI-Readiness"),
      caption-text(company-name),
    ),
  )
}

// Pied de page : mention legale Lunatech sur filet or fin, centree. Sans em dash
// (regle Lunatech). A passer a `set page(footer: ...)`.
#let footer(mention) = {
  block(
    width: 100%,
    stroke: (top: 0.5pt + gold),
    inset: (top: 4pt),
    align(center, caption-text(mention)),
  )
}

// Jauge de score sur 100, premium et sobre (DESIGN_SYSTEM.md) : piste de fond en
// surface sombre, portion atteinte en or, valeur numerique en serif. Fonctionne
// pour tout score de 0 a 100. `color` reste parametrable ; defaut sur l'or.
#let score-gauge(score, color: gold) = {
  // On borne la valeur dans [0, 100] pour rester robuste aux entrees.
  let value = calc.max(0, calc.min(100, score))
  let ratio = value / 100

  grid(
    columns: (1fr, auto),
    column-gutter: 12pt,
    align: (horizon, horizon),
    // Piste de fond surface avec la portion remplie en or superposee.
    box(
      width: 100%,
      height: 14pt,
      fill: surface,
      radius: 7pt,
      box(
        width: ratio * 100%,
        height: 14pt,
        fill: color,
        radius: 7pt,
      ),
    ),
    // Valeur numerique sur 100, serif or.
    text(
      font: serif-family,
      size: size-h2,
      weight: "bold",
      fill: color,
      [#value / 100],
    ),
  )
}

// Bandeau visible signalant un audit partiel, lisible sur fond encre : fond
// surface, filet gauche jaune (alerte ponctuelle, usage parcimonieux), texte
// clair. Le libelle texte porte l'information, jamais la seule couleur. Sans em
// dash ni emoji.
#let partial-banner() = {
  block(
    width: 100%,
    fill: surface,
    stroke: (left: 3pt + yellow),
    radius: 4pt,
    inset: (x: 12pt, y: 10pt),
    above: 8pt,
    below: 8pt,
    {
      text(
        font: font-family,
        size: size-body,
        weight: "semibold",
        fill: text-light,
        "Audit partiel.",
      )
      h(6pt)
      text(
        font: font-family,
        size: size-body,
        fill: text-light,
        "Completez votre questionnaire pour debloquer toutes les sections.",
      )
    },
  )
}
