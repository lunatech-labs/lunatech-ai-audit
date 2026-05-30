// sections/methodology.typ
// Section methodologie (AC 9) : rappelle le referentiel (Cisco AI Readiness
// Index, NIST AI RMF) et liste les sources academiques (author_year, titre, url).
// Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let methodology(data, brand) = {
  section-title("Methodologie et sources", color: brand)

  text(
    size: size-body,
    fill: lunatech-ink,
    [Cet audit s'appuie sur le referentiel des six piliers du Cisco AI Readiness Index et sur le cadre de gestion des risques NIST AI RMF. Les niveaux de maturite derivent du modele AI-CAM. Le score combine signaux externes, declaratif et faisabilite du cas d'usage.],
  )

  v(12pt)

  subsection-title("References")

  for src in data.methodology {
    block(
      width: 100%,
      above: 5pt,
      below: 5pt,
      {
        text(size: size-body, weight: "semibold", fill: lunatech-ink, src.author_year)
        text(size: size-body, fill: lunatech-ink, ", " + src.title + ".")
        v(1pt)
        link(src.url, caption-text(src.url))
      },
    )
  }
}
