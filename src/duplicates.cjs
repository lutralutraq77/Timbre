/* Finds the same recording in different files by listening to it. GPL-3.0-only.
   Each file becomes a list of 32-bit sound prints (after Haitsma and Kalker, 2002)
   that survive re-tagging and conversion between formats. */
const RATE = 5512, FRAME = 2048, HOP = 256, SECONDS = 60, BANDS = 33;
const MAX_ERROR = 0.25, MAX_LENGTH_GAP = 3, STEP = 8, COMMON = 200;
const hann = Float64Array.from({ length: FRAME }, (_, i) => 0.5 - 0.5 * Math.cos(2 * Math.PI * i / FRAME));
const cos = Float64Array.from({ length: FRAME / 2 }, (_, i) => Math.cos(2 * Math.PI * i / FRAME)), sin = Float64Array.from({ length: FRAME / 2 }, (_, i) => -Math.sin(2 * Math.PI * i / FRAME));
const reversed = Uint16Array.from({ length: FRAME }, (_, i) => { let r = 0; for (let b = 1; b < FRAME; b <<= 1) { r = r << 1 | i & 1; i >>= 1; } return r; });
const edges = Array.from({ length: BANDS + 1 }, (_, i) => Math.round(300 * (2000 / 300) ** (i / BANDS) * FRAME / RATE));

function fft(re, im) {
  for (let i = 0; i < FRAME; i++) { const j = reversed[i]; if (j > i) { [re[i], re[j]] = [re[j], re[i]]; } }
  im.fill(0);
  for (let size = 2; size <= FRAME; size <<= 1) {
    const half = size >> 1, step = FRAME / size;
    for (let start = 0; start < FRAME; start += size) for (let k = 0, t = 0; k < half; k++, t += step) {
      const a = start + k, b = a + half, r = re[b] * cos[t] - im[b] * sin[t], i = re[b] * sin[t] + im[b] * cos[t];
      re[b] = re[a] - r; im[b] = im[a] - i; re[a] += r; im[a] += i;
    }
  }
}
// samples: mono 16-bit audio at RATE. Silent moments are stored as 0 and never compared.
function soundPrint(samples) {
  const count = Math.max(0, Math.floor((samples.length - FRAME) / HOP) + 1), prints = new Uint32Array(Math.max(0, count - 1));
  const re = new Float64Array(FRAME), im = new Float64Array(FRAME); let last = new Float64Array(BANDS), bands = new Float64Array(BANDS);
  for (let n = 0; n < count; n++) {
    let energy = 0; for (let i = 0; i < FRAME; i++) { const s = samples[n * HOP + i]; energy += s * s; re[i] = s * hann[i]; }
    fft(re, im);
    for (let b = 0; b < BANDS; b++) { let sum = 0; for (let i = edges[b]; i < edges[b + 1]; i++) sum += re[i] * re[i] + im[i] * im[i]; bands[b] = sum; }
    if (n && energy / FRAME > 100) { let bits = 0; for (let b = 0; b < 32; b++) if (bands[b] - bands[b + 1] - (last[b] - last[b + 1]) > 0) bits |= 1 << b; prints[n - 1] = bits >>> 0; }
    [last, bands] = [bands, last];
  }
  return prints;
}
const ones = n => { n -= n >>> 1 & 0x55555555; n = (n & 0x33333333) + (n >>> 2 & 0x33333333); return Math.imul(n + (n >>> 4) & 0x0f0f0f0f, 0x01010101) >>> 24; };
function difference(a, b, lag) {
  let wrong = 0, compared = 0;
  for (let i = Math.max(0, -lag), end = Math.min(a.length, b.length - lag); i < end; i++) if (a[i] && b[i + lag]) { wrong += ones(a[i] ^ b[i + lag]); compared++; }
  return compared >= Math.max(40, Math.min(a.length, b.length) * 0.5) ? wrong / compared / 32 : 1;
}
// items: [{ id, duration, prints }]. Returns groups of ids that hold the same recording.
function findDuplicates(items) {
  const index = new Map(), parent = items.map((_, i) => i), root = i => { while (parent[i] !== i) i = parent[i] = parent[parent[i]]; return i; };
  items.forEach((item, at) => {
    const lags = new Map();
    item.prints.forEach((print, position) => { if (print) for (const [other, place] of index.get(print) || []) {
      if (Math.abs(items[other].duration - item.duration) <= MAX_LENGTH_GAP) { const key = `${other}:${position - place}`; lags.set(key, (lags.get(key) || 0) + 1); }
    } });
    for (const [key] of [...lags].sort((a, b) => b[1] - a[1]).slice(0, 50)) {
      const [other, lag] = key.split(':').map(Number);
      if (root(other) !== root(at) && difference(items[other].prints, item.prints, lag) <= MAX_ERROR) parent[root(at)] = root(other);
    }
    for (let i = 0; i < item.prints.length; i += STEP) { const print = item.prints[i]; if (!print) continue; const list = index.get(print); if (!list) index.set(print, [[at, i]]); else if (list.length < COMMON) list.push([at, i]); }
  });
  const groups = new Map(); items.forEach((item, i) => groups.set(root(i), [...(groups.get(root(i)) || []), item.id]));
  return [...groups.values()].filter(group => group.length > 1);
}
module.exports = { soundPrint, findDuplicates, difference, RATE, SECONDS };
