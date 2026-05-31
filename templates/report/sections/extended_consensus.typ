// sections/extended_consensus.typ
// Section consensus de l'audit etendu (spec 02) : moyenne et ecart-type par
// dimension couverte, plus la note d'echantillon faible le cas echeant. Libelles
// lus dans data.strings.extended (FR ou EN), jetons du theme ivoire et bordeaux.
// Sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let extended-consensus(data, brand) = {
  let ext = data.strings.extended
  section-title(ext.consensus_title)

  text(size: size-body, fill: ink, ext.consensus_intro)
  v(8pt)

  // Avertissement d'echantillon faible : bandeau discret sur fond pale.
  if data.extended.low_sample_warning {
    block(
      width: 100%,
      fill: paper-pale,
      stroke: (left: 2pt + bordeaux),
      radius: 4pt,
      inset: (x: 12pt, y: 10pt),
      above: 6pt,
      below: 10pt,
      text(
        size: size-caption,
        fill: ink-soft,
        ext.low_sample_warning.replace("{count}", str(data.extended.respondent_count)),
      ),
    )
  }

  // Tableau : dimension, moyenne, ecart-type.
  block(
    width: 100%,
    above: 4pt,
    {
      grid(
        columns: (1fr, auto, auto),
        column-gutter: 16pt,
        row-gutter: 6pt,
        align: (left, right, right),
        text(size: size-caption, weight: "bold", fill: muted, upper("Dimension")),
        text(size: size-caption, weight: "bold", fill: muted, upper(ext.consensus_mean_label)),
        text(size: size-caption, weight: "bold", fill: muted, upper(ext.consensus_stddev_label)),
        ..data.extended.consensus.map(c => (
          text(size: size-body, fill: ink, c.label),
          text(size: size-body, weight: "semibold", fill: bordeaux, str(c.mean) + " / 100"),
          text(size: size-body, fill: ink-soft, str(c.ecart_type)),
        )).flatten()
      )
    },
  )

  v(6pt)
  caption-text(ext.consensus_sample_label + " : " + str(data.extended.respondent_count))
}
