// report.typ
// Orchestrateur du rapport PDF Lunatech AI Audit (T-01-09). Lit les donnees
// injectees via sys.inputs (cle "data"), pose les metadonnees document, configure
// la page (A4, en-tete, pied de page, police DM Sans) et compose les 8 sections
// dans l'ordre, en visant 8 a 12 pages A4. Sans em dash ni emoji.
//
// Convention de chemins virtuels (a respecter a l'identique par T-01-10 et
// report::pdf::build) : la source principale est /report.typ, le theme /theme.typ,
// les composants /components.typ, et chaque section /sections/<nom>.typ. Ces
// chemins doivent etre enregistres dans le World via with_virtual_source.

#import "/theme.typ": *
#import "/components.typ": *
#import "/sections/cover.typ": cover
#import "/sections/summary.typ": summary
#import "/sections/score.typ": score
#import "/sections/perception.typ": perception
#import "/sections/dimensions.typ": dimensions
#import "/sections/usecase.typ": usecase
#import "/sections/action_plan.typ": action-plan
#import "/sections/cta.typ": cta
#import "/sections/data_provenance.typ": data-provenance
#import "/sections/methodology.typ": methodology

// Donnees du rapport : sys.inputs.at("data") est une chaine JSON injectee par
// Rust (with_inputs). json.decode accepte une chaine (Readable::Str) en 0.11.
#let data = json.decode(sys.inputs.at("data"))

// Couleur de marque convertie une fois pour toutes les sections.
#let brand = rgb(data.branding.primary_color)

// Metadonnees document, posees au niveau racine avant tout contenu (T-01-08).
#set document(
  title: data.strings.report.title + " - " + data.meta.company_name,
  author: "Lunatech",
  keywords: ("AI readiness", "audit", "Lunatech", data.meta.siren),
)

// Mise en page A4 sur fond papier clair (theme ivoire et bordeaux) avec en-tete
// et pied de page issus de components. Le fond de page est le papier ivoire ; les
// blocs sombres (couverture) sont poses localement par les sections.
#set page(
  paper: "a4",
  margin: (x: 2.2cm, y: 2.4cm),
  fill: page-fill,
  header: header(data.strings.report.title, data.meta.company_name),
  footer: footer(data.branding.footer, reference: data.reference),
)

// Corps en DM Sans, encre sur fond papier. Les titres passent en serif via les
// helpers du theme (section-title, subsection-title).
#set text(font: font-family, size: size-body, fill: body-fill, lang: data.locale)
#set par(justify: true, leading: 0.65em)

// Section 1 : couverture (pas d'en-tete sur la couverture serait ideal, on garde
// la coherence simple en V1).
#cover(data, brand)
#pagebreak()

// Section 2 : resume executif (une page).
#summary(data, brand)
#pagebreak()

// Section 3 : score detaille.
#score(data, brand)
#pagebreak()

// Section 4 : gap de perception (AC 22 a 24). Placee juste apres le score : le
// gap d'auto-evaluation prolonge naturellement la lecture du score.
#perception(data, brand)
#pagebreak()

// Section 5 : analyse par dimension (radar, barres, paragraphes). Dense, peut
// s'etaler sur deux pages.
#dimensions(data, brand)
#pagebreak()

// Section 5 : cas d'usage prioritaire.
#usecase(data, brand)
#pagebreak()

// Section 6 : plan d'action 30 / 60 / 90 jours.
#action-plan(data, brand)
#pagebreak()

// Section 7 : provenance des donnees (spec 06). Prolonge le plan d'action en
// detaillant les sources publiques sur lesquelles l'audit repose.
#data-provenance(data, brand)
#pagebreak()

// Section "Prochaines etapes avec Lunatech" (spec 03, AC 28). Demi-page placee
// juste avant la methodologie, conformement a l'AC 28 : elle cloture la partie
// operationnelle sur une ouverture, la methodologie restant le materiau de
// confiance en fin de document.
#cta(data, brand)
#pagebreak()

// Section 8 : methodologie et sources.
#methodology(data, brand)
