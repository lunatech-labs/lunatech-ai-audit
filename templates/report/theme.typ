// theme.typ
// Theme du rapport PDF Lunatech AI Audit, "Editorial ivoire et bordeaux" : jetons
// couleur du design system, echelle typographique a deux familles (Instrument
// Serif pour les titres serif, DM Sans pour le corps) et helpers de mise en forme
// reutilisables. Pas d'em dash, pas d'emoji.
//
// Source de verite visuelle : specs/00-foundations/DESIGN_SYSTEM.md.
// La couleur de marque pilotable (data.branding.primary_color, passee en
// `brand`) reste exposee aux sections pour les elements pilotables ; l'habillage
// structurel s'appuie sur les jetons ci dessous.

// Jetons couleur du design system (valeurs de reference).
// Fonds clairs.
#let paper = rgb("#F4EEE4") // fond principal papier ivoire
#let paper-warm = rgb("#FAF5EC") // zones de lecture, texte clair sur fond sombre
#let paper-pale = rgb("#ECE3D5") // fond de section legerement contraste
#let white = rgb("#FFFFFF") // cartes et panneaux denses

// Accent signature.
#let bordeaux = rgb("#7A2436") // accent principal : filets, details, liens, chiffres
#let bordeaux-deep = rgb("#4E1722") // etats appuyes, contrastes forts
#let bordeaux-light = rgb("#D89AA6") // accents discrets sur fond sombre

// Encres et gris.
#let ink = rgb("#1E1815") // texte principal sur papier
#let ink-soft = rgb("#3B312C") // texte secondaire, intertitres
#let muted = rgb("#8C7E73") // legendes, metadonnees
#let muted-light = rgb("#A89B91") // variante claire du gris legende
#let hairline = rgb("#D6CABB") // filets tres discrets sur fond clair

// Sections sombres ponctuelles.
#let night = rgb("#1A1411") // fond des blocs sombres et pied
#let night-soft = rgb("#2A211C") // surfaces posees sur les blocs sombres

// Drapeau de mode clair : base claire par defaut (Decision 1 du plan 08). Les
// blocs sombres sont poses localement, pas via le fill de page.
#let light-mode = true

// Fond de page et couleur de texte par defaut derives du drapeau de mode.
#let page-fill = if light-mode { paper } else { night }
#let body-fill = if light-mode { ink } else { paper-warm }

// Echelle typographique (en points). Deux familles : Instrument Serif (serif a
// fort caractere, titres et grands chiffres, Regular uniquement) et DM Sans
// (corps). Instrument Serif n'a qu'une graisse : on ne demande pas de graisse
// forte sur les titres serif, le caractere vient du dessin de la fonte.
#let serif-family = "Instrument Serif"
#let font-family = "DM Sans"
#let size-cover-title = 34pt
#let size-h1 = 22pt
#let size-h2 = 16pt
#let size-body = 10.5pt
#let size-caption = 8.5pt

// Filet bordeaux fin reutilisable : separateur de section, sous le header, etc.
// Le bordeaux est un accent decoratif, jamais un aplat large (DESIGN_SYSTEM.md).
#let rule-accent(thickness: 0.5pt) = {
  line(length: 100%, stroke: thickness + bordeaux)
}

// Titre de section h1 : serif a fort caractere, encre sur papier, suivi d'un
// filet bordeaux fin pour la respiration editoriale. `color` reste parametrable
// mais sa valeur par defaut est l'encre ; l'accent bordeaux porte le filet, pas
// le texte.
#let section-title(body, color: body-fill) = {
  block(
    above: 0pt,
    below: 6pt,
    text(font: serif-family, size: size-h1, fill: color, body),
  )
  rule-accent()
  v(6pt)
}

// Sous-titre h2 : serif a fort caractere, encre sur papier.
#let subsection-title(body) = {
  block(
    above: 8pt,
    below: 6pt,
    text(font: serif-family, size: size-h2, fill: body-fill, body),
  )
}

// Legende ou mention discrete : DM Sans, gris legende, petite taille.
#let caption-text(body) = {
  text(font: font-family, size: size-caption, fill: muted, body)
}

// Metadonnees document (title, author, keywords) : volontairement PAS de helper.
// En Typst 0.11, `set document(...)` doit etre une regle de set au niveau racine
// du document, evaluee avant tout contenu. On appelle donc directement
// `set document(...)` en tete de report.typ (T-01-09).

// Pastille de libelle sur fond clair : fond blanc, fine bordure d'accent, texte
// encre. `color` choisit l'accent selon le sens (bordeaux par defaut). Sur un
// bloc sombre, une variante de fond peut etre posee par l'appelant.
#let pill(body, color: bordeaux) = {
  box(
    fill: white,
    stroke: 0.5pt + color,
    inset: (x: 8pt, y: 4pt),
    radius: 4pt,
    text(font: font-family, size: size-caption, weight: "medium", fill: ink, body),
  )
}
