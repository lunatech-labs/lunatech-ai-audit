// theme.typ
// Theme du rapport PDF Lunatech AI Audit : couleurs, echelle typographique et
// helpers de mise en forme reutilisables. Une seule famille de police (Inter)
// declinee en plusieurs graisses (AC 10). Pas d'em dash, pas d'emoji.
//
// Les couleurs sont des valeurs par defaut : en production la couleur de marque
// vient de data.branding et est passee en parametre aux composants. Voir
// components.typ pour les composants qui acceptent une couleur.

// Couleurs Lunatech par defaut.
#let lunatech-primary = rgb("#0B5FFF")
#let lunatech-secondary = rgb("#FFD43B")

// Couleur de texte neutre (corps de document) et gris clair de fond.
#let lunatech-ink = rgb("#1A1F2E")
#let lunatech-muted = rgb("#5B6472")
#let lunatech-light = rgb("#F2F4F8")

// Echelle typographique (en points). Une seule famille : Inter.
#let font-family = "Inter"
#let size-cover-title = 34pt
#let size-h1 = 22pt
#let size-h2 = 16pt
#let size-body = 10.5pt
#let size-caption = 8.5pt

// Titre de section h1, en graisse forte et couleur de marque.
// `color` est parametrable pour suivre data.branding.
#let section-title(body, color: lunatech-primary) = {
  block(
    above: 0pt,
    below: 10pt,
    text(size: size-h1, weight: "bold", fill: color, body),
  )
}

// Sous-titre h2, graisse semi-bold, couleur d'encre neutre.
#let subsection-title(body) = {
  block(
    above: 8pt,
    below: 6pt,
    text(size: size-h2, weight: "semibold", fill: lunatech-ink, body),
  )
}

// Legende ou mention discrete (gris attenue, petite taille).
#let caption-text(body) = {
  text(size: size-caption, fill: lunatech-muted, body)
}

// Metadonnees document (title, author, keywords) : volontairement PAS de helper.
// En Typst 0.11, `set document(...)` doit etre une regle de set au niveau racine
// du document, evaluee avant tout contenu. L'encapsuler dans une fonction qui
// emet du contenu ne fonctionne pas de maniere fiable. On appelle donc
// directement `set document(title: ..., author: "Lunatech", keywords: (...))`
// en tete de report.typ (T-01-09), avec les valeurs lues dans sys.inputs.

// Pastille de libelle coloree (par exemple un niveau ou un effort).
// Renvoie une boite arrondie a fond clair et texte colore.
#let pill(body, color: lunatech-primary) = {
  box(
    fill: color.lighten(80%),
    inset: (x: 8pt, y: 4pt),
    radius: 4pt,
    text(size: size-caption, weight: "medium", fill: color, body),
  )
}
