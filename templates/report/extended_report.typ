// extended_report.typ
// Orchestrateur du rapport PDF etendu multi-repondants (spec 02, T-02-15). Reprend
// a l'identique la sequence du rapport solo (report.typ) puis insere les sections
// etendues (consensus, heatmap, frictions, verbatims, plan ajuste) avant la
// provenance et la methodologie, sans casser la pagination. On ne duplique pas le
// moteur Typst : memes theme, composants, polices et sections solo, on ajoute des
// sections. Lit les donnees via sys.inputs (cle "data") : le solo est aplati a la
// racine (data.company, data.score, ...) et data.extended porte les blocs etendus.
// Sans em dash ni emoji.
//
// Convention de chemins virtuels (a respecter par report::pdf) : la source
// principale est /report.typ (meme chemin que le solo), les sections etendues sont
// sous /sections/extended_<nom>.typ.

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
#import "/sections/extended_consensus.typ": extended-consensus
#import "/sections/extended_heatmap.typ": extended-heatmap
#import "/sections/extended_frictions.typ": extended-frictions
#import "/sections/extended_verbatims.typ": extended-verbatims
#import "/sections/extended_plan.typ": extended-plan

#let data = json.decode(sys.inputs.at("data"))
#let brand = rgb(data.branding.primary_color)

#set document(
  title: data.strings.report.title + " - " + data.meta.company_name,
  author: "Lunatech",
  keywords: ("AI readiness", "audit etendu", "Lunatech", data.meta.siren),
)

#set page(
  paper: "a4",
  margin: (x: 2.2cm, y: 2.4cm),
  fill: page-fill,
  header: header(data.strings.report.title, data.meta.company_name),
  footer: footer(data.branding.footer, reference: data.reference),
)

#set text(font: font-family, size: size-body, fill: body-fill, lang: data.locale)
#set par(justify: true, leading: 0.65em)

// --- Partie solo (identique a report.typ) -----------------------------------
#cover(data, brand)
#pagebreak()

#summary(data, brand)
#pagebreak()

#score(data, brand)
#pagebreak()

#perception(data, brand)
#pagebreak()

#dimensions(data, brand)
#pagebreak()

#usecase(data, brand)
#pagebreak()

#action-plan(data, brand)
#pagebreak()

// --- Sections etendues (audit multi-repondants) ------------------------------
#extended-consensus(data, brand)
#pagebreak()

#extended-heatmap(data, brand)
#pagebreak()

#extended-frictions(data, brand)
#pagebreak()

#extended-verbatims(data, brand)
#pagebreak()

#extended-plan(data, brand)
#pagebreak()

// --- Fin de document : provenance et methodologie (comme le solo) ------------
#data-provenance(data, brand)
#pagebreak()

#cta(data, brand)
#pagebreak()

#methodology(data, brand)
