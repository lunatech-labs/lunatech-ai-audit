// sections/dimensions.typ
// Section dimensions (AC 6) : radar des 6 dimensions et barres comparatives, puis
// un paragraphe par dimension. Chaque graphique est suivi d'un alt-text textuel
// (decision accessibilite (b) du plan). Libelles lus dans data.strings (FR ou
// EN), sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let dimensions(data, brand) = {
  let r = data.strings.report.radar
  section-title(data.strings.report.section_radar)

  text(
    size: size-body,
    fill: ink,
    r.intro,
  )

  v(12pt)

  // Radar des 6 dimensions. Les SVG sont injectes en chaine dans le JSON ; on
  // les decode en bytes pour image.decode (Typst 0.11).
  subsection-title(r.radar_subtitle)
  align(center, image.decode(bytes(data.radar_svg), format: "svg", width: 70%))
  v(4pt)
  caption-text(r.radar_alt)

  v(14pt)

  // Barres comparatives client vs mediane sectorielle.
  subsection-title(r.comparison_subtitle)
  align(center, image.decode(bytes(data.comparison_svg), format: "svg", width: 90%))
  v(4pt)
  caption-text(r.comparison_alt)

  v(16pt)

  subsection-title(r.detail_subtitle)

  // Un paragraphe par dimension : libelle, score, mediane si disponible, texte.
  for dim in data.dimensions {
    block(
      width: 100%,
      above: 8pt,
      below: 8pt,
      {
        grid(
          columns: (1fr, auto),
          align: (left, right),
          text(size: size-body, weight: "semibold", fill: ink, dim.label),
          {
            text(font: serif-family, size: size-body, fill: bordeaux, [#dim.score / 100])
            if dim.median != none {
              caption-text(r.median_inline.replace("{median}", str(dim.median)))
            }
          },
        )
        v(2pt)
        text(size: size-body, fill: ink, dim.paragraph)
      },
    )
  }
}
