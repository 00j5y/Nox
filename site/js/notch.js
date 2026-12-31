// The notch of the app, drawn from its own instructions (see tools/export).
import data from './data.js';

export const OPEN = data.open, CLOSED = data.closed;
const [OW, OH] = OPEN, [CW, CH] = CLOSED;
export const CARDS = ['today', 'focus', 'watch', 'music', 'system', 'agenda'];
export const TINT = { today: 'C6B2FF', focus: 'C6B2FF', watch: 'FFB88C', music: '80EACA', system: '80EACA', agenda: 'FFB88C' };
const TEXT = '-apple-system, BlinkMacSystemFont, Inter, sans-serif', ROUND = `ui-rounded, "SF Pro Rounded", ${TEXT}`;
const cl = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const css = (h, a = 1) => { const n = i => parseInt(h.slice(i, i + 2), 16); return `rgba(${n(0)},${n(2)},${n(4)},${(h.length > 6 ? n(6) / 255 : 1) * a})`; };
const two = n => String(n).padStart(2, '0');
export const clock = s => `${two(Math.floor(s / 60))}:${two(Math.floor(s % 60))}`;
const short = s => `${Math.floor(s / 60)}:${two(Math.floor(s % 60))}`;

const ready = list => list.forEach(n => {
  n.css = css(n.c);
  if (n.to) n.css2 = css(n.to);
  if (n.k === 'aura') n.none = css(n.c.slice(0, 6), 0);
  if (n.d) n.path = new Path2D(n.d);
  if (n.k === 'text') n.font = `${n.f === 'Body' ? 400 : 600} ${n.pt}px ${n.f === 'Digits' ? ROUND : TEXT}`;
});
for (const f of Object.values(data.faces)) ready(f.n);
for (const w of Object.values(data.wings)) ready(w.n);
for (const b of data.bubbles) ready(b.n);
for (const i of Object.values(data.icons)) i.path = new Path2D(i.d);

class Spring {
  constructor(v, k, c) { this.v = this.to = v; this.s = 0; this.k = k; this.c = c; }
  step(dt) {
    for (let left = dt; left > 0; left -= .004) {
      const h = Math.min(left, .004);
      this.s += (-this.k * (this.v - this.to) - this.c * this.s) * h; this.v += this.s * h;
    }
    if (Math.abs(this.v - this.to) < .0005 && Math.abs(this.s) < .005) { this.v = this.to; this.s = 0; return false; }
    return true;
  }
  jump(v) { this.v = this.to = v; this.s = 0; }
}

export class Notch {
  constructor(canvas) {
    this.cv = canvas; this.c = canvas.getContext('2d');
    this.w = new Spring(CW, 230, 24); this.h = new Spring(CH, 230, 24);
    this.out = [new Spring(0, 90, 19), new Spring(0, 90, 19)];
    this.lock = new Spring(0, 260, 17); this.press = new Spring(1, 420, 20);
    this.stack = []; this.zoom = 1; this.x = 0; this.level = () => .5; this.calm = false; this.tint = null;
    // What really runs in the page.
    this.focus = { from: null, spent: 508, length: 1500 };
    this.watch = { from: null, spent: 0 };
    this.song = { title: 'Violet Hours', artist: 'Elio', at: 86, length: 228, playing: false };
    this.now = 0; this.hour = '21:41'; this.volume = .74; this.wasOut = false;
  }
  resize(w, h, dpr) {
    this.W = w; this.H = h; this.dpr = dpr;
    this.cv.width = Math.round(w * dpr); this.cv.height = Math.round(h * dpr);
    this.cv.style.height = h + 'px'; this.x = w / 2; this.dirty = null;
  }
  spent(k) { return k.spent + (k.from == null ? 0 : this.now - k.from); }
  toggle(k) { if (k.from == null) k.from = this.now; else { k.spent = this.spent(k); k.from = null; } }
  // kind: 'rest' | 'wing' | 'face'
  show(kind, key, dir = 0) {
    const id = kind + (key || '');
    const top = this.stack.at(-1);
    if (top && top.id === id) return false;
    if (top) top.end = this.now;
    this.stack.push({ id, kind, key, dir, born: this.now + (top && top.kind !== 'rest' ? .07 : .04), end: null });
    if (this.stack.length > 4) this.stack.shift();
    const f = kind === 'face' && data.faces[key], w = kind === 'wing' && data.wings[key];
    this.w.to = f ? OW : w ? CW + 2 * w.side : CW;
    this.h.to = f ? f.h : CH;
    if (kind === 'wing' && (key === 'lock' || key === 'unlock')) { if (key === 'lock') this.lock.jump(0); this.lock.to = key === 'lock' ? 1 : 0; }
    return true;
  }
  get kind() { return this.stack.at(-1)?.kind; }
  get key() { return this.stack.at(-1)?.key; }
  get size() { return [this.w.v * this.zoom, this.h.v * this.zoom]; }
  open01() { return cl((this.w.v - CW) / (OW - CW)) * cl((this.h.v - CH) / (OH - CH) * 1.6); }
  bubbles(on) { for (const b of this.out) b.to = on ? 1 : 0; }

  step(dt, now) {
    this.now = now;
    const list = [this.w, this.h, this.lock, this.press, ...this.out];
    if (this.calm) list.forEach(s => s.jump(s.to)); else list.forEach(s => s.step(dt));
    if (this.focus.from != null && this.spent(this.focus) >= this.focus.length) { this.focus.from = null; this.focus.spent = 0; }
    this.stack = this.stack.filter(s => s.end == null || now - s.end < .2);
  }
  live(key) {
    const n = data.faces[key]?.n, F = this.focus, W = this.watch, S = this.song;
    if (key === 'today') { n[8].t = this.hour; n[10].t = this.day; n[11].t = this.date; }
    if (key === 'agenda') { const [d, m] = this.date.split(' '); n.find(x => x.t && x.pt === 10 && x.a === 'Center').t = m.slice(0, 3).toUpperCase(); n.find(x => x.t && x.pt === 27).t = d; }
    if (key === 'focus') {
      const s = this.spent(F), on = F.from != null;
      n[11].t = clock(Math.ceil(F.length - s)); n[9].v = cl(1 - s / F.length); n[12].t = `${Math.round(F.length / 60)} minute session`;
      n[19].path = (on ? data.icons.pause : data.icons.play).path; n[20].t = on ? 'Pause' : 'Start'; n[14].t = this.after(F.length - s);
    }
    if (key === 'watch') {
      const s = this.spent(W), on = W.from != null;
      n[11].t = clock(s); n[9].v = Math.max(.004, s % 60 / 60);
      n[19].path = (on ? data.icons.pause : data.icons.play).path; n[20].t = on ? 'Pause' : 'Start'; n[14].t = this.after(-s);
    }
    if (key === 'music') {
      n[10].t = S.title; n[11].t = S.artist; n[17].t = short(S.at); n[18].t = '-' + short(S.length - S.at);
      n[20].b[2] = Math.max(6, 240 * S.at / S.length); n[23].path = (S.playing ? data.icons.pause : data.icons.play).path;
    }
    if (key === 'volume') { n[1].b[2] = 36 + 288 * this.volume; n[3].t = String(Math.round(this.volume * 100)); }
  }
  after(s) { const [h, m] = this.hour.split(':').map(Number); const v = (h * 60 + m + Math.round(s / 60) + 2880) % 1440; return `${two(Math.floor(v / 60))}:${two(v % 60)}`; }
  shape(w, h) {
    const c = this.c, x = -w / 2, r = w / 2, lip = Math.min(h * .18, 7), R = Math.min(h * .44, 22), l = x + lip, b = r - lip;
    c.beginPath(); c.moveTo(x, 0); c.quadraticCurveTo(l, 0, l, lip); c.lineTo(l, h - R); c.quadraticCurveTo(l, h, l + R, h);
    c.lineTo(b - R, h); c.quadraticCurveTo(b, h, b, h - R); c.lineTo(b, lip); c.quadraticCurveTo(b, 0, r, 0); c.closePath();
  }
  node(n, i, key) {
    const c = this.c, [x, y, w, h] = n.b;
    if (this.art && ((key === 'music' && this.kind === 'face' && i === 9) || (key === 'duo' && i === 1) || (key === 'bubble' && n.k === 'icon'))) return;
    // The cover takes the place of its placeholder: a flat square on the card, a gradient beside the notch.
    if (this.art && ((key === 'music' && this.kind === 'face' && i === 8) || (n.k === 'blend' && (((key === 'duo' || key === 'music') && i === 0) || key === 'bubble')))) {
      const im = this.art[this.song.title === 'Violet Hours' ? 0 : 1];
      if (im.complete && im.naturalWidth) { c.save(); c.beginPath(); c.roundRect(x, y, w, h, n.r); c.clip(); c.drawImage(im, x, y, w, h); c.restore(); return; }
    }
    switch (n.k) {
      case 'pill': case 'level': c.fillStyle = n.css; c.beginPath(); c.roundRect(x, y, w, h, Math.min(n.r, w / 2, h / 2)); c.fill(); break;
      case 'wave': { const v = this.level(i % 5), H = Math.max(w, 3 + (h + 6) * v); c.fillStyle = n.css; c.beginPath(); c.roundRect(x, y + h / 2 - H / 2, w, H, w / 2); c.fill(); break; }
      case 'blend': { const g = c.createLinearGradient(0, y, 0, y + h); g.addColorStop(0, n.css); g.addColorStop(1, n.css2); c.fillStyle = g; c.beginPath(); c.roundRect(x, y, w, h, n.r); c.fill(); break; }
      case 'aura': { c.save(); c.translate(x + w / 2, y + h / 2); c.scale(w / 2, h / 2); const g = c.createRadialGradient(0, 0, 0, 0, 0, 1); g.addColorStop(0, n.css); g.addColorStop(1, n.none); c.fillStyle = g; c.fillRect(-1, -1, 2, 2); c.restore(); break; }
      case 'ring': if (n.v < .004) break; c.strokeStyle = n.css; c.lineWidth = n.s; c.lineCap = 'round'; c.beginPath(); c.arc(x + w / 2, y + h / 2, (w - n.s) / 2, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * n.v); c.stroke(); break;
      case 'dial': { // eight dashes, the last one can be short
        c.strokeStyle = n.css; c.lineWidth = n.s; c.lineCap = 'butt';
        for (let j = 0; j < 8; j++) { const a = (j + .1) / 8, b = Math.min(n.v, (j + .9) / 8); if (b <= a) break; c.beginPath(); c.arc(x + w / 2, y + h / 2, (w - n.s) / 2, (a - .25) * 2 * Math.PI, (b - .25) * 2 * Math.PI); c.stroke(); }
        break;
      }
      case 'icon': {
        c.save(); c.translate(x, y); c.scale(w / 24, w / 24); c.lineCap = c.lineJoin = 'round';
        if (i === 0 && (key === 'lock' || key === 'unlock')) { // the shackle drops shut
          const p = this.lock.v; c.translate(8, 10.6); c.rotate(-.16 * (1 - p)); c.translate(-8, -10.6 - 2.3 * (1 - p));
        }
        if (n.solid) { c.fillStyle = n.css; c.fill(n.path); }
        c.strokeStyle = n.css; c.lineWidth = n.s; c.stroke(n.path); c.restore(); break;
      }
      case 'text': c.fillStyle = n.css; c.font = n.font; c.textAlign = n.a.toLowerCase(); c.fillText(n.t, n.a === 'Left' ? x : n.a === 'Right' ? x + w : x + w / 2, y + n.pt * .97); break;
    }
  }
  draw() {
    const c = this.c, z = this.zoom * this.press.v, k = this.dpr;
    const w = this.w.v, h = this.h.v;
    const reach = Math.max(w / 2 + 14, this.out.some(o => o.v > .001) ? 215 : 0) * z + 8, tall = (h + 10) * z + 8;
    c.setTransform(k, 0, 0, k, 0, 0);
    const d = this.dirty; if (d) c.clearRect(d[0], 0, d[1], d[2]);
    this.dirty = [this.x - reach, reach * 2, tall];
    c.translate(this.x, 0); c.scale(z, z);
    this.out.forEach((o, i) => o.v > .001 && this.bubble(data.bubbles[i], i ? 1 : -1, o.v));
    const lit = cl((w - CW) / (OW - CW)), full = cl((h - CH) / 60) * lit;
    this.shape(w, h);
    if (full > .01) {
      const g = c.createLinearGradient(0, 0, 0, h); g.addColorStop(0, '#000'); g.addColorStop(.36, '#000'); g.addColorStop(1, `rgba(5,4,10,${1 - .2 * full})`); c.fillStyle = g;
    } else c.fillStyle = '#000';
    c.fill();
    if (full > .01) { c.strokeStyle = `rgba(255,255,255,${.10 * full})`; c.lineWidth = .8; c.stroke(); }
    c.save(); this.shape(w, h); c.clip();
    for (const s of this.stack) {
      const a = Math.min(cl((this.now - s.born) / .2), s.end == null ? 1 : 1 - cl((this.now - s.end) / .13));
      if (a <= 0 || s.kind === 'rest') continue;
      this.live(s.kind === 'face' ? s.key : null); this.wingLive(s);
      const def = s.kind === 'face' ? data.faces[s.key] : data.wings[s.key];
      const t = cl((this.now - s.born) / .42), p = 1 - (1 - t) ** 3;
      c.save(); c.globalAlpha = a;
      if (s.kind === 'face') { c.translate(-OW / 2 + s.dir * 26 * (1 - p), 0); if (!s.dir) { c.translate(OW / 2, 0); c.scale(.95 + .05 * p, .95 + .05 * p); c.translate(-OW / 2, 0); } }
      else c.translate(-CW / 2 - def.side, 0);
      def.n.forEach((n, i) => this.node(n, i, s.key));
      c.restore();
    }
    c.restore();
  }
  wingLive(s) {
    if (s.kind !== 'wing') return;
    const n = data.wings[s.key].n, f = Math.max(0, this.focus.length - this.spent(this.focus));
    if (s.key === 'focus') { n[3].t = clock(Math.ceil(f)); n[1].v = Math.max(.01, f / this.focus.length); }
    if (s.key === 'duo') n[2].t = clock(Math.ceil(f));
    if (s.key === 'watch') { const v = this.spent(this.watch); n[3].t = clock(v); n[1].v = Math.max(.01, v % 60 / 60); }
  }
  bubble(b, side, out) {
    const c = this.c, u = cl(out) * 48, i = Math.min(47, Math.floor(u)), m = u - i, A = b.f[i], B = b.f[i + 1];
    const v = j => A[j] + (B[j] - A[j]) * m;
    c.beginPath(); let j = 1;
    const x = () => side * v(j++), y = () => v(j++);
    for (const k of b.kinds) {
      if (k === 'M') c.moveTo(x(), y()); else if (k === 'L') c.lineTo(x(), y()); else if (k === 'Q') c.quadraticCurveTo(x(), y(), x(), y());
      else if (k === 'C') c.bezierCurveTo(x(), y(), x(), y(), x(), y()); else c.closePath();
    }
    c.fillStyle = '#000'; c.fill();
    const a = cl((out - .45) / .4); if (a <= 0) return;
    if (side < 0) b.n[1].v = this.spent(this.watch) % 60 / 60 || .8;
    c.save(); c.globalAlpha = a; c.translate(side * v(0) - b.size / 2, CH - b.size); b.n.forEach((n, i) => this.node(n, i, side > 0 ? 'bubble' : '')); c.restore();
  }
  // A point of the page, in CSS pixels, to what it touches.
  hit(px, py) {
    const x = (px - this.x) / this.zoom, y = py / this.zoom, w = this.w.v, h = this.h.v;
    if (Math.abs(x) > w / 2 || y > h || y < 0) return null;
    if (this.kind !== 'face' || !CARDS.includes(this.key)) return { over: true };
    const X = x + OW / 2;
    if (y > 38 && y < 68 && X > 202) return { page: CARDS[cl(Math.floor((X - 203.5) / 25), 0, 5)] };
    if (this.key === 'music') {
      if (y > 144) { const i = [70, 128, 186, 244, 302].findIndex(v => Math.abs(X - v) < 24); return i < 0 ? { over: true } : { act: ['shuffle', 'prev', 'play', 'next', 'repeat'][i] }; }
      if (y > 122) return { seek: cl((X - 66) / 240) };
    } else if (y > 138 && y < 176) { const i = X > 24 && X < 127 ? 0 : X > 135 && X < 238 ? 1 : X > 245 && X < 348 ? 2 : -1; if (i >= 0) return { act: i }; }
    return { over: true, title: X < 200 && y < 68 };
  }
}
