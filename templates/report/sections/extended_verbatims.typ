// sections/extended_verbatims.typ
// Section verbatims de l'audit etendu (spec 02) : citations anonymisees,
// rattachees au seul profil declare. Libelles lus dans data.strings.extended,
// jetons du theme ivoire et bordeaux. Sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let extended-verbatims(data, brand) = {
  let ext = data.strings.extended
  section-title(ext.verbatims_title)

  text(size: size-body, fill: ink, ext.verbatims_intro)
  v(8pt)

  for quote in data.extended.verbatims {
    block(
      width: 100%,
      fill: paper-warm,
      radius: 4pt,
      inset: (x: 14pt, y: 12pt),
      above: 6pt,
      below: 6pt,
      {
        text(size: size-body, style: "italic", fill: ink, "\u{201C}" + quote.text + "\u{201D}")
        if quote.role != "" {
          v(3pt)
          caption-text(quote.role)
        }
      },
    )
  }
}
