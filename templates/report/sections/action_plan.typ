// sections/action_plan.typ
// Section plan d'action (AC 8) : trois horizons 30 / 60 / 90 jours. Chaque action
// affiche titre, description, effort (badge pill) et mapping. Listes vides gerees
// proprement. Libelles lus dans data.strings (FR ou EN), sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Rend une action : titre, badge d'effort, description, mapping. `plan` porte les
// libelles localises (prefixes d'effort et d'accompagnement) ; `item.effort_label`
// est l'effort deja traduit cote Rust (faible/low...), jamais la variante serde.
#let action-item(item, plan, brand) = {
  block(
    width: 100%,
    above: 8pt,
    below: 8pt,
    breakable: false,
    {
      grid(
        columns: (1fr, auto),
        align: (left + horizon, right + horizon),
        column-gutter: 8pt,
        text(size: size-body, weight: "semibold", fill: ink, item.title),
        pill(plan.effort_prefix + item.effort_label, color: bordeaux),
      )
      v(3pt)
      text(size: size-body, fill: ink, item.description)
      v(2pt)
      caption-text(plan.support_prefix + item.mapping)
    },
  )
}

// Rend un horizon : sous-titre puis les actions, ou un encart si la liste est
// vide (graceful degradation).
#let horizon(titre, items, plan, brand) = {
  subsection-title(titre)
  if items.len() == 0 {
    caption-text(plan.empty)
  } else {
    for item in items {
      action-item(item, plan, brand)
    }
  }
}

#let action-plan(data, brand) = {
  let plan = data.strings.report.plan
  section-title(data.strings.report.section_plan)

  horizon(plan.horizon_30, data.action_plan.thirty_days, plan, brand)
  v(8pt)
  horizon(plan.horizon_60, data.action_plan.sixty_days, plan, brand)
  v(8pt)
  horizon(plan.horizon_90, data.action_plan.ninety_days, plan, brand)
}
