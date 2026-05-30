// sections/summary.typ
// Resume executif (AC 4, une page) : score global sur 100, niveau AI-CAM, et les
// 3 messages cles (force, ecart, action). Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Encart d'un message cle : un titre court colore et le texte du message.
#let message(label, body, color) = {
  block(
    width: 100%,
    fill: lunatech-light,
    radius: 4pt,
    inset: (x: 12pt, y: 10pt),
    above: 6pt,
    below: 6pt,
    {
      text(size: size-caption, weight: "bold", fill: color, upper(label))
      v(3pt)
      text(size: size-body, fill: lunatech-ink, body)
    },
  )
}

#let summary(data, brand) = {
  section-title("Resume executif", color: brand)

  // Score global et niveau AI-CAM en tete.
  grid(
    columns: (auto, 1fr),
    column-gutter: 16pt,
    align: (horizon, horizon),
    text(size: 40pt, weight: "bold", fill: brand, [#data.score.global / 100]),
    {
      text(size: size-h2, weight: "semibold", fill: lunatech-ink, data.score.level_label)
      v(2pt)
      caption-text(data.score.level_description)
    },
  )

  v(16pt)

  message("Point fort", data.summary.force, brand)
  message("Principal ecart", data.summary.ecart, lunatech-muted)
  message("Action prioritaire", data.summary.action, brand)
}
