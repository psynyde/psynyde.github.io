// og.typ
#let title = sys.inputs.at("title", default: "How Did I make it")
#let meta  = sys.inputs.at("meta",  default: "2025-06-13")
#let site  = sys.inputs.at("site",  default: "psyny.de")
#let seed  = int(sys.inputs.at("seed", default: "0"))

#let bg    = rgb("#efeee9")
#let ink   = rgb("#171717")
#let muted = rgb("#8d8c86")

#set page(width: 1200pt, height: 630pt, margin: 0pt, fill: bg)
#set text(font: "Inter", fill: ink)

// decoration: concentric rings, cropped by the page edge, position varies per post
#let cx = 820pt + calc.rem(seed, 280) * 1pt
#let cy = -60pt + calc.rem(calc.quo(seed, 280), 200) * 1pt
#for i in range(1, 7) {
  let r = i * 65pt
  place(top + left, dx: cx - r, dy: cy - r,
    circle(radius: r, stroke: 1.5pt + ink.transparentize(78% + i * 3%)))
}

// logo, top-left
#place(top + left, dx: 72pt, dy: 72pt, image("favicon.svg", height: 52pt))

// headline + footer row, anchored bottom-left
#let parts = title.split(": ")
#let head  = parts.first()
#let tail  = parts.slice(1).join(": ")
#let n     = title.clusters().len()
#let size  = if n > 70 { 58pt } else if n > 45 { 72pt } else { 88pt }

#place(bottom + left, dx: 72pt, dy: -64pt, block(width: 940pt)[
  #set par(leading: 0.4em)
  #set text(size: size, weight: "bold", tracking: -0.03em)
  #head
  #if tail != "" [ \ #text(fill: muted, tail) ]
  #v(40pt)
  #set text(font: "JetBrainsMono NF", size: 24pt, weight: "regular", tracking: 0em)
  #text(weight: "bold", site) #h(18pt) #text(fill: muted, meta)
])
