// sections/extended_heatmap.typ
// Section carte de chaleur de l'audit etendu (spec 02) : image SVG 6x4 (six
// dimensions x quatre profils) injectee par Rust dans data.extended.heatmap_svg,
// decodee comme le radar et les barres du solo. Libelles lus dans
// data.strings.extended, jetons du theme ivoire et bordeaux. Sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *

#let extended-heatmap(data, brand) = {
  let ext = data.strings.extended
  section-title(ext.heatmap_title)

  text(size: size-body, fill: ink, ext.heatmap_intro)
  v(10pt)

  // La heatmap est un SVG (string) : on la decode en bytes pour image.decode
  // (Typst 0.11), comme les graphiques du rapport solo.
  align(center, image.decode(bytes(data.extended.heatmap_svg), format: "svg", width: 85%))
  v(4pt)
  align(center, caption-text(ext.heatmap_alt))
}
