// sections/dimensions.typ
// Section dimensions (AC 6) : radar des 6 dimensions et barres comparatives, puis
// un paragraphe par dimension. Chaque graphique est suivi d'un alt-text textuel
// (decision accessibilite (b) du plan). Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let dimensions(data, brand) = {
  section-title("Analyse par dimension", color: brand)

  text(
    size: size-body,
    fill: lunatech-ink,
    "Votre maturite est evaluee sur les six piliers du referentiel Cisco AI Readiness Index.",
  )

  v(12pt)

  // Radar des 6 dimensions. Les SVG sont injectes en chaine dans le JSON ; on
  // les decode en bytes pour image.decode (Typst 0.11).
  subsection-title("Profil global (radar)")
  align(center, image.decode(bytes(data.radar_svg), format: "svg", width: 70%))
  v(4pt)
  caption-text(
    "Description : le radar represente votre score sur 100 pour chacune des six dimensions (Strategie, Donnees, Infrastructure, Talents, Gouvernance, Culture).",
  )

  v(14pt)

  // Barres comparatives client vs mediane sectorielle.
  subsection-title("Comparaison a la mediane sectorielle")
  align(center, image.decode(bytes(data.comparison_svg), format: "svg", width: 90%))
  v(4pt)
  caption-text(
    "Description : les barres comparent votre score par dimension a la mediane de votre secteur lorsque celle-ci est disponible.",
  )

  v(16pt)

  subsection-title("Lecture detaillee")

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
          text(size: size-body, weight: "semibold", fill: lunatech-ink, dim.label_fr),
          {
            text(size: size-body, weight: "bold", fill: brand, [#dim.score / 100])
            if dim.median != none {
              caption-text([ (mediane #dim.median / 100)])
            }
          },
        )
        v(2pt)
        text(size: size-body, fill: lunatech-ink, dim.paragraph)
      },
    )
  }
}
