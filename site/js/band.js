import { compose } from './song.js';
onmessage = e => { const s = compose(e.data); postMessage(s, [s.L.buffer, s.R.buffer]); };
