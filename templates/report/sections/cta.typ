// sections/cta.typ
// Section "Prochaines etapes avec Lunatech" (spec 03, AC 28) : demi-page A4 qui
// transforme le diagnostic en suite concrete. Titre, accroche, trois modalites
// d'accompagnement (label + description), bloc contact (email + numero de
// reference) et mention legale discrete. Aucun visuel ni image. Textes FR lus
// dans data.strings.cta.*, email dans data.contact_email, reference dans
// data.reference. Sans em dash, sans emoji, sans superlatif commercial.

#import "/theme.typ": *
#import "/components.typ": *

// Rend une modalite : label en demi-gras, description sur la meme ligne logique.
// Interligne resserre pour tenir la demi-page sans deborder.
#let cta-modality(label, desc) = {
  block(
    width: 100%,
    above: 5pt,
    below: 5pt,
    breakable: false,
    {
      text(size: size-body, weight: "semibold", fill: ink, label)
      linebreak()
      text(size: size-body, fill: ink, desc)
    },
  )
}

#let cta(data, brand) = {
  let strings = data.strings.cta

  section-title(strings.title)

  text(size: size-body, fill: ink, strings.intro)

  v(8pt)

  cta-modality(strings.modality1_label, strings.modality1_desc)
  cta-modality(strings.modality2_label, strings.modality2_desc)
  cta-modality(strings.modality3_label, strings.modality3_desc)

  v(8pt)

  // Bloc contact : ligne d'invitation avec l'email injecte, puis rappel du
  // numero de reference. L'email est rendu en accent bordeaux pour le reperage.
  block(
    width: 100%,
    above: 4pt,
    below: 4pt,
    {
      text(size: size-body, fill: ink, strings.contact_line + " ")
      text(size: size-body, weight: "semibold", fill: bordeaux, data.contact_email)
      linebreak()
      text(size: size-body, fill: ink, strings.reference_line + " ")
      text(size: size-body, weight: "semibold", fill: ink, data.reference)
    },
  )

  v(6pt)

  // Mention legale discrete : "offert et sans engagement".
  caption-text(strings.legal_note)
}
