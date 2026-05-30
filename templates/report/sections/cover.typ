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

  text(font: serif-family, size: size-cover-title, weight: "bold", fill: text-light, "Audit AI-Readiness")

  v(8pt)
  rule-gold()
  v(10pt)

  text(font: serif-family, size: size-h1, weight: "semibold", fill: text-light, data.meta.company_name)

  v(24pt)

  // Bloc d'identification enrichi depuis data.company (plus riche que data.meta) :
  // siren, secteur, effectif, anciennete, siege, date. Labels en gris legende,
  // valeurs en texte clair.
  // Renomme `field` (et non `line`) pour ne pas masquer le builtin Typst `line`.
  let field(label, value) = {
    grid(
      columns: (auto, 1fr),
      column-gutter: 10pt,
      caption-text(label),
      text(size: size-body, fill: text-light, value),
    )
  }

  let company = data.company

  field("SIREN", company.siren)
  if company.naf_label != none {
    v(4pt)
    field("Secteur", company.naf_label)
  }
  if company.size_label != none {
    v(4pt)
    field("Effectif", company.size_label)
  }
  // Anciennete : si l'age est connu, on l'affiche en annees et on complete avec
  // l'annee de creation si elle est disponible ; sinon repli sur age_context.
  if company.age_years != none {
    v(4pt)
    let anciennete = if company.created_year != none {
      [#company.age_years ans, creee en #company.created_year]
    } else {
      [#company.age_years ans]
    }
    field("Anciennete", anciennete)
  } else if company.age_context != none {
    v(4pt)
    field("Anciennete", company.age_context)
  }
  // Siege : adresse deja bornee en longueur cote Rust (troncature sur les
  // caracteres, cf. CompanyProfile::address). On affiche telle quelle, aucun
  // slice ni len cote Typst (qui opereraient sur des octets et paniqueraient).
  if company.address != none {
    v(4pt)
    field("Siege", company.address)
  }
  v(4pt)
  field("Date de l'audit", data.meta.audit_date)
}
