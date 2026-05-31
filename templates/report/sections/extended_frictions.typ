// sections/extended_frictions.typ
// Section top 3 des zones de friction de l'audit etendu (spec 02) : les trois
// dimensions ou l'ecart de perception inter-profils est le plus fort. Libelles
// lus dans data.strings.extended, jetons du theme ivoire et bordeaux. Sans em
// dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let extended-frictions(data, brand) = {
  let ext = data.strings.extended
  section-title(ext.frictions_title)

  text(size: size-body, fill: ink, ext.frictions_intro)
  v(8pt)

  for f in data.extended.frictions {
    block(
      width: 100%,
      fill: white,
      stroke: (left: 2pt + bordeaux),
      radius: 4pt,
      inset: (x: 12pt, y: 10pt),
      above: 6pt,
      below: 6pt,
      {
        grid(
          columns: (1fr, auto),
          align: (left + horizon, right + horizon),
          column-gutter: 8pt,
          text(size: size-body, weight: "semibold", fill: ink, f.label),
          pill(str(f.gap) + " pts", color: bordeaux),
        )
        v(3pt)
        text(
          size: size-body,
          fill: ink-soft,
          ext.friction_line
            .replace("{gap}", str(f.gap))
            .replace("{highest}", f.highest_role)
            .replace("{lowest}", f.lowest_role),
        )
      },
    )
  }
}
