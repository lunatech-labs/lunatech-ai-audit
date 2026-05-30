// sections/data_provenance.typ
// Section provenance des donnees (spec 06) : liste toutes les sources publiques
// interrogees, avec leur etat (contributive, sans resultat, non interrogee), leur
// contribution a l'audit et un resume factuel quand un signal a ete trouve.
// L'information d'etat est portee par le libelle texte du pill, jamais par la
// seule couleur (accessibilite, DESIGN_SYSTEM.md). Textes FR, sans em dash ni
// emoji, aucune couleur en dur (jetons de theme uniquement).

#import "/theme.typ": *
#import "/components.typ": *

// Choisit la couleur d'accent du pill d'etat parmi les jetons de theme. L'or
// signale une source contributive, le bleu une source interrogee sans resultat,
// le gris legende une source non interrogee. Le sens reste porte par le libelle.
#let state-color(state) = {
  if state == "contributive" {
    gold
  } else if state == "sans_resultat" {
    blue
  } else {
    text-muted
  }
}

#let data-provenance(data, brand) = {
  section-title("Provenance des donnees")

  text(
    size: size-body,
    fill: body-fill,
    [Cet audit triangule plusieurs sources publiques pour croiser les signaux declaratifs avec des donnees observables. La liste ci dessous detaille chaque source interrogee et son apport.],
  )

  v(8pt)

  for src in data.data_sources {
    block(
      width: 100%,
      above: 5pt,
      below: 5pt,
      {
        grid(
          columns: (1fr, auto),
          align: (left + horizon, right + horizon),
          text(size: size-body, weight: "semibold", fill: body-fill, src.label),
          pill(src.state_label, color: state-color(src.state)),
        )
        v(2pt)
        text(size: size-caption, fill: text-muted, src.contribution)
        if src.summary != none {
          linebreak()
          text(size: size-caption, fill: text-light, src.summary)
        }
      },
    )
    rule-gold()
  }
}
