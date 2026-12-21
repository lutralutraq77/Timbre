/* Ranks catalogue records against a file. Ported from Audical's core/matching.py.
   Length is the strongest signal for badly tagged files, so a different edit is
   ranked lower but still shown. GPL-3.0-only. */
const VARIANTS = ['live', 'remix', 'cover', 'instrumental', 'karaoke', 'acoustic', 'demo', 'reprise', 'sped up', 'spedup', 'slowed', 'nightcore', 'radio edit', 'extended', 'edit', 'mix', 'version'];
// These only name a different recording inside brackets or after a dash.
const WEAK = new Set(['edit', 'mix', 'version', 'extended']);
const NOISE = [/\b\d{4}\s*remaster(ed)?\b/g, /\bremaster(ed)?\s*\d{4}\b/g, /\bremaster(ed)?\b/g, /\bfeat\b.*$/g, /\bft\b.*$/g, /\bfeaturing\b.*$/g, /\bexplicit\b/g, /\bclean\b/g, /\bbonus track\b/g,
  /\bdeluxe\b/g, /\b(single|album) version\b/g, /\boriginal mix\b/g, /\banniversary\b/g, /\b\d{4}\s*(re)?issue\b/g, /\bh[dq]\b/g, /\bofficial (music )?(video|audio)\b/g];
const BRACKETS = /[([{][^)\]}]*[)\]}]/g;

const fold = value => String(value || '').normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().replace(/[’'`]/g, '').replace(/[^\p{L}\p{N}_\s]/gu, ' ').replace(/\s+/g, ' ').trim();
const has = (text, word) => ` ${text} `.includes(` ${word} `);
function variantsIn(value) {
  const raw = String(value || ''), folded = fold(raw), found = new Set(VARIANTS.filter(word => has(folded, word)));
  const context = fold((raw.match(BRACKETS) || []).join(' ') + ' ' + (raw.includes(' - ') ? raw.split(' - ').pop() : ''));
  for (const word of [...found]) if (WEAK.has(word) && !has(context, word)) found.delete(word);
  return found;
}
function stripNoise(title) {
  let text = fold(String(title || '').replace(BRACKETS, ' '));
  for (const pattern of NOISE) text = text.replace(pattern, ' ');
  return text.replace(/\s+/g, ' ').trim();
}
function similarity(left, right) {
  const a = new Set(stripNoise(left).split(' ').filter(Boolean)), b = new Set(stripNoise(right).split(' ').filter(Boolean));
  if (!a.size || !b.size) return 0;
  return 2 * [...a].filter(word => b.has(word)).length / (a.size + b.size);
}
function durationScore(file, record) {
  if (!file || !record) return null;
  const delta = Math.abs(file - record);
  if (delta <= 1) return 1;
  if (delta <= 3) return 0.95;
  if (delta <= 10) return 0.75 - (delta - 3) * 0.03;
  if (delta <= 30) return 0.5 - (delta - 10) * 0.015;
  return Math.max(0, 0.2 - (delta - 30) * 0.002);
}
// facts: { title, artist, album, duration }, or { query, duration } for typed searches.
function score(facts, record) {
  const title = facts.query ? similarity(facts.query, `${record.title} ${record.artist}`) : similarity(facts.title, record.title);
  // Missing facts are left out instead of counting as a mismatch.
  const parts = [[0.4, title]], length = durationScore(facts.duration, record.duration);
  if (length !== null) parts.push([0.5, length]);
  if (facts.artist) parts.push([0.15, similarity(facts.artist, record.artist) >= 0.6 ? 1 : 0]);
  if (facts.album) parts.push([0.04, similarity(facts.album, record.album) >= 0.6 ? 1 : 0]);
  let confidence = parts.reduce((sum, [weight, value]) => sum + weight * value, 0) / parts.reduce((sum, [weight]) => sum + weight, 0);
  const mine = variantsIn(facts.query || facts.title), theirs = variantsIn(record.title);
  if ([...mine].some(v => !theirs.has(v)) || [...theirs].some(v => !mine.has(v))) confidence *= 0.55;
  return confidence;
}
const rank = (facts, records) => records.map(record => ({ record, confidence: score(facts, record) })).sort((a, b) => b.confidence - a.confidence);
module.exports = { rank, score, similarity, variantsIn };
