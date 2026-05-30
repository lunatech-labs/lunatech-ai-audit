// theme.typ
// Theme du rapport PDF Lunatech AI Audit, V1.1 "Editorial sombre et or" : jetons
// couleur du design system, echelle typographique a deux familles (Playfair
// Display pour les titres serif, Inter pour le corps) et helpers de mise en
// forme reutilisables. Pas d'em dash, pas d'emoji.
//
// Source de verite visuelle : specs/00-foundations/DESIGN_SYSTEM.md.
// La couleur de marque pilotable (data.branding.primary_color, passee en
// `brand`) reste exposee aux sections pour les elements pilotables ; l'habillage
// structurel s'appuie sur les jetons ci dessous.

// Jetons couleur du design system (valeurs de reference).
#let ink = rgb("#0E0F13") // fond principal encre
#let surface = rgb("#14151A") // cartes et panneaux poses sur l'encre
#let gold = rgb("#C9A961") // accent or : filets, details, grands chiffres
#let blue = rgb("#0B5FFF") // accent interactif : liens, focus
#let yellow = rgb("#FFD43B") // alerte ponctuelle, usage rare
#let ivory = rgb("#FAFAF7") // fond clair de la variante optionnelle
#let text-light = rgb("#F4F4EF") // texte principal sur fond encre
#let text-muted = rgb("#A9ABA3") // gris legende, mentions secondaires

// Drapeau de mode clair : bascule fond et texte vers ivoire / encre pour la
// variante impression, sans dupliquer les helpers. Non active en V1.1.
#let light-mode = false

// Fond de page et couleur de texte par defaut derives du drapeau de mode.
#let page-fill = if light-mode { ivory } else { ink }
#let body-fill = if light-mode { ink } else { text-light }

// Echelle typographique (en points). Deux familles : Playfair Display (serif,
// titres et grands chiffres) et Inter (corps).
#let serif-family = "Playfair Display"
#let font-family = "Inter"
#let size-cover-title = 34pt
#let size-h1 = 22pt
#let size-h2 = 16pt
#let size-body = 10.5pt
#let size-caption = 8.5pt

// Filet or fin reutilisable : separateur de section, sous le header, etc.
// L'or est un accent decoratif, jamais un aplat large (DESIGN_SYSTEM.md).
#let rule-gold(thickness: 0.5pt) = {
  line(length: 100%, stroke: thickness + gold)
}

// Titre de section h1 : serif a fort contraste, texte clair, suivi d'un filet
// or fin pour la respiration editoriale. `color` reste parametrable mais sa
// valeur par defaut est le texte clair ; l'accent or porte le filet, pas le
// texte (regle d'accessibilite : l'or n'est pas une couleur de texte porteur).
#let section-title(body, color: body-fill) = {
  block(
    above: 0pt,
    below: 6pt,
    text(font: serif-family, size: size-h1, weight: "bold", fill: color, body),
  )
  rule-gold()
  v(6pt)
}

// Sous-titre h2 : serif graisse semi-bold, texte clair.
#let subsection-title(body) = {
  block(
    above: 8pt,
    below: 6pt,
    text(font: serif-family, size: size-h2, weight: "semibold", fill: body-fill, body),
  )
}

// Legende ou mention discrete : Inter, gris legende, petite taille.
#let caption-text(body) = {
  text(font: font-family, size: size-caption, fill: text-muted, body)
}

// Metadonnees document (title, author, keywords) : volontairement PAS de helper.
// En Typst 0.11, `set document(...)` doit etre une regle de set au niveau racine
// du document, evaluee avant tout contenu. On appelle donc directement
// `set document(...)` en tete de report.typ (T-01-09).

// Pastille de libelle sur fond sombre : fond surface, fine bordure d'accent,
// texte clair. `color` choisit l'accent selon le sens (or premium neutre, bleu
// interactif, jaune alerte). On abandonne le `color.lighten(80%)` qui supposait
// un fond clair.
#let pill(body, color: gold) = {
  box(
    fill: surface,
    stroke: 0.5pt + color,
    inset: (x: 8pt, y: 4pt),
    radius: 4pt,
    text(font: font-family, size: size-caption, weight: "medium", fill: text-light, body),
  )
}
