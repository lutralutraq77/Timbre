const test = require('node:test');
const assert = require('node:assert/strict');
const { liveSegments, liveResponse, segmentToAdts, isLiveSegment } = require('../src/live-stream.cjs');

const box = (type, ...parts) => { const body = Buffer.concat(parts.map(p => Buffer.from(p))); const head = Buffer.alloc(8); head.writeUInt32BE(body.length + 8); head.write(type, 4, 'latin1'); return Buffer.concat([head, body]); };
const full = (version, flags, ...parts) => { const head = Buffer.alloc(4); head.writeUInt32BE(flags); head[0] = version; return Buffer.concat([head, ...parts.map(p => Buffer.from(p))]); };
const u32 = (...values) => { const b = Buffer.alloc(values.length * 4); values.forEach((v, i) => b.writeUInt32BE(v, i * 4)); return b; };
// AAC-LC, 44.1 kHz (index 4), stereo, as in YouTube live itag 140.
const esds = box('esds', full(0, 0, [0x03, 0x19, 0x00, 0x01, 0x00, 0x04, 0x11, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x05, 0x02, 0x12, 0x10, 0x06, 0x01, 0x02]));
const moov = box('moov', box('mvhd', full(0, 0, Buffer.alloc(96))), box('trak', box('mdia', box('minf', box('stbl', box('stsd', full(0, 0, u32(1)), box('mp4a', Buffer.alloc(28), esds)))))));
// Shaped like a live segment: ftyp, moov, emsg, moof (default-base-is-moof, trun with sizes), mdat.
function segment(seq, samples = [`a${seq}`, `bb${seq}`, `ccc${seq}`]) {
  const moofFor = offset => box('moof', box('mfhd', full(0, 0, u32(seq))), box('traf', box('tfhd', full(0, 0x2002a, u32(1, 1, 1024, 0))),
    box('tfdt', full(1, 0, Buffer.alloc(8))), box('trun', full(0, 0x201, u32(samples.length, offset, ...samples.map(s => s.length))))));
  const size = moofFor(0).length;
  return Buffer.concat([box('ftyp', 'dash\0\0\0\0'), moov, box('emsg', full(0, 0, 'marker')), moofFor(size + 8), box('mdat', samples.join(''))]);
}
function frames(adts) {
  const list = [];
  for (let at = 0; at < adts.length;) {
    assert.equal(adts[at], 0xff); assert.equal(adts[at + 1], 0xf1);
    const length = ((adts[at + 3] & 3) << 11) | (adts[at + 4] << 3) | (adts[at + 5] >> 5);
    list.push({ profile: adts[at + 2] >> 6, rate: (adts[at + 2] >> 2) & 15, channels: ((adts[at + 2] & 1) << 2) | (adts[at + 3] >> 6), data: adts.subarray(at + 7, at + length).toString() });
    at += length;
  }
  return list;
}
function server({ head = 100, script = {}, expired = () => false } = {}) {
  const requests = [];
  const fetch = async url => {
    const sq = new URL(url).searchParams.get('sq'); requests.push(sq === null ? 'head' : Number(sq));
    const headers = { 'x-head-seqnum': String(head) };
    if (expired(url)) return new Response(null, { status: 403, headers });
    if (sq === null) return new Response(segment(head), { status: 200, headers });
    const n = Number(sq), action = script[n]?.shift?.();
    if (action === 204 || n > head) return new Response(null, { status: 204, headers });
    return new Response(segment(n), { status: 200, headers });
  };
  return { fetch, requests };
}
const live = async () => ({ url: 'https://x.googlevideo.com/videoplayback?live=1', headers: {} });
const noDelay = async () => {};
async function take(iterator, count) { const out = []; for (let i = 0; i < count; i++) { const { value, done } = await iterator.next(); if (done) break; out.push(value); } return out; }

test('a live MP4 segment becomes one ADTS frame per AAC sample', () => {
  const list = frames(segmentToAdts(segment(7)));
  assert.deepEqual(list.map(f => f.data), ['a7', 'bb7', 'ccc7']);
  for (const f of list) assert.deepEqual([f.profile, f.rate, f.channels], [1, 4, 2]);
});
test('live audio starts behind the live edge and continues segment by segment', async () => {
  const { fetch, requests } = server();
  const chunks = await take(liveSegments(fetch, live, { delay: noDelay }), 3);
  assert.deepEqual(requests, ['head', 97, 98, 99]);
  assert.deepEqual(chunks.map(c => frames(c)[0].data), ['a97', 'a98', 'a99']);
});
test('live audio waits for new segments and ends when the broadcast stops', async () => {
  const { fetch, requests } = server({ head: 10, script: { 8: [204, 204] } });
  const chunks = await take(liveSegments(fetch, live, { delay: noDelay, behind: 2, endAfter: 3 }), 20);
  // Segments 8, 9, 10; then three empty answers for segment 11 end the stream.
  assert.equal(chunks.length, 3);
  assert.deepEqual(requests, ['head', 8, 8, 8, 9, 10, 11, 11, 11]);
});
test('an expired live URL is refreshed and playback continues at the same segment', async () => {
  let refreshed = 0;
  const { fetch, requests } = server({ expired: url => !url.includes('fresh') && !url.endsWith('live=1') });
  const resolve = async refresh => { if (refresh) refreshed++; return { url: `https://x.googlevideo.com/videoplayback?live=1${refresh ? '&v=fresh' : ''}`, headers: {} }; };
  const chunks = await take(liveSegments(fetch, resolve, { delay: noDelay }), 2);
  assert.equal(refreshed, 1); assert.deepEqual(chunks.map(c => frames(c)[0].data), ['a97', 'a98']);
  assert.deepEqual(requests, ['head', 97, 97, 98]);
});
test('a live response is endless AAC without length or byte ranges and stops fetching when cancelled', async () => {
  const { fetch, requests } = server();
  const response = liveResponse(fetch, live, new Request('musical://media/x', { headers: { Range: 'bytes=0-' } }));
  assert.equal(response.status, 200); assert.equal(response.headers.get('Content-Type'), 'audio/aac');
  assert.equal(response.headers.get('Content-Length'), null); assert.equal(response.headers.get('Accept-Ranges'), null);
  const reader = response.body.getReader(); await reader.read(); await reader.read(); await reader.cancel();
  const count = requests.length; await new Promise(r => setTimeout(r, 20));
  assert.equal(requests.length, count);
});
test('cached live stubs are recognised, normal audio is not', () => {
  assert.equal(isLiveSegment(segment(1)), true);
  assert.equal(isLiveSegment(Buffer.concat([box('ftyp', 'M4A \0\0\0\0'), moov, box('mdat', Buffer.alloc(64))])), false);
  assert.equal(isLiveSegment(Buffer.from([0x1a, 0x45, 0xdf, 0xa3, 0, 0, 0, 0, 0, 0])), false);
});
