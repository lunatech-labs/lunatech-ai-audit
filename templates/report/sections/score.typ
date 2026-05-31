// sections/score.typ
// Section score (AC 5) : score global sur 100 avec jauge et niveau AI-CAM
// (libelle + description). Le gap de perception est traite dans sa propre section
// (sections/perception.typ) pour eviter le doublon. Libelles lus dans data.strings
// (FR ou EN), sans em dash.

#import "/theme.typ": *
#import "/components.typ": *

#let score(data, brand) = {
  section-title(data.strings.report.section_score)

  // Jauge de score sur 100, bordeaux sur fond clair.
  score-gauge(data.score.global)

  v(14pt)

  subsection-title(data.strings.report.section_score_subtitle)
  text(size: size-body, weight: "semibold", fill: ink, data.score.level_label)
  v(3pt)
  text(size: size-body, fill: ink, data.score.level_description)
}
