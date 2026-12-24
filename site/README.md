# Nox website

Live at <https://20ch.github.io/Nox/>. GitHub Pages serves the `gh-pages` branch, a copy of this folder without `tools` and this file.

One page, no framework and no build step. One scroll takes you from sunset to sunrise, and the notch at the top is live: it uses the same drawings as the app. English and French.

Serve this folder and open it:

```sh
python3 -m http.server 8123 --bind 127.0.0.1 --directory site
```

| File | Role |
|---|---|
| `js/words.js` | Every text, in both languages |
| `js/main.js` | The scenes and the scroll |
| `js/sky.js` | The sky, in WebGL |
| `js/notch.js` | The live notch |
| `js/song.js` | The music, made by the browser. Track names and lyrics are invented |
| `js/data.js` | Drawings of the app. Generated, do not edit |

After a change to the drawings of the app:

```sh
cargo run --manifest-path site/tools/export/Cargo.toml > /tmp/nox.json
node site/tools/data.mjs < /tmp/nox.json > site/js/data.js
```

After a change to the English texts, `node site/tools/fill.mjs` copies them into `index.html`, for readers without JavaScript.

The fonts are under the SIL Open Font License, see `fonts/OFL.txt`.
