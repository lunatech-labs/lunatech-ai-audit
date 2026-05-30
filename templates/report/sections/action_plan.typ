// sections/action_plan.typ
// Section plan d'action (AC 8) : trois horizons 30 / 60 / 90 jours. Chaque action
// affiche titre, description, effort (badge pill) et mapping. Listes vides gerees
// proprement. Textes FR, sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

// Rend une action : titre, badge d'effort, description, mapping.
#let action-item(item, brand) = {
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
        text(size: size-body, weight: "semibold", fill: lunatech-ink, item.title),
        pill("Effort : " + item.effort, color: brand),
      )
      v(3pt)
      text(size: size-body, fill: lunatech-ink, item.description)
      v(2pt)
      caption-text("Accompagnement : " + item.mapping)
    },
  )
}

// Rend un horizon : sous-titre puis les actions, ou un encart si la liste est
// vide (graceful degradation).
#let horizon(titre, items, brand) = {
  subsection-title(titre)
  if items.len() == 0 {
    caption-text("Aucune action a ce stade. Completez votre audit pour enrichir le plan.")
  } else {
    for item in items {
      action-item(item, brand)
    }
  }
}

#let action-plan(data, brand) = {
  section-title("Plan d'action 30 - 60 - 90 jours", color: brand)

  horizon("Sous 30 jours", data.action_plan.thirty_days, brand)
  v(8pt)
  horizon("Sous 60 jours", data.action_plan.sixty_days, brand)
  v(8pt)
  horizon("Sous 90 jours", data.action_plan.ninety_days, brand)
}
