// sections/summary.typ
// Resume executif (AC 4, une page) : score global sur 100, niveau AI-CAM, et les
// 3 messages cles (force, ecart, action). Libelles lus dans data.strings (FR ou
// EN), sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Encart d'un message cle, pose sur fond clair : panneau blanc avec filet
// bordeaux, libelle d'accent colore et texte encre.
#let message(label, body, color) = {
  block(
    width: 100%,
    fill: white,
    stroke: (left: 2pt + bordeaux),
    radius: 4pt,
    inset: (x: 12pt, y: 10pt),
    above: 6pt,
    below: 6pt,
    {
      text(font: font-family, size: size-caption, weight: "bold", fill: color, upper(label))
      v(3pt)
      text(size: size-body, fill: ink, body)
    },
  )
}

#let summary(data, brand) = {
  section-title(data.strings.report.section_summary)

  // Grand chiffre du score en serif bordeaux, niveau AI-CAM a cote.
  grid(
    columns: (auto, 1fr),
    column-gutter: 16pt,
    align: (horizon, horizon),
    text(font: serif-family, size: 40pt, fill: bordeaux, [#data.score.global / 100]),
    {
      text(font: serif-family, size: size-h2, fill: ink, data.score.level_label)
      v(2pt)
      caption-text(data.score.level_description)
    },
  )

  v(16pt)

  let s = data.strings.report.summary
  message(s.label_strength, data.summary.force, bordeaux)
  message(s.label_gap, data.summary.ecart, muted)
  message(s.label_action, data.summary.action, bordeaux)
}
