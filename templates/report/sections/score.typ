// sections/score.typ
// Section score (AC 5) : score global sur 100 avec jauge, niveau AI-CAM (libelle
// + description), et gap de perception avec sa zone. Textes FR, sans em dash.

#import "/theme.typ": *
#import "/components.typ": *

#let score(data, brand) = {
  section-title("Votre score de maturite AI", color: brand)

  // Jauge de score sur 100, couleur de marque.
  score-gauge(data.score.global, color: brand)

  v(14pt)

  subsection-title("Niveau de maturite")
  text(size: size-body, weight: "semibold", fill: lunatech-ink, data.score.level_label)
  v(3pt)
  text(size: size-body, fill: lunatech-ink, data.score.level_description)

  v(14pt)

  subsection-title("Coherence de l'auto-evaluation")

  // Le gap de perception est un entier signe : on l'affiche avec son signe et
  // sa zone d'interpretation (SCORING.md).
  let gap = data.score.gap_perception
  let signe = if gap > 0 { "+" } else { "" }

  grid(
    columns: (auto, 1fr),
    column-gutter: 12pt,
    align: (horizon, horizon),
    pill(data.score.gap_zone_label, color: brand),
    text(
      size: size-body,
      fill: lunatech-ink,
      [Ecart de perception : #signe#gap points entre votre auto-evaluation et les signaux objectifs.],
    ),
  )
}
