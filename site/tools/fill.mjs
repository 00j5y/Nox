// Writes the English text of js/words.js into index.html, for readers without JavaScript.
import fs from 'fs';
const src = fs.readFileSync(new URL('../js/words.js', import.meta.url), 'utf8');
const { words } = await import('data:text/javascript,' + encodeURIComponent(src));
const file = new URL('../index.html', import.meta.url);
let n = 0;
const out = fs.readFileSync(file, 'utf8').replace(/(<(\w+)[^>]*\sdata-t="(\w+)"[^>]*>)([\s\S]*?)(<\/\2>)/g, (_, a, tag, k, old, z) => { if (!words[k]) throw Error('no words for ' + k); n++; return a + words[k][0].replaceAll('|', '<br>') + z; });
fs.writeFileSync(file, out); console.log(n, 'texts');
