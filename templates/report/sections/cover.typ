// sections/cover.typ
// Page de couverture (AC 3) : logo Lunatech, titre "Audit AI-Readiness", nom de
// societe, siren, date de l'audit. Si l'audit est partiel, le bandeau y figure.
// Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Couverture. `data` est l'objet decode depuis sys.inputs ; `brand` est la
// couleur de marque deja convertie en couleur Typst par report.typ.
#let cover(data, brand) = {
  // Logo Lunatech embarque comme fichier virtuel (/assets/lunatech-logo.svg)
  // par le World (with_report_templates). Aujourd'hui un placeholder sobre, il
  // sera remplace par le logo officiel sans changer ce chemin. image() lit le
  // fichier via World::file en Typst 0.11.
  image("/assets/lunatech-logo.svg", width: 150pt)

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
