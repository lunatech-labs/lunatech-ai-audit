// sections/methodology.typ
// Section methodologie (AC 9) : rappelle le referentiel (Cisco AI Readiness
// Index, NIST AI RMF) et liste les sources academiques (author_year, titre, url).
// Libelles lus dans data.strings (FR ou EN), sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let methodology(data, brand) = {
  section-title(data.strings.report.section_methodology)

  text(
    size: size-body,
    fill: ink,
    data.strings.report.section_methodology_intro,
  )

  v(12pt)

  subsection-title(data.strings.report.section_methodology_references)

  for src in data.methodology {
    block(
      width: 100%,
      above: 5pt,
      below: 5pt,
      {
        text(size: size-body, weight: "semibold", fill: ink, src.author_year)
        text(size: size-body, fill: ink, ", " + src.title + ".")
        v(1pt)
        // Lien cliquable signale en bordeaux (accent signature, DESIGN_SYSTEM.md).
        // On ne reutilise pas caption-text (gris legende) pour la couleur, mais on
        // garde la petite taille.
        link(src.url, text(font: font-family, size: size-caption, fill: bordeaux, src.url))
      },
    )
  }
}
