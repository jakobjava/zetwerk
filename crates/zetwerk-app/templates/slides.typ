#set page(paper: "presentation-16-9", margin: (x: 2.5cm, y: 2cm), numbering: "1", number-align: right)
#set text(font: "Source Sans 3", size: 24pt)
#show heading: set text(size: 1.2em)
#show heading.where(level: 1): it => pagebreak(weak: true) + it + v(0.5em)

#align(center + horizon)[
  #text(size: 1.8em, weight: "bold")[‹Title›]

  #v(1em)
  ‹Speaker› \
  #text(size: 0.8em)[‹Where and when›]
]

= ‹First slide›

- ‹A point›
- ‹Another point›

= ‹Second slide›

‹What this slide says.›

= Thank you

‹Questions?›
