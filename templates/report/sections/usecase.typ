// sections/usecase.typ
// Section cas d'usage (AC 7) : si renseigne, affiche la description, la
// faisabilite et les conditions a lever. Si absent, encart neutre FR sans casser
// la mise en page (AC 14). Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let usecase(data, brand) = {
  section-title("Cas d'usage prioritaire")

  // use_case est nullable : graceful degradation si non renseigne. Encart
  // d'absence pose sur surface avec filet or.
  if data.use_case == none {
    block(
      width: 100%,
      fill: surface,
      stroke: (left: 2pt + gold),
      radius: 4pt,
      inset: (x: 12pt, y: 10pt),
      {
        text(size: size-body, weight: "semibold", fill: text-light, "Cas d'usage non renseigne.")
        v(3pt)
        caption-text(
          "Completez le questionnaire pour faire evaluer la faisabilite d'un cas d'usage concret.",
        )
      },
    )
  } else {
    let uc = data.use_case

    subsection-title("Description")
    text(size: size-body, fill: text-light, uc.description)

    v(12pt)

    subsection-title("Faisabilite")
    score-gauge(uc.feasibility)

    v(12pt)

    subsection-title("Conditions a lever")
    for cond in uc.conditions {
      block(
        above: 4pt,
        below: 4pt,
        grid(
          columns: (auto, 1fr),
          column-gutter: 8pt,
          text(size: size-body, fill: gold, sym.bullet),
          text(size: size-body, fill: text-light, cond),
        ),
      )
    }
  }
}
