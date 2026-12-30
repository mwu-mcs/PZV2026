# Präsentation

Folien in Markdown (`slides.md`), mit pandoc nach reveal.js gerendert,
im Look von mcs.ch (Barlow, Petrol-Farben, Logo in `img/`).

```sh
just slides
```

bzw. direkt in diesem Ordner:

```sh
pandoc slides.md -t revealjs -s --slide-level=2 -c style.css -B footer.html \
  -V theme=white -V slideNumber="'c/t'" -V transition=slide -o slides.html
```

`slides.html` im Browser öffnen (reveal.js und die Schrift werden vom CDN
geladen). `S` öffnet die Sprechernotizen, `O` die Übersicht.
