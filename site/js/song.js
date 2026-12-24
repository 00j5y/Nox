// "Violet Hours", composed by arithmetic: a loop of 20 seconds that joins its own end.
export const LOOP = 20;
const BEAT = .625, hz = m => 440 * 2 ** ((m - 69) / 12);
const CHORDS = [[54, 61, 64, 68, 73], [50, 57, 61, 66, 69], [57, 61, 64, 68, 71], [52, 59, 63, 66, 71]];
const RIFF = [73, 68, 64, 68, 76, 68, 71, 73, 0, 68, 64, 68, 78, 76, 73, 68];

export function compose(rate) {
  const N = Math.round(LOOP * rate), L = new Float32Array(N), R = new Float32Array(N), send = new Float32Array(N);
  const add = (i, l, r) => { i %= N; L[i] += l; R[i] += r; };
  const duck = t => { const b = (t / BEAT) % 1; return .42 + .58 * Math.min(1, b * 1.9) ** 1.4; };
  // pads
  CHORDS.concat(CHORDS).forEach((ch, bar) => ch.forEach((m, v) => {
    const len = Math.round(2.9 * rate), at = Math.round(bar * 4 * BEAT * rate), f = hz(m);
    let p1 = v * .13, p2 = v * .37, l1 = 0, l2 = 0, r1 = 0, r2 = 0; const pan = .5 + (v - 2) * .16;
    const d1 = f * 1.0035 / rate, d2 = f * .9962 / rate;
    for (let i = 0; i < len; i++) {
      const t = i / rate, e = Math.min(1, t / .35) * Math.min(1, (2.9 - t) / .45);
      p1 = (p1 + d1) % 1; p2 = (p2 + d2) % 1;
      const k = .045 + .05 * Math.sin(((bar * 2.5 + t) / LOOP) * Math.PI * 2 - 1.2) + .02;
      l1 += ((p1 * 2 - 1) - l1) * k; l2 += (l1 - l2) * k; r1 += ((p2 * 2 - 1) - r1) * k; r2 += (r1 - r2) * k;
      const g = .10 * e * duck(bar * 2.5 + t);
      add(at + i, (l2 * (1 - pan) + r2 * .4) * g, (r2 * pan + l2 * .4) * g);
    }
  }));
  // bass
  for (let s = 0; s < 64; s++) {
    if (s % 8 === 3) continue;
    const ch = CHORDS[Math.floor(s / 8) % 4], m = ch[0] - 12 + (s % 8 === 6 ? 12 : 0), f = hz(m), at = Math.round(s * BEAT / 2 * rate), len = Math.round(.29 * rate); let lp = 0;
    for (let i = 0; i < len; i++) { const t = i / rate, x = (t * f) % 1 * 2 - 1; lp += (x - lp) * (.03 + .10 * Math.exp(-t * 14)); const e = Math.min(1, t * 260) * Math.min(1, (.29 - t) * 40); const v = (lp * .20 + Math.sin(t * f * Math.PI * 2) * .13) * e; add(at + i, v, v); }
  }
  // bells
  for (let s = 0; s < 128; s++) {
    const n = RIFF[s % 16]; if (!n || (s >= 64 && s % 32 === 30)) continue;
    const f = hz(n + (s >= 96 ? 12 : 0)), at = Math.round(s * BEAT / 4 * rate), len = Math.round(.7 * rate), pan = .5 + .32 * Math.sin(s * 1.7), amp = .055 * (s % 4 === 0 ? 1.25 : .85) * (s >= 96 ? .6 : 1);
    for (let i = 0; i < len; i++) { const t = i / rate, w = Math.PI * 2 * f * t, v = Math.sin(w + 1.4 * Math.exp(-t * 9) * Math.sin(w * 2)) * Math.exp(-t * 7.5) * Math.min(1, t * 400) * amp; add(at + i, v * (1 - pan) * 1.4, v * pan * 1.4); send[(at + i) % N] += v; }
  }
  // drums
  let seed = 7; const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 2 - 1;
  for (let b = 0; b < 32; b++) {
    const at = Math.round(b * BEAT * rate);
    for (let i = 0; i < .34 * rate; i++) { const t = i / rate, v = Math.sin(2 * Math.PI * (46 * t + 6.2 * (1 - Math.exp(-t * 28)))) * Math.exp(-t * 11) * .44; add(at + i, v, v); }
    if (b % 2) { let h = 0; for (let i = 0; i < .3 * rate; i++) { const t = i / rate, x = rnd(); h += (x - h) * .35; const v = ((x - h) * .11 * Math.exp(-t * 15) + Math.sin(2 * Math.PI * 186 * t) * .08 * Math.exp(-t * 24)); add(at + i, v, v); send[(at + i) % N] += v * .5; } }
    for (let q = 0; q < 4; q++) { const a = at + Math.round(q * BEAT / 4 * rate), g = [.012, .02, .05, .02][q]; let y = 0; for (let i = 0; i < .07 * rate; i++) { const x = rnd(); y += (x - y) * .6; const v = (x - y) * g * Math.exp(-i / rate * 60); add(a + i, v * .8, v * 1.1); } }
  }
  // echo, long enough to join the loop
  const d = Math.round(BEAT * .75 * rate);
  for (let k = 1; k < 7; k++) { const g = .5 ** k * .9, o = d * k, right = k % 2; for (let i = 0; i < N; i++) { const v = send[i] * g; if (v) add(i + o, v * (right ? .35 : 1), v * (right ? 1 : .35)); } }
  let top = 0; for (let i = 0; i < N; i++) { L[i] = Math.tanh(L[i] * 1.5); R[i] = Math.tanh(R[i] * 1.5); top = Math.max(top, Math.abs(L[i]), Math.abs(R[i])); }
  const g = .82 / top; for (let i = 0; i < N; i++) { L[i] *= g; R[i] *= g; }
  // five bands that move the bars, 50 steps a second
  const S = LOOP * 50, levels = Array.from({ length: 5 }, () => new Float32Array(S)), step = N / S;
  const cut = [120, 350, 1100, 3200].map(f => 1 - Math.exp(-2 * Math.PI * f / rate)), lp = [0, 0, 0, 0];
  for (let s = 0; s < S; s++) { const e = [0, 0, 0, 0, 0]; for (let i = Math.round(s * step), z = Math.round((s + 1) * step); i < z; i++) { const x = L[i] + R[i]; let last = 0; for (let b = 0; b < 4; b++) { lp[b] += (x - lp[b]) * cut[b]; e[b] += Math.abs(lp[b] - last); last = lp[b]; } e[4] += Math.abs(x - last); } e.forEach((v, b) => levels[b][s] = v); }
  for (const l of levels) { const m = Math.max(...l) || 1; for (let i = 0; i < S; i++) l[i] = Math.min(1, (l[i] / m) ** .7); }
  return { L, R, levels };
}
