// sections/cover.typ
// Page de couverture (AC 3) : bloc nuit en haut de page portant le logo Lunatech
// (wordmark blanc lisible sur sombre), le titre "Audit AI-Readiness", le nom de
// societe et le bloc d'identification enrichi (siren, secteur, effectif,
// anciennete, siege, date) en texte clair. C'est le principal bloc nuit du
// document, le reste du PDF est clair. Si l'audit est partiel, le bandeau y
// figure sous le bloc nuit. Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Couverture. `data` est l'objet decode depuis sys.inputs ; `brand` est la
// couleur de marque deja convertie en couleur Typst par report.typ.
#let cover(data, brand) = {
  // Bloc d'identification enrichi depuis data.company (plus riche que data.meta) :
  // siren, secteur, effectif, anciennete, siege, date. Sur fond nuit, les libelles
  // passent en gris clair (muted-light), les valeurs en papier chaud.
  // Renomme `field` (et non `line`) pour ne pas masquer le builtin Typst `line`.
  let field(label, value) = {
    grid(
      columns: (auto, 1fr),
      column-gutter: 10pt,
      text(font: font-family, size: size-caption, fill: muted-light, label),
      text(size: size-body, fill: paper-warm, value),
    )
  }

  let company = data.company

  // Bloc nuit portant le logo et l'identification, pose en haut de page.
  block(
    width: 100%,
    fill: night,
    radius: 6pt,
    inset: (x: 28pt, y: 32pt),
    {
      // Logo Lunatech embarque comme fichier virtuel (/assets/lunatech-logo.svg)
      // par le World (with_report_templates). Variante reversee (wordmark blanc),
      // lisible sur ce fond nuit. image() lit le fichier via World::file.
      image("/assets/lunatech-logo.svg", width: 150pt)

      v(48pt)

      text(font: serif-family, size: size-cover-title, fill: paper-warm, "Audit AI-Readiness")

      v(8pt)
      rule-accent()
      v(10pt)

      text(font: serif-family, size: size-h1, fill: paper-warm, data.meta.company_name)

      // Reference d'audit LUNA (spec 03, AC 25), en sous-titre discret sous la
      // raison sociale. Libelle localise via data.strings (chrome du catalogue).
      v(6pt)
      text(font: font-family, size: size-caption, fill: muted-light, data.strings.report.footer_reference + " : " + data.reference)

      v(24pt)

      field("SIREN", company.siren)
      if company.naf_label != none {
        v(4pt)
        field("Secteur", company.naf_label)
      }
      if company.size_label != none {
        v(4pt)
        field("Effectif", company.size_label)
      }
      // Anciennete : si l'age est connu, on l'affiche en annees et on complete
      // avec l'annee de creation si elle est disponible ; sinon repli sur
      // age_context.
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
    },
  )

  // Bandeau d'audit partiel pose sur fond clair, sous le bloc nuit.
  if data.partial {
    v(20pt)
    partial-banner()
  }
}
