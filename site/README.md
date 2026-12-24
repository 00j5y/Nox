# Nox website

Live at <https://20ch.github.io/Nox/>. GitHub Pages serves the `gh-pages` branch, a copy of this folder without `tools` and this file.

One short page, no framework and no build step. The Mac in the middle works: wake it, use its dock, drop the picture on its notch. The notch uses the same drawings as the app. English and French, day and night.

Serve this folder and open it:

```sh
python3 -m http.server 8123 --bind 127.0.0.1 --directory site
```

| File | Role |
|---|---|
| `js/words.js` | Every text, in both languages |
| `js/main.js` | The Mac, its dock and the page |
| `js/notch.js` | The live notch |
| `js/song.js`, `js/band.js` | The music, made by the browser. It plays only on demand. The track names are invented |
| `js/data.js` | Drawings of the app. Generated, do not edit |
| `tools/wallpaper.html` | Paints the two wallpapers |

After a change to the drawings of the app:

```sh
cargo run --manifest-path site/tools/export/Cargo.toml > /tmp/nox.json
node site/tools/data.mjs < /tmp/nox.json > site/js/data.js
```

After a change to the English texts, `node site/tools/fill.mjs` copies them into `index.html`, for readers without JavaScript.

The fonts are under the SIL Open Font License, see `fonts/OFL.txt`.
