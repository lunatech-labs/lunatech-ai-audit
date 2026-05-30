// sections/summary.typ
// Resume executif (AC 4, une page) : score global sur 100, niveau AI-CAM, et les
// 3 messages cles (force, ecart, action). Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Encart d'un message cle, pose sur fond sombre : panneau surface avec filet or,
// libelle d'accent colore et texte clair.
#let message(label, body, color) = {
  block(
    width: 100%,
    fill: surface,
    stroke: (left: 2pt + gold),
    radius: 4pt,
    inset: (x: 12pt, y: 10pt),
    above: 6pt,
    below: 6pt,
    {
      text(font: font-family, size: size-caption, weight: "bold", fill: color, upper(label))
      v(3pt)
      text(size: size-body, fill: text-light, body)
    },
  )
}

#let summary(data, brand) = {
  section-title("Resume executif")

  // Grand chiffre du score en serif or, niveau AI-CAM a cote.
  grid(
    columns: (auto, 1fr),
    column-gutter: 16pt,
    align: (horizon, horizon),
    text(font: serif-family, size: 40pt, weight: "bold", fill: gold, [#data.score.global / 100]),
    {
      text(font: serif-family, size: size-h2, weight: "semibold", fill: text-light, data.score.level_label)
      v(2pt)
      caption-text(data.score.level_description)
    },
  )

  v(16pt)

  message("Point fort", data.summary.force, gold)
  message("Principal ecart", data.summary.ecart, text-muted)
  message("Action prioritaire", data.summary.action, gold)
}
