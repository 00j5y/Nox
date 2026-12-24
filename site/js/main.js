import { Sky } from './sky.js';
import { Notch, CARDS, CLOSED } from './notch.js';
import { words, LYRICS } from './words.js';

const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const cl = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const mix = (a, b, t) => a + (b - a) * t;
const ease = x => (x = cl(x), x * x * (3 - 2 * x));
const out3 = x => 1 - (1 - cl(x)) ** 3;
const out5 = x => 1 - (1 - cl(x)) ** 5;
const span = (x, a, b) => cl((x - a) / (b - a));
const two = n => String(Math.floor(n)).padStart(2, '0');
const calmly = matchMedia('(prefers-reduced-motion: reduce)');
const root = document.documentElement;
const style = (el, k, v) => { const m = el._s ||= {}; if (m[k] !== v) { m[k] = v; el.style[k] = v; } };
const fade = (el, o) => { o = Math.round(cl(o) * 1000) / 1000; style(el, 'opacity', o); style(el, 'visibility', o ? '' : 'hidden'); };
const move = (el, x, y, more = '') => style(el, 'transform', `translate3d(${x.toFixed(2)}px,${y.toFixed(2)}px,0)${more}`);

/* ---------- words ---------- */
let lang = 0;
try { lang = +(localStorage.lang ?? (navigator.language.startsWith('fr') ? 1 : 0)); } catch { lang = navigator.language.startsWith('fr') ? 1 : 0; }
const say = k => words[k][lang];
// Each word gets a small window that it rises through.
function split(el) {
  const list = [];
  for (const n of [...el.childNodes]) {
    if (n.nodeType !== 3) continue;
    const f = document.createDocumentFragment();
    n.textContent.split(/(\s+)/).forEach(t => {
      if (!t.trim()) { if (t) f.append(' '); return; }
      const w = document.createElement('span'), i = document.createElement('span');
      w.className = 'w'; i.textContent = t; w.append(i); f.append(w); list.push(i);
    });
    n.replaceWith(f);
  }
  if (list.length) el._w = list;
}
function rise(el, p, gone = 0) {
  fade(el, p <= 0 ? 0 : 1 - ease(gone));
  const list = el._w || [], n = list.length;
  list.forEach((w, i) => move(w, 0, 0, ` translateY(${calmly.matches ? 0 : ((1 - out5(p * (1 + n * .16) - i * .16)) * 125).toFixed(1)}%)`));
}
let hops = [], ticks = [], ready = false;
function speak() {
  root.lang = lang ? 'fr' : 'en'; document.title = say('title');
  $('#lang').textContent = lang ? 'EN' : 'FR'; $('#lang').ariaLabel = lang ? 'English' : 'Français';
  for (const el of $$('[data-t]')) {
    if (el.id === 'saga') el.innerHTML = say('wake').split('|').map(l => `<span class="line">${l.split(' ').map(w => `<span class="word">${w}</span>`).join(' ')}</span>`).join('');
    else el.innerHTML = say(el.dataset.t);
  }
  $$('.pin h2,.pin h3,.tag').forEach(split);
  stay = $('#stay'); playing(notch?.song.playing);
}

/* ---------- the night, scene by scene (lengths in screens) ---------- */
const SCENES = [['hero', 1.7], ['wake', 2.6], ['beside', 6], ['cards', 5.4], ['music', 4.2], ['code', 2.8], ['light', 4.6], ['more', 2.8], ['privacy', 2.4], ['dawn', 3]];
const at = {}; let END = 0;
for (const [k, n] of SCENES) { at[k] = END; END += n; }
const pin = Object.fromEntries(SCENES.map(([k]) => [k, $(`#${k} .pin`)]));
const parts = Object.fromEntries(SCENES.map(([k]) => [k, [...pin[k].querySelectorAll('[data-e]')]]));
let stay;
let W = 0, H = 0, tall = false, cover = { x: 0, y: 0, s: 0 }, mark = { x: 0, y: 0, r: 0 }, points = [], track = [], facts = null;

const LILAC = [.62, .48, 1], MINT = [.36, .92, .74], PEACH = [1, .62, .38], ROSE = [.95, .42, .72], CORAL = [1, .55, .40], SEA = [.30, .80, .86], SILVER = [.72, .70, .95];
const night = { c1: [.30, .21, .66], c2: [.13, .29, .66], c3: [.47, .20, .56] };
const warm = { c1: [.52, .20, .50], c2: [.30, .19, .62], c3: [.72, .30, .28] };
const sea = { c1: [.06, .40, .46], c2: [.09, .24, .56], c3: [.10, .46, .40] };
const deep = { c1: [.20, .15, .46], c2: [.08, .17, .44], c3: [.28, .12, .38] };
const coral = { c1: [.27, .15, .42], c2: [.15, .18, .48], c3: [.58, .24, .18] };

const NEWS = [['face', 'pods', 1324, MINT], ['face', 'volume', 1340, SILVER], ['wing', 'charging', 1367, MINT], ['wing', 'focus', 1395, LILAC], ['wing', 'duo', 1411, ROSE], ['wing', 'focus', 1432, PEACH], ['face', 'low', 1480, PEACH]];
const NEWS0 = .72, NEWS1 = .74, CARD0 = .62, CARD1 = .78;

function plan() {
  const s = Math.min(W, H), b = at.beside, c = at.cards, m = at.music, k = at.code, l = at.light, o = at.more, p = at.privacy, d = at.dawn;
  const side = tall ? { x: .77 * W, y: .54 * H, r: .15 * W } : { x: .77 * W, y: .63 * H, r: .155 * H };
  const horizon = tall ? { x: .5 * W, y: H * .80 + W * .95, r: W * .95 } : { x: .5 * W, y: H * .80 + W * .60, r: W * .60 };
  const sun = { x: cover.x, y: cover.y - cover.s * .04, r: cover.s * .19 };
  const keys = [
    [0, { ...mark, op: 1, moon: 0, sun: 0, rim: .22, cut: 1, ph: 0, up: 1, lum: .30, aurora: 1, stars: 1, dark: 0, col: LILAC, min: 1301, ...night }],
    [.62, { ...mark }],
    [at.wake + .1, { x: hops[0]?.x ?? W * .2, y: (hops[0]?.y ?? H * .4), r: s * .016, rim: 1, lum: .5, aurora: .55, min: 1304 }],
    [at.wake + 2.2, { x: hops.at(-1)?.x ?? W / 2, y: hops.at(-1)?.y ?? H / 2, aurora: .62, min: 1317 }], [at.wake + 2.36, { min: 1318 }],
    [b + .32, { ...side, rim: .25, lum: .42, aurora: .95, col: LILAC, min: 1321 }],
  ];
  NEWS.forEach(([, , min, col], i) => keys.push([b + NEWS0 + i * NEWS1 + .20, { ...side, y: side.y + (i % 2 ? -.02 : .02) * H, col, min, rim: .42, c1: mixc(night.c1, col, .22), c3: mixc(night.c3, col, .26) }], [b + NEWS0 + (i + 1) * NEWS1 - .12, { min: min + 4 }]));
  keys.push([c - .1, { ...side, min: 1486, rim: .3 }], [c + .5, { ...horizon, moon: 1, cut: 0, rim: 0, lum: .34, ph: -1.75, up: .4, col: LILAC, aurora: .75, min: 1500, ...night }]);
  [-1.45, -.9, -.35, .3, .85, 1.4].forEach((ph, i) => keys.push([c + CARD0 + (i + .32) * CARD1, { ph, col: [LILAC, LILAC, PEACH, MINT, MINT, PEACH][i], min: 1510 + i * 12 }], [c + CARD0 + (i + .72) * CARD1, { min: 1514 + i * 12 }]));
  keys.push([m - .05, { ...horizon, min: 1580 }], [m + .62, { ...sun, moon: 0, sun: 1, rim: .75, lum: .8, col: PEACH, aurora: 1.05, min: 1586, ...warm }], [m + 2.05, { ...sun }],
    [m + 2.55, { col: SEA, ...sea, min: 1600 }], [m + 3.8, { min: 1622 }],
    [k + .45, { x: tall ? W * .80 : W * .80, y: tall ? H * .495 : H * .235, r: tall ? W * .10 : H * .10, sun: 0, moon: 1, rim: 0, ph: -1.0, lum: .5, col: CORAL, aurora: .8, min: 1632, ...coral }], [l - .4, { min: 1640 }],
    [l + .3, { y: -H * .2, op: 0, aurora: .28, min: 1650, ...deep }], [l + 2.75, { x: W / 2, y: H * .40, r: 2, op: 0, moon: 0, cut: 1, up: 1, rim: .8, col: LILAC, min: 1690 }],
    [l + 3.35, { r: tall ? W * .15 : H * .155, y: tall ? H * .27 : H * .37, op: 1, rim: .5, lum: .55, aurora: .8, ...night }], [o - .25, { min: 1715 }],
    [o + .45, { x: points[0].x, y: points[0].y, r: s * .014, rim: 1, lum: .5, aurora: .62, min: 1722 }], [o + 2.45, { min: 1750 }],
    [p + .5, { x: W / 2, y: tall ? H * .25 : H * .37, r: tall ? W * .2 : H * .175, moon: 0, cut: 0, rim: 1, lum: .55, up: -.6, col: SILVER, aurora: .26, min: 1770, ...deep }], [p + 2.1, { col: LILAC, min: 1790 }],
    [d + .2, { cut: 1, rim: .6, col: PEACH, aurora: .8, min: 1802, ...night }], [d + 1.0, { y: 18, r: 10, min: 1830 }], [d + 1.12, { y: -30, r: 6, op: 0 }], [d + 2.8, { min: 1842 }], [999, {}]);
  let last = {}; track = keys.map(([t, v]) => [t, last = { ...last, ...v }]);
}
const mixc = (a, b, t) => a.map((v, i) => mix(v, b[i], t));
function state(s) {
  let i = 0; while (i < track.length - 2 && track[i + 1][0] <= s) i++;
  const [a, A] = track[i], [b, B] = track[i + 1], t = ease((s - a) / (b - a)), o = {};
  for (const k in A) o[k] = Array.isArray(A[k]) ? mixc(A[k], B[k], t) : mix(A[k], B[k], t);
  // Sizes change by ratio, so a zoom never seems to brake.
  o.r = Math.exp(mix(Math.log(Math.max(A.r, 1)), Math.log(Math.max(B.r, 1)), t));
  return o;
}

/* ---------- engine ---------- */
const notch = new Notch($('#notch'));
let sky = null;
try { sky = new Sky($('#sky')); } catch { root.classList.add('nogl'); }
$('#sky').addEventListener('webglcontextlost', e => e.preventDefault());
$('#sky').addEventListener('webglcontextrestored', () => sky?.build());

const box = el => { let x = 0, y = 0, e = el; while (e && !e.classList.contains('pin')) { x += e.offsetLeft; y += e.offsetTop; e = e.offsetParent; } return { x, y, w: el.offsetWidth, h: el.offsetHeight }; };
function measure() {
  W = root.clientWidth; const h = pin.hero.clientHeight;
  tall = matchMedia('(max-width:760px),(max-aspect-ratio:1/1)').matches; H = h;
  root.style.setProperty('--vh', H + 'px');
  const dpr = Math.min(devicePixelRatio || 1, 2);
  sky?.resize(W, Math.max(H, innerHeight, $('#sky').clientHeight), dpr);
  notch.resize(W, Math.min(H, 560), dpr);
  // where the O of the wordmark is
  const w = tall ? W * .84 : Math.min(W * .78, 1040, H * 1.22), u = w / 460;
  mark = { x: W / 2 - w / 2 + 244.5 * u, y: H * .43, r: 74 * u };
  const c = $('#cover'); cover = { s: c.offsetWidth, x: c.offsetLeft + c.offsetWidth / 2, y: c.offsetTop + c.offsetHeight / 2 };
  // words of the story
  const saga = $('#saga'), top = saga.offsetTop - saga.offsetHeight / 2;
  hops = [...saga.querySelectorAll('.word')].map(e => ({ e, x: saga.offsetLeft + e.offsetLeft + e.offsetWidth / 2, y: top + e.offsetTop + e.offsetHeight * .1 }));
  // the constellation
  points = (tall ? [[.1, .27], [.2, .385], [.09, .5], [.21, .615], [.1, .73], [.2, .845]] : [[.12, .56], [.27, .70], [.42, .50], [.58, .71], [.73, .53], [.88, .67]]).map(([x, y]) => ({ x: x * W, y: y * H }));
  $$('#points li').forEach((li, i) => { const p = points[i]; if (tall) Object.assign(li.style, { left: W * .27 + 'px', top: p.y - 13 + 'px' }); else Object.assign(li.style, { left: p.x - li.offsetWidth / 2 + 'px', top: (i % 2 ? p.y + 26 : p.y - 26 - li.offsetHeight) + 'px' }); });
  const path = $('#lines path'); path.setAttribute('d', 'M' + points.map(p => p.x + ' ' + p.y).join('L'));
  path._n = path.getTotalLength(); path.style.strokeDasharray = path._n;
  const wide = 11 * 60 * 6.4; $('#ruler').style.width = wide + 'px';
  if (!ticks.length) { ticks = Array.from({ length: 45 }, (_, i) => { const b = document.createElement('b'), m = 1260 + i * 15; b.textContent = `${two(m / 60 % 24)}:${two(m % 60)}`; b.style.left = i * 96 + 'px'; $('#ruler').append(b); return b; }); }
  $('#ruler').style.width = 45 * 96 + 'px';
  lines = [...$$('#lyrics p')].map(e => ({ e, y: e.offsetTop, h: e.offsetHeight })); lyricsH = $('#lyrics').offsetHeight;
  playY = H * .955 - box($('#play')).y - $('#play').offsetHeight; boxes++; still = 0;
  plan(); ready = true;
}
let lines = [], lyricsH = 0, playY = 0, boxes = 0;
notch.art = ['dusk', 'tide'].map(n => Object.assign(new Image(), { src: `img/${n}.jpg` }));
$('#lyrics div').innerHTML = LYRICS.map(t => `<p>${t}</p>`).join('');

/* ---------- small things ---------- */
const PH = [-1.45, -.9, -.35, .3, .85, 1.4];
PH.forEach((ph, i) => {
  const b = document.createElement('button'), k = Math.cos(ph) * 9, lit = ph < 0 ? 0 : 1;
  b.type = 'button'; b.ariaLabel = CARDS[i];
  b.innerHTML = `<svg viewBox="0 0 22 22"><circle cx="11" cy="11" r="9.4" fill="#0b0914" fill-opacity=".6" stroke="#fff" stroke-opacity=".5"/><path fill="#efeaff" d="M11 2A9 9 0 0 ${lit} 11 20A${Math.abs(k).toFixed(2)} 9 0 0 ${lit} 11 2Z"/></svg>`;
  b.onclick = () => go(at.cards + CARD0 + (i + .5) * CARD1); $('#phases').append(b);
});
const moons = $$('#phases button');
function go(s, how = 'smooth') { scrollTo({ top: s * H, behavior: calmly.matches ? 'instant' : how }); }
const stops = { beside: () => at.beside + .4, cards: () => at.cards + .5, music: () => at.music + .95, light: () => at.light + 1.5, privacy: () => at.privacy + .95 };
$$('[data-go]').forEach(a => a.onclick = e => { const f = stops[a.dataset.go]; e.preventDefault(); f ? go(f()) : $('#install').scrollIntoView({ behavior: calmly.matches ? 'instant' : 'smooth' }); });
$('#bar .name').onclick = $('#again').onclick = e => { e.preventDefault(); scrollTo({ top: 0, behavior: 'instant' }); intro = 0; };
$('#lang').onclick = () => { lang = 1 - lang; try { localStorage.lang = lang; } catch { /* private window */ } speak(); measure(); };

let audio = null, band = null, songFrom = 0;
function playing(on) { const b = $('#play'); b.textContent = say(on ? 'pause' : 'play'); b.setAttribute('aria-pressed', !!on); }
async function toggleSong() {
  const S = notch.song; S.playing = !S.playing; songFrom = clockNow - (S.playing ? S.at : 0); playing(S.playing);
  if (!S.playing) { audio?.suspend(); return; }
  if (audio) { audio.resume(); return; }
  try {
    audio = new AudioContext(); const rate = audio.sampleRate;
    const w = new Worker(new URL('./band.js', import.meta.url), { type: 'module' });
    w.onmessage = ({ data }) => {
      w.terminate(); band = { levels: data.levels, from: clockNow };
      const b = audio.createBuffer(2, data.L.length, rate); b.copyToChannel(data.L, 0); b.copyToChannel(data.R, 1);
      const s = audio.createBufferSource(), g = audio.createGain(); s.buffer = b; s.loop = true; g.gain.setValueAtTime(0, audio.currentTime); g.gain.linearRampToValueAtTime(.75, audio.currentTime + .5); s.connect(g).connect(audio.destination); s.start();
    };
    w.postMessage(rate);
  } catch { /* no sound here: the lyrics still move */ }
}
$('#play').onclick = toggleSong;
notch.level = i => {
  if (band && notch.song.playing) { const l = band.levels[i]; return l[Math.floor(((clockNow - band.from) % 20) * 50) % l.length]; }
  if (calmly.matches) return .5;
  const t = clockNow; return .2 + .7 * Math.abs(Math.sin(t * (2.1 + i * .7) + i * 1.9) * Math.sin(t * (1.3 + i * .31) + i));
};

/* ---------- the pointer ---------- */
const mouse = { x: -999, y: -999, nx: 0, ny: 0 }, tilt = [0, 0];
let held = null, page = 'today', ring = { t: -9 }, clockNow = 0;
const free = () => S < at.beside - .2 || S > at.dawn + 1.2 || (S > at.code && S < at.code + .3);
const inCards = () => S > at.cards + .2 && S < at.music - .1;
addEventListener('pointermove', e => { mouse.x = e.clientX; mouse.y = e.clientY; mouse.nx = e.clientX / W * 2 - 1; mouse.ny = e.clientY / H * 2 - 1; if (e.pointerType === 'touch') return; const h = notch.hit(mouse.x, mouse.y); style(root, 'cursor', h && (h.act != null || h.page || h.title || h.seek != null) ? 'pointer' : ''); });
root.addEventListener('pointerleave', () => { mouse.x = mouse.y = -999; });
addEventListener('click', e => {
  if (e.target.closest('a,button')) return;
  const h = notch.hit(e.clientX, e.clientY);
  if (!h) { if (Math.hypot(e.clientX - orb.x, e.clientY - orb.y) < orb.r * 1.1) ring.t = clockNow; return; }
  notch.press.s = -1.6;
  if (notch.kind !== 'face') { held = 'today'; heldUntil = clockNow + 4; return; }
  if (h.page) return turn(h.page);
  if (h.title) return turn(CARDS[(CARDS.indexOf(notch.key) + 1) % 6]);
  if (h.seek != null) { const s = notch.song; s.at = h.seek * s.length; songFrom = clockNow - s.at; seeked = s.playing; return; }
  const k = notch.key, F = notch.focus, X = notch.watch;
  if (h.act === 'play') toggleSong();
  if (h.act === 'next' || h.act === 'prev') { const s = notch.song; const a = s.title === 'Violet Hours'; s.title = a ? 'Lunar Tide' : 'Violet Hours'; picked = s.title; }
  if (k === 'focus') { if (h.act === 0) { F.spent = 0; F.from = null; } if (h.act === 1) notch.toggle(F); if (h.act === 2) F.length += 60; }
  if (k === 'watch') { if (h.act === 0) { X.spent = 0; X.from = null; } if (h.act === 1) notch.toggle(X); if (h.act === 2) turn('focus'); }
  if (k === 'today') { if (h.act === 0) { if (X.from == null) notch.toggle(X); turn('watch'); } if (h.act === 1) { if (F.from == null) { F.spent = 0; notch.toggle(F); } turn('focus'); } if (h.act === 2) turn('music'); }
  if (k === 'agenda') turn(h.act === 2 ? 'focus' : 'today');
  if (k === 'system') turn(['today', 'watch', 'focus'][h.act] || 'today');
});
let heldUntil = 0, seeked = false, picked = null;
function turn(k) { const from = CARDS.indexOf(notch.key), to = CARDS.indexOf(k); page = k; if (inCards()) go(at.cards + CARD0 + (to + .5) * CARD1); else notch.show('face', k, Math.sign(to - from) || 1); }

// drag Nox into Applications
{
  const app = $('#app'), folder = $('#folder'); let from = null;
  const over = () => { const a = app.getBoundingClientRect(), b = folder.getBoundingClientRect(); return Math.abs(a.x - b.x) < 70 && Math.abs(a.y - b.y) < 70; };
  app.addEventListener('pointerdown', e => { from = [e.clientX, e.clientY]; app.setPointerCapture(e.pointerId); app.style.transition = 'none'; e.preventDefault(); });
  app.addEventListener('pointermove', e => { if (!from) return; app.style.transform = `translate(${e.clientX - from[0]}px,${e.clientY - from[1]}px) scale(1.06)`; folder.classList.toggle('over', over()); });
  const end = () => {
    if (!from) return; from = null; const ok = over(); folder.classList.remove('over');
    app.style.transition = 'transform .5s cubic-bezier(.2,1.3,.4,1),opacity .3s';
    if (ok) { app.style.opacity = 0; $('#say').innerHTML = say('dropped'); notch.press.s = -2; setTimeout(() => { app.style.transition = 'opacity .5s'; app.style.transform = ''; app.style.opacity = 1; }, 700); } else app.style.transform = '';
  };
  app.addEventListener('pointerup', end); app.addEventListener('pointercancel', end);
}

/* ---------- one frame ---------- */
let S = 0, orb = { x: 0, y: 0, r: 0 }, intro = 0, before = 0, lastNews = -2, zoom = 1, slow = 0, started = 0, still = 0, day = 0;
const born = performance.now();
const dates = () => { const d = new Date(), l = 'en-GB'; notch.day = d.toLocaleDateString(l, { weekday: 'long' }); notch.date = d.toLocaleDateString(l, { day: 'numeric', month: 'long' }); };
const visible = (k, a = 0, b = 0) => { const n = SCENES.find(s => s[0] === k)[1], on = S >= at[k] - a && S < at[k] + n + b; style(pin[k], 'visibility', on ? 'visible' : 'hidden'); return on; };

function frame(ms) {
  requestAnimationFrame(frame);
  if (!ready) return;
  const now = ms / 1000, dt = Math.min(.05, before ? now - before : .016); clockNow = now;
  // Slow graphics get fewer pixels, never fewer pictures.
  if (sky && before && now - before < .2) { slow = mix(slow, now - before, .04); if (now - started > 1.5 && slow > .0235 && sky.quality > .42) { sky.quality *= .82; started = now; measure.call(); slow = .016; } }
  before = now; if (!started) started = now;
  const goal = scrollY / H; S = calmly.matches ? goal : Math.abs(goal - S) > 6 ? goal : mix(S, goal, 1 - Math.exp(-dt * 8.5)); if (Math.abs(goal - S) < .0002) S = goal;
  if (goal > .45 && intro < 5) intro = 9; intro += dt; if (calmly.matches) intro = 9;
  tilt[0] = mix(tilt[0], cl(mouse.x < -900 ? 0 : mouse.nx, -1, 1), 1 - Math.exp(-dt * 4)); tilt[1] = mix(tilt[1], cl(mouse.y < -900 ? 0 : -mouse.ny, -1, 1), 1 - Math.exp(-dt * 4));

  const k = state(S), t = n => S - at[n];
  const v = { time: now, stars: k.stars, drift: [tilt[0] * .008 + S * .012, tilt[1] * .008 - S * .035], gather: 0, zoom: 1, others: 1, merge: 0, twelve: 1, grid: [W / 2, H * .42], level: 0, ring: 0, dawn: 0 };
  orb = { x: k.x, y: k.y, r: k.r, op: k.op };
  let light = k.lum, hole = 9e5, edge = 0, glow = .16, glowC = LILAC;

  /* 1. dusk, and the night that pours out */
  if (visible('hero')) {
    const p = t('hero'), i = intro, far = Math.hypot(W / 2, H) * 1.12;
    const pour = span(i, .9, 3.5), g = pour ** 2.6 * (1.9 - .9 * pour);
    if (pour < 1) { hole = 8 + far * g; edge = Math.sin(Math.PI * cl(pour * 1.02)) ** .5 * 1.05; if (i < .9) hole = 0; }
    glow = .16 + .7 * Math.exp(-((i - 2.6) ** 2) * 1.2);
    const drop = span(i, 2.3, 3.9);
    if (drop < 1) {
      const b = drop < .62 ? (drop / .62) ** 2 : 1 + Math.exp(-(drop - .62) * 11) * Math.sin((drop - .62) * 25) * .075;
      orb.y = mix(8, orb.y, b); orb.r *= mix(.12, 1, ease(drop * 1.25)); orb.op = span(drop, 0, .06); light *= orb.op;
    }
    const go_ = ease(span(p, .05, .85)), l = $('#mn'), r = $('#mx'), a = out5(span(i, 3.0, 4.3)), b = out5(span(i, 3.12, 4.42)), off = 1 - span(p, .3, .85);
    style(l, 'opacity', a * off); style(r, 'opacity', b * off);
    style(l, 'transform', `translateX(${(-go_ * 170 + (1 - a) * 116).toFixed(2)}px)`); style(r, 'transform', `translateX(${(go_ * 170 - (1 - b) * 102).toFixed(2)}px)`);
    const tag = $('.tag'); rise(tag, span(i, 3.7, 5), span(p, .1, .5));
    [['.low .sub', 4.2], ['.low .act', 4.4], ['.low .fine', 4.6], ['.hint', 5.2]].forEach(([q, d], n) => { const e = $(q), x = out3(span(i, d, d + .9)); fade(e, x * (1 - span(p, .06 + n * .02, .42))); move(e, 0, (1 - x) * 18 - (n > 2 ? p * 90 : 0)); }); move($('.low'), 0, -p * 90);
    orb.x += tilt[0] * 9 * (1 - go_); orb.y -= tilt[1] * 7 * (1 - go_);
  }

  /* 2. the orb reads the story, one word at a time */
  if (visible('wake', .55)) {
    const p = t('wake'), a = .1, b = 2.22, u = span(p, a, b) * hops.length, i = Math.min(hops.length - 1, Math.floor(u)), f = u - i, leave = span(p, 2.32, 2.6);
    if (p > a && p < b + .1) {
      const A = hops[Math.max(0, i - 1)], B = hops[i], j = ease(span(f, 0, .62)), first = i === 0;
      const line = !first && B.y !== A.y;
      orb.x = first ? B.x : mix(A.x, B.x, j); orb.y = first ? B.y - Math.sin(Math.PI * j) * 20 : mix(A.y, B.y, j) - Math.sin(Math.PI * j) * (line ? H * .035 : 12 + Math.abs(B.x - A.x) * .16);
      if (j >= 1) orb.y += Math.sin(span(f, .62, 1) * Math.PI) * 5;
    }
    const enter = ease(span(p, -.5, .1));
    hops.forEach((h, n) => { const on = span(u, n + .3, n + .75); style(h.e, 'opacity', (((.13 + .87 * on) * enter) * (1 - leave)).toFixed(3)); });
    glow += 1.1 * Math.exp(-((u - 5) ** 2) / 5) + 1.2 * Math.exp(-((u - hops.length + 1) ** 2) / 6);
    move($('#saga'), 0, -leave * 40, ' translateY(-50%)');
  }

  /* what the notch shows: the page first, the reader when the page rests */
  let want = null, z = 1, bubbles = false;

  /* 3. beside the camera */
  if (visible('beside', .3)) {
    const p = t('beside'), e = (p - NEWS0) / NEWS1, n = cl(Math.floor(e), -1, 6), f = e - n;
    parts.beside.forEach((el, i) => {
      const a = i === 0 ? span(p, -.05, .4) : span(e - (i - 1), .06, .5), b = i === 0 ? span(e, -.12, .05) : span(e - (i - 1), i === 7 ? 1.05 : .9, i === 7 ? 1.3 : 1.05);
      rise(el.children[0], a, b); fade(el.children[1], span(a, .35, .8) * (1 - b)); move(el, 0, -ease(b) * 34 + (1 - out3(a)) * 14); style(el, 'visibility', a > 0 && b < 1 ? 'inherit' : 'hidden');
    });
    z = mix(1, tall ? Math.min(1.14, W * .96 / 372) : cl(Math.min(W * .64 / 372, H * .36 / 115), 1, 2.7), ease(span(p, .1, .62)) * (1 - ease(span(p, 5.75, 6))) );
    if (n >= 0 && e < 7.05) {
      want = NEWS[n]; bubbles = n === 5 && f > .14 && f < .93;
      if (tall && n === 5) z *= .78;
      if (n === 1) notch.volume = mix(.28, .84, ease(span(f, .15, .85)));
      if (n === 1) { orb.r *= .8 + .4 * notch.volume; light *= .5 + notch.volume; }
    }
    if (n !== lastNews) { if (n >= 0 && lastNews > -2 && Math.abs(n - lastNews) === 1) ring.t = now; lastNews = n; }
    const r = $('.ruler'); fade(r, span(p, .2, .6) * (1 - span(p, 5.7, 6))); move($('#ruler'), W / 2 - (k.min - 1260) * 6.4, 0);
  } else lastNews = -2;

  /* 4. six cards, six phases of the moon */
  if (visible('cards', .1)) {
    const p = t('cards'), e = (p - CARD0) / CARD1, n = cl(Math.floor(e), -1, 5);
    parts.cards.forEach((el, i) => {
      const a = i === 0 ? span(p, .05, .5) : span(e - (i - 1), .04, .46), b = i === 0 ? span(e, -.14, .04) : span(e - (i - 1), .9, 1.05);
      rise(el.children[0], a, b); fade(el.children[1], span(a, .35, .8) * (1 - b)); style(el, 'visibility', a > 0 && b < 1 ? 'inherit' : 'hidden');
    });
    const big = tall ? W * .97 / 372 : cl(Math.min(W * .62 / 372, H * .47 / 189), 1, 2.6);
    z = mix(1, big, ease(span(p, 0, .5))); if (p > 4.9) z = mix(big, tall ? big : Math.min(1.35, big), ease(span(p, 5, 5.4)));
    if (p > .12) { const c = n < 0 ? 'today' : CARDS[n]; want = ['face', c]; page = c; }
    fade($('#phases'), span(p, .4, .7) * (1 - span(p, 5.15, 5.4))); moons.forEach((m, i) => { if (m._on !== (i === n)) { m._on = i === n; m.setAttribute('aria-current', i === n); } });
  }

  /* 5. music */
  if (visible('music', 0, .35)) {
    const p = t('music'), big = tall ? W * .97 / 372 : 1.35, s = notch.song, gone = span(p, 3.75, 4.25);
    z = mix(big, 1, ease(span(p, 3.8, 4.2))); if (p < 4.05) want = ['face', 'music'];
    const show = ease(span(p, .5, .95)), flip = ease(span(p, 2.15, 2.75)), c = $('#cover');
    fade(c, show * (1 - gone)); move(c, 0, -gone * 60, ` scale(${(.94 + .06 * show).toFixed(4)})`);
    move($('.disc'), 0, 0, ` rotateY(${(flip * 180 + tilt[0] * 7 + Math.sin(now * .5) * 2.5).toFixed(2)}deg) rotateX(${(tilt[1] * 6 + Math.sin(now * .37) * 1.5).toFixed(2)}deg)`);
    if (p > .95) { orb.op = span(p, 4.18, 4.55); orb.lit = 1; light *= 1 + .15 * span(p, .95, 1.2) * (1 - span(p, 4, 4.5)); }
    if (!picked) s.title = p > 2.4 ? 'Lunar Tide' : 'Violet Hours';
    if (!s.playing) { s.at = p > 2.4 ? 41 + 26 * span(p, 2.4, 3.5) : 58 + 34 * span(p, .75, 2.4); songFrom = now - s.at; } else s.at = (now - songFrom) % s.length;
    const say_ = span(p, .55, 1.05), away = span(p, 1.35, 1.6), txt = $('.song'), h = txt.children; rise(h[0], say_, away);
    for (let i = 1; i < h.length; i++) { const back = i > 1 && !tall ? 0 : away; fade(h[i], span(say_, .25 + i * .1, .7 + i * .1) * (1 - Math.max(back, gone))); }
    if (!tall) { move(h[2], 0, ease(away) * playY); fade(h[3], span(say_, .55, 1) * (1 - away)); }
    const ly = $('#lyrics'); fade(ly, span(p, 1.55, 1.85) * (1 - gone));
    const second = s.title === 'Lunar Tide', beat = Math.floor((now - songFrom) / 5), i = s.playing ? (second ? 5 + beat % 4 : beat % 5) : second ? 5 + Math.min(3, Math.floor(span(p, 2.4, 3.5) * 4)) : Math.min(4, Math.floor(span(p, 1.45, 2.4) * 5));
    if (lines[i]) { const y = lines[i].y + lines[i].h / 2 - lyricsH * .42; lyr = lyr == null || calmly.matches ? y : mix(lyr, y, 1 - Math.exp(-dt * 6)); move($('#lyrics div'), 0, -lyr); lines.forEach((l, n) => { if (l.on !== (n === i)) { l.on = n === i; l.e.classList.toggle('on', l.on); } }); }
    v.level = s.playing ? notch.level(0) * .8 : .12;
  } else if (notch.song.playing) notch.song.at = (now - songFrom) % notch.song.length;

  /* 6. three in the morning */
  if (visible('code', .1, .1)) {
    const p = t('code'), a = span(p, .1, .6), b = span(p, 2.45, 2.8), w = $('.words'), m = $('#term');
    rise(w.children[0], a, b); fade(w.children[1], span(a, .4, .9) * (1 - b));
    fade(m, ease(span(p, .15, .55)) * (1 - b)); move(m, 0, (1 - out3(span(p, .15, .7))) * 90 - b * 40);
    const ask = say('nNotch') ? (lang ? 'Rends la page des réglages plus lisible' : 'Make the settings page easier to read') : '', n = Math.round(span(p, .45, .85) * ask.length);
    if (m._n !== n + ask) { m._n = n + ask; $('#typed').textContent = ask.slice(0, n); }
    $$('#term [data-l]').forEach((l, i) => fade(l, span(p, .95 + i * .15, 1.02 + i * .15)));
    z = mix(1, tall ? 1.02 : 1.75, ease(span(p, .2, .7)) * (1 - ease(span(p, 2.5, 2.8))));
    if (p > .86 && p < 1.88) want = ['wing', 'claude']; else if (p >= 1.88 && p < 2.6) want = ['face', 'done'];
  }

  /* 7. eight gigabytes of stars */
  if (visible('light')) {
    const p = t('light'), [a, b, c] = parts.light;
    v.gather = ease(span(p, .05, 1.0)); if (p > 4.35) v.gather = 0;
    v.zoom = Math.exp(Math.log(tall ? 20 : 15) * ease(span(p, 1.75, 2.55))); v.others = 1 - ease(span(p, 2.25, 2.75)); v.merge = ease(span(p, 3.0, 3.4)); v.grid = [W / 2, mix(H * .41, orb.y, v.merge)];
    v.twelve = (1 + .8 * span(p, 1.5, 2)) * (1 - span(p, 3.3, 3.5)); if (p > 3.55) v.gather = 0;
    v.stars *= 1 - .55 * span(p, .9, 1.6) * (1 - span(p, 3.4, 4));
    if (p > 1.5 && p < 3.25) glow = .04;
    const go2 = (el, x, y) => { rise(el.children[0], x, y); fade(el.children[1], span(x, .35, .8) * (1 - y)); style(el, 'visibility', x > 0 && y < 1 ? 'inherit' : 'hidden'); };
    go2(a, span(p, .35, .85), span(p, 1.7, 1.95)); go2(b, span(p, 2.2, 2.7), span(p, 3.0, 3.2));
    [...c.children].forEach((e, i) => { const x = span(p, 3.3 + i * .09, 3.7 + i * .09), y = span(p, 4.35, 4.6); fade(e, out3(x) * (1 - y)); move(e, 0, (1 - out5(x)) * 46 - y * 30); });
    if (p > 3.36 && p < 3.4 && now - ring.t > 1.5) ring.t = now;
  }

  /* 8. a constellation */
  if (visible('more', .1, .1)) {
    const p = t('more'), a = span(p, .1, .5), b = span(p, 2.5, 2.8), u = span(p, .45, 2.1), line = $('#lines path');
    rise($('#more h2'), a, b);
    // the line is as long as the way of the orb
    let len = 0, all = 0; const q = u * 5, seg = Math.min(4, Math.floor(q)), f = ease(q - seg);
    for (let i = 0; i < 5; i++) { const d = Math.hypot(points[i + 1].x - points[i].x, points[i + 1].y - points[i].y); all += d; if (i < seg) len += d; else if (i === seg) len += d * f; }
    if (p >= .45 && p < 2.45) { orb.x = mix(points[seg].x, points[seg + 1].x, f); orb.y = mix(points[seg].y, points[seg + 1].y, f); }
    style(line, 'strokeDashoffset', (path_n() - len).toFixed(1)); fade($('#lines'), 1 - b);
    $$('#points li').forEach((li, i) => { const x = span(q + (p > .45 ? .22 : -1), i, i + .4); fade(li, x * (1 - b)); move(li, 0, (1 - out3(x)) * 20 - b * 20); });
    v.beads = q;
  }

  /* 9. eclipse */
  if (visible('privacy', .1, .1)) {
    const p = t('privacy'), a = span(p, .2, .75), b = span(p, 2.1, 2.4);
    rise($('#privacy h2'), a, b); $$('.facts p').forEach((e, i) => { const x = span(p, .5 + i * .1, .85 + i * .1); fade(e, x * (1 - b)); move(e, 0, (1 - out3(x)) * 24); });
    z = mix(1, tall ? 1.25 : 2, ease(span(p, .1, .55)) * (1 - ease(span(p, 2, 2.35))));
    if (p > .3 && p < 2) want = ['wing', 'lock']; else if (p >= 2) want = ['wing', 'unlock'];
  }

  /* 10. the night goes home */
  if (t('dawn') > -.1) {
    const p = t('dawn'); visible('dawn', .1, 1.1); v.dawn = p > 0 ? 1 : 0;
    const far = Math.hypot(W / 2, H) * 1.12, q = span(p, .12, 1.12);
    if (q > 0) { hole = far * (1 - q) ** 1.7; edge = Math.sin(Math.PI * q) ** .5 * 1.05; glow = .16 + .7 * Math.sin(Math.PI * q); if (q >= 1) hole = 0; }
    const a = span(p, 1.12, 1.6), b = span(p, 1.98, 2.4), h = pin.dawn.children; rise(h[0], a, b); fade(h[1], span(a, .3, .8) * (1 - b)); move(h[0], 0, -b * 60);
    if (p > 1.15) { want = p < 2.5 ? ['wing', 'watch'] : null; }
    const s = (performance.now() - born) / 1000; if (stay) { const x = `${two(s / 60)}:${two(s % 60)}`; if (stay.textContent !== x) stay.textContent = x; }
    if (p > 1.12 && notch.watch.from == null) { notch.watch.from = now - s; notch.watch.auto = true; }
  } else { style(pin.dawn, 'visibility', 'hidden'); if (notch.watch.auto) { notch.watch.auto = false; notch.watch.from = null; notch.watch.spent = 0; } }
  const bright = (S < .6 && intro < 1.9) || t('dawn') > .52 ? 1 : 0; if (bright !== day) { day = bright; root.classList.toggle('day', S > 1 && !!bright); }

  /* the notch */
  if (!want) {
    const F = notch.focus.from != null, X = notch.watch.from != null, over = notch.hit(mouse.x, mouse.y);
    if (over && free()) { held ||= CARDS.includes(page) ? page : 'today'; heldUntil = now + .35; }
    if (held && now > heldUntil) held = null;
    if (held) want = notch.kind === 'face' && CARDS.includes(notch.key) ? ['face', notch.key] : ['face', held];
    else if (F) { want = ['wing', notch.song.playing ? 'duo' : 'focus']; bubbles = false; }
    else if (X) want = ['wing', 'watch']; else if (notch.song.playing) want = ['wing', 'music']; else want = ['rest'];
    if (held && tall) z = Math.min(1, W * .97 / 372);
  }
  // During the story, clocks run even if nobody started one.
  if (want[1] === 'focus' || want[1] === 'duo') { if (notch.focus.from == null && t('beside') > 0 && t('beside') < 6) { notch.focus.from = now; notch.focus.auto = true; } }
  else if (notch.focus.auto && t('beside') > 6.1) { notch.focus.auto = false; notch.focus.from = null; notch.focus.spent = 508; }
  const from = CARDS.indexOf(notch.key), to = CARDS.indexOf(want[1]); notch.show(want[0], want[1], notch.kind === 'face' && from >= 0 && to >= 0 ? Math.sign(to - from) : 0);
  notch.bubbles(bubbles); notch.calm = calmly.matches; zoom = mix(zoom, z, 1 - Math.exp(-dt * 14)); notch.zoom = zoom;
  const min = Math.floor(k.min + 1e-6) % 1440; notch.hour = `${two(min / 60)}:${two(min % 60)}`; if ($('#hour').textContent !== notch.hour) $('#hour').textContent = notch.hour;
  notch.step(dt, now); notch.draw();
  const room = tall ? 1 - span(notch.size[0], 205, 260) : 1 - span(notch.size[0], W * .28, W * .35);
  fade($('#bar'), Math.min(room, 1 - span(zoom, 1.25, 1.6)));

  /* no star behind the words */
  const h_ = hushed(k); v.words = h_.b; v.hush = h_.a;

  /* the sky */
  const rt = (now - ring.t) / 1.1; v.ring = rt > 0 && rt < 1 ? rt : 0;
  if (sky) {
    const n = notch.size; if (want[0] !== 'rest') glow += .10;
    const l = [Math.sin(k.ph), k.up, Math.cos(k.ph)], q = Math.hypot(...l) || 1;
    Object.assign(v, { aurora: k.aurora, c1: k.c1, c2: k.c2, c3: k.c3, b0: [.028, .022, .055], b1: [.050, .037, .115], glow: [W / 2, n[1] * .6, Math.max(n[0] * .8, 210), glow], glowColor: mixc(glowC, k.col, .6), orb: [orb.x, orb.y, orb.r, orb.op], orbLight: light * (orb.lit || orb.op), orbColor: k.col, hole: [W / 2, 20, hole, edge], moon: k.moon, sun: k.sun, rim: k.rim, cut: k.cut, light: l.map(x => x / q), dark: k.dark, tilt });
    // the still morning costs nothing
    const quiet = v.dawn && hole === 0 && Math.abs(tilt[0] - (frame.t0 || 0)) + Math.abs(tilt[1] - (frame.t1 || 0)) < .002;
    if (!quiet || still < 8) { still = quiet ? still + 1 : 0; frame.t0 = tilt[0]; frame.t1 = tilt[1]; sky.render(v); }
  }
}
// The place of the words on screen, so that stars leave them alone.
const spot = el => { if (el._at !== boxes) { el._at = boxes; const b = box(el); el._b = [b.x, b.y, b.x + b.w, b.y + b.h]; if (el.id === 'saga') { el._b[1] -= b.h / 2; el._b[3] -= b.h / 2; } } return el._b; };
const quietOnes = [...$$('.tale,.card,.sum,.stats,.facts'), $('.words'), $('.song'), $('.low'), $('#saga')];
function hushed() {
  let a = 0, b = [0, 0, 0, 0];
  for (const el of quietOnes) {
    if (el.closest('.pin').style.visibility !== 'visible' || el.style.visibility === 'hidden') continue;
    const o = el.id === 'saga' ? 1 : +(el.children[1] || el).style.opacity || 0, lone = el.children[1]?.style.visibility !== 'hidden';
    if (lone && o > a) { a = o; b = spot(el); }
  }
  if (tall && !a && S > at.more + .3 && S < at.privacy) { a = cl((S - at.more - .3) * 3) * cl((at.privacy - S) * 3); b = [W * .24, points[0].y - 20, W, points[5].y + 60]; }
  return { a, b };
}
let lyr = null; const path_n = () => $('#lines path')._n || 0;

speak(); dates();
if ('scrollRestoration' in history) history.scrollRestoration = 'auto';
const fonts = Promise.all(['560 40px Mona', '600 20px Inter', '400 20px Inter', '500 14px Geist'].map(f => document.fonts.load(f)));
Promise.race([fonts, new Promise(r => setTimeout(r, 2500))]).then(() => { measure(); S = scrollY / H; if (location.hash.length > 1 && at[location.hash.slice(1)]) S = scrollY / H; });
fonts.then(() => ready && measure());
let width = 0; addEventListener('resize', () => { if (innerWidth !== width || !tall) { width = innerWidth; still = 0; measure(); } }); width = innerWidth;
requestAnimationFrame(frame);
