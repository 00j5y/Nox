import { Notch, CARDS, CLOSED } from './notch.js';
import { words } from './words.js';

const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const root = document.documentElement, mac = $('#mac'), screen = $('.screen'), canvas = $('#notch');
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const cl = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const two = n => String(n).padStart(2, '0');

/* ---------- words ---------- */
let lang = navigator.language.startsWith('fr') ? 1 : 0;
try { lang = +(localStorage.lang ?? lang) ? 1 : 0; } catch { /* private window */ }
const say = k => words[k][lang];
const put = (el, k) => { if (el.dataset.t !== k) { el.dataset.t = k; el.innerHTML = say(k); } };
function speak() {
  root.lang = lang ? 'fr' : 'en'; document.title = say('title');
  $$('[data-t]').forEach(e => { e.innerHTML = say(e.dataset.t); });
  $$('[data-a]').forEach(e => e.setAttribute('aria-label', say(e.dataset.a)));
  time();
}
$('#lang').onclick = () => { lang = 1 - lang; try { localStorage.lang = lang; } catch { /* private window */ } speak(); };

/* ---------- the notch and its time ---------- */
const notch = new Notch(canvas);
notch.art = ['img/dusk.jpg', 'img/tide.jpg'].map(src => Object.assign(new Image(), { src }));
notch.song.playing = false; notch.volume = 0; notch.focus.spent = 0;
function time() {
  const d = new Date(), hour = `${two(d.getHours())}:${two(d.getMinutes())}`, tag = lang ? 'fr-FR' : 'en-GB';
  notch.hour = hour; notch.day = d.toLocaleDateString('en-GB', { weekday: 'long' }); notch.date = d.toLocaleDateString('en-GB', { day: 'numeric', month: 'long' });
  $('#big').textContent = hour; $('#date').textContent = d.toLocaleDateString(tag, { weekday: 'long', day: 'numeric', month: 'long' });
  $('#hour').textContent = `${d.toLocaleDateString(tag, { weekday: 'short' }).replace('.', '')} ${hour}`;
}
let W = 0;
function measure() {
  W = screen.clientWidth; notch.zoom = W > 700 ? cl(W / 850, .95, 1.12) : cl(W * .97 / 372, .7, 1.05);
  notch.resize(W, Math.ceil(205 * notch.zoom), Math.min(3, devicePixelRatio || 1));
}

/* ---------- what it shows ---------- */
let now = 0, locked = true, waking = 0, page = 'today', openTo = 0, alert = null, working = 0, over = false, near = false, low = false;
const ring = (kind, key, s = 4) => { alert = { kind, key, to: now + s }; openTo = 0; };
const open = (k, s = 6) => { page = k; openTo = now + s; alert = null; };
function wanted() {
  if (locked) return ['wing', 'lock'];
  if (waking > now) return ['wing', 'unlock'];
  if (near) return ['face', 'shelf'];
  if (alert && over && alert.kind === 'face') alert.to = Math.max(alert.to, now + .5);
  if (alert && alert.to > now) return [alert.kind, alert.key];
  alert = null;
  if (openTo > now) return ['face', page];
  if (working > now) return ['wing', 'claude'];
  const F = notch.focus.from != null, X = notch.watch.from != null, S = notch.song.playing;
  if (F && X && S) return ['wing', 'focus', true];
  return F ? ['wing', S ? 'duo' : 'focus'] : X ? ['wing', 'watch'] : S ? ['wing', 'music'] : ['rest'];
}
function wake() {
  if (!locked) return;
  locked = false; waking = now + 1.15; notch.song.playing = true; mac.classList.remove('locked'); root.classList.add('awake'); put($('#psst'), 'psst1');
  setTimeout(() => $('[data-do=nox]').focus({ preventScroll: true, focusVisible: false }), 60);
}
$('.face').onclick = wake;
$('#lock').onclick = () => { locked = true; alert = null; openTo = 0; noise(false); notch.song.playing = false; mac.classList.add('locked'); root.classList.remove('awake'); put($('#psst'), 'psst0'); };

const acts = {
  nox: () => open('today'),
  music: () => { notch.song.playing = true; open('music'); },
  focus: () => { const F = notch.focus; if (F.from == null) notch.toggle(F); open('focus', 3.6); },
  pods: () => ring('face', 'pods', 4.4),
  claude: () => { working = now + 3.4; alert = null; openTo = 0; setTimeout(() => { if (!locked) ring('face', 'done', 4); }, 3400); },
};
$$('[data-do]').forEach(b => b.onclick = () => { acts[b.dataset.do](); b.classList.remove('hop'); void b.offsetWidth; b.classList.add('hop'); $('#say').textContent = b.textContent; });
$('#power').onclick = () => { low = !low; low ? ring('wing', 'charging', 3) : ring('face', 'low', 4); };

/* ---------- sound, only when asked ---------- */
let audio = null, tape = null, levels = null, spot = 0, loud = 0;
const SPEED = { 'Violet Hours': 1, 'Lunar Tide': .7937 };
async function noise(on) {
  $('#sound').setAttribute('aria-pressed', on); loud = on ? .72 : 0;
  if (on && !audio) {
    try {
      audio = new AudioContext();
      const w = new Worker(new URL('./band.js', import.meta.url), { type: 'module' });
      w.onmessage = ({ data }) => {
        w.terminate(); levels = data.levels; spot = 0;
        const b = audio.createBuffer(2, data.L.length, audio.sampleRate); b.copyToChannel(data.L, 0); b.copyToChannel(data.R, 1);
        const g = audio.createGain(); g.gain.setValueAtTime(0, audio.currentTime); g.gain.linearRampToValueAtTime(.6, audio.currentTime + .5); g.connect(audio.destination);
        tape = audio.createBufferSource(); tape.buffer = b; tape.loop = true; tape.playbackRate.value = SPEED[notch.song.title]; tape.connect(g); tape.start();
      };
      w.postMessage(audio.sampleRate);
    } catch { /* no sound here: the bars still move */ }
  }
  flow();
}
const flow = () => { if (audio) (loud && notch.song.playing && !document.hidden ? audio.resume() : audio.suspend()); };
$('#sound').onclick = () => { const on = !loud; notch.song.playing ||= on; noise(on); ring('face', 'volume', 2.4); };
notch.level = i => {
  if (calm.matches) return .5;
  if (levels && loud) { const l = levels[i]; return l[Math.floor(spot * 50) % l.length]; }
  return .2 + .7 * Math.abs(Math.sin(now * (2.1 + i * .7) + i * 1.9) * Math.sin(now * (1.3 + i * .31) + i));
};
function next() { const s = notch.song; s.title = s.title === 'Violet Hours' ? 'Lunar Tide' : 'Violet Hours'; s.artist = s.title === 'Violet Hours' ? 'Elio' : 'Marée'; s.at = 0; if (tape) tape.playbackRate.value = SPEED[s.title]; }

/* ---------- hands on the notch ---------- */
const local = e => { const b = canvas.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top]; };
const useful = h => h && (h.act != null || h.page || h.title || h.seek != null || notch.kind !== 'face');
screen.addEventListener('pointermove', e => {
  if (e.pointerType === 'touch' || locked) return;
  const h = notch.hit(...local(e)); over = !!h; screen.style.cursor = useful(h) ? 'pointer' : '';
});
screen.addEventListener('pointerleave', () => { over = false; });
screen.addEventListener('click', e => {
  if (locked) return;
  const h = notch.hit(...local(e));
  if (!h) { if (!e.target.closest('button')) { openTo = 0; } return; }
  e.stopPropagation(); e.preventDefault(); notch.press.s = -1.6;
  if (!CARDS.includes(notch.key)) return open(notch.key === 'music' || notch.key === 'volume' ? 'music' : ['focus', 'duo'].includes(notch.key) ? 'focus' : notch.key === 'watch' ? 'watch' : 'today', 8);
  const k = notch.key, F = notch.focus, X = notch.watch, S = notch.song, go = p => open(p, 8);
  go(k);
  if (h.page) return go(h.page);
  if (h.title) return go(CARDS[(CARDS.indexOf(k) + 1) % 6]);
  if (h.seek != null) { S.at = h.seek * S.length; return; }
  if (h.act === 'play') { S.playing = !S.playing; if (S.playing && !loud) noise(true); flow(); }
  if (h.act === 'next' || h.act === 'prev') next();
  if (k === 'focus') { if (h.act === 0) { F.spent = 0; F.from = null; } if (h.act === 1) notch.toggle(F); if (h.act === 2) F.length += 60; }
  if (k === 'watch') { if (h.act === 0) { X.spent = 0; X.from = null; } if (h.act === 1) notch.toggle(X); if (h.act === 2) go('focus'); }
  if (k === 'today') { if (h.act === 0) { if (X.from == null) notch.toggle(X); go('watch'); } if (h.act === 1) { if (F.from == null) notch.toggle(F); go('focus'); } if (h.act === 2) go('music'); }
  if (k === 'agenda' && h.act !== 1) go(h.act === 2 ? 'focus' : 'today');
  if (k === 'system' && h.act != null) go(['today', 'watch', 'focus'][h.act]);
}, true);

/* ---------- a picture for the shelf ---------- */
{
  const file = $('#file'); let ghost = null, from = null, box = null, moved = false;
  const place = (x, y, s = 1) => { ghost.style.transform = `translate(${x}px,${y}px) scale(${s})`; };
  const mouth = () => { const b = canvas.getBoundingClientRect(); return [b.left + W / 2, b.top + 22]; };
  const reach = e => { const [x, y] = mouth(); return Math.abs(e.clientX - x) < notch.size[0] / 2 + 50 && e.clientY - y < notch.size[1] + 30; };
  function lift() {
    box = file.getBoundingClientRect(); ghost = file.cloneNode(true); ghost.removeAttribute('id'); ghost.className = 'file ghost'; ghost.ariaHidden = true; ghost.inert = true;
    Object.assign(ghost.style, { left: box.left + 'px', top: box.top + 'px', right: 'auto', bottom: 'auto', width: box.width + 'px' }); document.body.append(ghost);
  }
  function land(ok) {
    const g = ghost, [x, y] = mouth(), dx = x - box.left - box.width / 2, dy = y - box.top - 30; ghost = null; from = null;
    const to = ok ? { transform: `translate(${dx}px,${dy}px) scale(.12)`, opacity: 0 } : { transform: 'none', opacity: 0 };
    g.animate([to], { duration: calm.matches ? 1 : ok ? 480 : 420, easing: 'cubic-bezier(.4,0,.2,1)', fill: 'forwards' }).onfinish = () => { g.remove(); if (ok) notch.press.s = 2.2; };
    if (ok) ring('face', 'shelf', 2.6); near = false;
  }
  file.addEventListener('pointerdown', e => { if (e.button) return; from = [e.clientX, e.clientY]; moved = false; file.setPointerCapture(e.pointerId); });
  file.addEventListener('pointermove', e => {
    if (!from) return; const x = e.clientX - from[0], y = e.clientY - from[1];
    if (!moved && Math.hypot(x, y) < 5) return;
    if (!moved) { moved = true; lift(); }
    place(x, y); near = reach(e);
  });
  file.addEventListener('pointerup', () => { if (moved && ghost) land(near); from = null; });
  file.addEventListener('pointercancel', () => { if (ghost) land(false); from = null; });
  file.addEventListener('click', () => { if (moved) { moved = false; return; } lift(); near = true; requestAnimationFrame(() => land(true)); });
}

/* ---------- night and day ---------- */
$('#moon').onclick = () => {
  const on = !root.classList.contains('night');
  const turn = () => { root.classList.toggle('night', on); $('#moon').setAttribute('aria-pressed', on); $('meta[name=theme-color]').content = on ? '#0e0a1c' : '#ebe5ff'; put($('#moon span'), on ? 'dDay' : 'dNight'); };
  if (!document.startViewTransition || calm.matches) return turn();
  const b = canvas.getBoundingClientRect(), x = b.left + W / 2, y = b.top + 10, r = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y)) + 10;
  root.classList.add(on ? 'dusk' : 'dawn');
  const t = document.startViewTransition(turn), a = `circle(0px at ${x}px ${y}px)`, z = `circle(${r}px at ${x}px ${y}px)`;
  t.ready.then(() => root.animate({ clipPath: on ? [a, z] : [z, a] }, { duration: 950, easing: 'cubic-bezier(.6,0,.2,1)', fill: 'both', pseudoElement: `::view-transition-${on ? 'new' : 'old'}(root)` })).catch(() => {});
  t.finished.finally(() => root.classList.remove('dusk', 'dawn'));
};

/* ---------- the sleeper in the title ---------- */
{
  const pal = $('#pal'); let nap = 0;
  const up = () => { root.classList.add('awake'); clearTimeout(nap); nap = setTimeout(() => { if (locked) root.classList.remove('awake'); }, 2600); };
  $('h1').addEventListener('pointerenter', up); $('h1').addEventListener('click', up);
  addEventListener('pointermove', e => {
    const b = pal.getBoundingClientRect(); if (b.bottom < 0) return;
    const x = e.clientX - b.left - b.width / 2, y = e.clientY - b.top - b.height / 2, d = Math.hypot(x, y) || 1, far = Math.min(1, d / 160);
    pal.style.setProperty('--ex', `${(x / d * far * 13).toFixed(1)}px`); pal.style.setProperty('--ey', `${(y / d * far * 6).toFixed(1)}px`);
  }, { passive: true });
}

/* ---------- the rest of the page ---------- */
const help = $('#help'), show = () => { if (!help.open) help.showModal(); };
$$('[data-help]').forEach(b => b.onclick = show);
$$('[data-get]').forEach(a => a.addEventListener('click', () => setTimeout(show, 700)));
help.onclick = e => { if (e.target === help) help.close(); };
const down = () => root.classList.toggle('down', scrollY > 12);
addEventListener('scroll', down, { passive: true });

let last = 0, seen = true, turning = false, minute = -1;
function frame(ms) {
  turning = seen && !document.hidden; if (!turning) return;
  requestAnimationFrame(frame);
  const dt = Math.min(.05, (ms - last) / 1000 || .016); last = ms; now += dt;
  const m = Math.floor(Date.now() / 60000); if (m !== minute) { minute = m; time(); }
  if (over && !locked) { if (!alert) openTo = now + .35; if (notch.kind !== 'face' && !alert && !waking) page = page || 'today'; }
  const S = notch.song; if (S.playing) { S.at += dt; if (S.at > S.length) next(); spot += dt * SPEED[S.title]; }
  notch.volume += (loud - notch.volume) * (1 - Math.exp(-dt * 7));
  const [kind, key, more] = wanted(), a = CARDS.indexOf(notch.key), b = CARDS.indexOf(key);
  notch.show(kind, key, notch.kind === 'face' && a >= 0 && b >= 0 ? Math.sign(b - a) : 0);
  notch.bubbles(!!more); notch.calm = calm.matches; notch.step(dt, now); notch.draw();
  mac.classList.toggle('busy', notch.size[0] > CLOSED[0] * notch.zoom + 6);
}
const run = () => { flow(); if (!turning && seen && !document.hidden) { turning = true; last = performance.now(); requestAnimationFrame(frame); } };
new IntersectionObserver(l => { seen = l.at(-1).isIntersecting; run(); }, { rootMargin: '80px' }).observe(mac);
document.addEventListener('visibilitychange', run);
new ResizeObserver(measure).observe(screen);
measure(); speak(); down(); run();
