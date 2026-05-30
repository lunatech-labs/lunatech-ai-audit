// sections/cover.typ
// Page de couverture (AC 3) : titre "Audit AI-Readiness", nom de societe, siren,
// date de l'audit, et un emplacement de logo (placeholder en attendant le vrai
// logo, T-01-12). Si l'audit est partiel, le bandeau y figure. Textes FR, sans
// em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Couverture. `data` est l'objet decode depuis sys.inputs ; `brand` est la
// couleur de marque deja convertie en couleur Typst par report.typ.
#let cover(data, brand) = {
  // Emplacement de logo : placeholder textuel stylise (le logo reel viendra en
  // T-01-12 via with_virtual_file). Boite arrondie au nom Lunatech.
  box(
    fill: brand,
    inset: (x: 14pt, y: 8pt),
    radius: 6pt,
    text(size: size-h2, weight: "bold", fill: white, data.branding.company_name),
  )

  v(60pt)

  if data.partial {
    partial-banner()
    v(20pt)
  }

  text(size: size-cover-title, weight: "bold", fill: brand, "Audit AI-Readiness")

  v(10pt)

  text(size: size-h1, weight: "semibold", fill: lunatech-ink, data.meta.company_name)

  v(24pt)

  // Bloc d'identification : siren, secteur, effectif, date.
  let line(label, value) = {
    grid(
      columns: (auto, 1fr),
      column-gutter: 10pt,
      caption-text(label),
      text(size: size-body, fill: lunatech-ink, value),
    )
  }

  line("SIREN", data.meta.siren)
  if data.meta.naf_label != none {
    v(4pt)
    line("Secteur", data.meta.naf_label)
  }
  if data.meta.size_label != none {
    v(4pt)
    line("Effectif", data.meta.size_label)
  }
  v(4pt)
  line("Date de l'audit", data.meta.audit_date)
}
