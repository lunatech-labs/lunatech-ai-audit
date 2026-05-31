// sections/perception.typ
// Section "Gap de perception" (AC 22 a 24) : ecart signe entre auto-evaluation et
// signaux objectifs, zone d'interpretation, paragraphe pedagogique neutre
// (intro + methode + interpretation) et sources academiques. Libelles lus dans
// data.strings (FR ou EN), sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let perception(data, brand) = {
  let p = data.strings.report.perception
  section-title(data.strings.report.section_perception)

  // Ecart signe et pill de zone effective de l'audit (SCORING.md).
  let gap = data.perception.gap
  let signe = if gap > 0 { "+" } else { "" }

  grid(
    columns: (auto, 1fr),
    column-gutter: 12pt,
    align: (horizon, horizon),
    pill(data.perception.zone_label, color: bordeaux),
    text(
      size: size-body,
      fill: ink,
      p.gap_line.replace("{sign}", signe).replace("{gap}", str(gap)),
    ),
  )

  v(12pt)

  // Paragraphe pedagogique : definition, methode de calcul (bornes +/- 15) et
  // interpretation de la zone effective.
  text(size: size-body, fill: ink, data.perception.intro)
  v(6pt)
  text(size: size-body, fill: ink, data.perception.method)
  v(6pt)
  text(size: size-body, fill: ink, data.perception.interpretation)

  v(14pt)

  subsection-title(p.sources_subtitle)
  for source in data.perception.sources {
    block(
      below: 4pt,
      grid(
        columns: (auto, 1fr),
        column-gutter: 8pt,
        text(size: size-caption, weight: "medium", fill: ink, source.label),
        link(source.url, caption-text(source.url)),
      ),
    )
  }
}
