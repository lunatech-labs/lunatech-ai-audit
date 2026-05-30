// components.typ
// Composants reutilisables du rapport PDF : en-tete, pied de page, jauge de
// score et bandeau d'audit partiel. Importe le theme pour les couleurs et les
// tailles. Tous les textes utilisateur sont en francais, sans em dash ni emoji.

#import "/theme.typ": *

// En-tete de page : titre du document a gauche, nom de la societe a droite,
// separes par une fine reglure. A passer a `set page(header: ...)`.
#let header(company-name) = {
  block(
    width: 100%,
    stroke: (bottom: 0.5pt + lunatech-light),
    inset: (bottom: 4pt),
    grid(
      columns: (1fr, auto),
      align: (left, right),
      caption-text("Audit AI-Readiness"),
      caption-text(company-name),
    ),
  )
}

// Pied de page : mention legale Lunatech. Sans em dash (regle Lunatech).
// A passer a `set page(footer: ...)`.
#let footer(mention) = {
  block(
    width: 100%,
    stroke: (top: 0.5pt + lunatech-light),
    inset: (top: 4pt),
    align(center, caption-text(mention)),
  )
}

// Jauge de score sur 100 : barre de progression horizontale avec la valeur
// affichee a droite. Fonctionne pour tout score de 0 a 100. `color` suit la
// couleur de marque (data.branding) ; defaut sur la primaire Lunatech.
#let score-gauge(score, color: lunatech-primary) = {
  // On borne la valeur dans [0, 100] pour rester robuste aux entrees.
  let value = calc.max(0, calc.min(100, score))
  let ratio = value / 100

  grid(
    columns: (1fr, auto),
    column-gutter: 12pt,
    align: (horizon, horizon),
    // Piste de fond avec la portion remplie superposee.
    box(
      width: 100%,
      height: 14pt,
      fill: lunatech-light,
      radius: 7pt,
      box(
        width: ratio * 100%,
        height: 14pt,
        fill: color,
        radius: 7pt,
      ),
    ),
    // Valeur numerique sur 100.
    text(
      size: size-h2,
      weight: "bold",
      fill: color,
      [#value / 100],
    ),
  )
}

// Bandeau visible signalant un audit partiel. Fond colore attenue, texte FR
// invitant a completer le questionnaire. Sans em dash ni emoji.
#let partial-banner() = {
  block(
    width: 100%,
    fill: lunatech-secondary.lighten(60%),
    stroke: (left: 3pt + lunatech-secondary.darken(20%)),
    radius: 4pt,
    inset: (x: 12pt, y: 10pt),
    above: 8pt,
    below: 8pt,
    {
      text(
        size: size-body,
        weight: "semibold",
        fill: lunatech-ink,
        "Audit partiel.",
      )
      h(6pt)
      text(
        size: size-body,
        fill: lunatech-ink,
        "Completez votre questionnaire pour debloquer toutes les sections.",
      )
    },
  )
}
