const { test } = require('node:test');
const assert = require('node:assert/strict');
const { fetchMedia } = require('../src/media-fetch.cjs');
const data = Buffer.from('abcdefghijkl');
const entry = { url: 'https://a.googlevideo.com/a', headers: {}, contentLength: data.length, mimeType: 'audio/mp4', requireBoundedRange: true, rangeChunkSizeBytes: 4 };
function server(calls) { return async (_url, options) => {
  const range = new Headers(options.headers).get('Range'); calls.push(range);
  const [, a, b] = /^bytes=(\d+)-(\d+)$/.exec(range); const start = Number(a), end = Number(b);
  return new Response(data.subarray(start, end + 1), { status: 206, headers: { 'Content-Range': `bytes ${start}-${end}/${data.length}` } });
}; }
test('bounded engine ranges form a continuous body for playback and downloads', async () => {
  const calls = [], response = await fetchMedia(server(calls), entry);
  assert.equal(response.status, 200); assert.equal(await response.text(), data.toString());
  assert.deepEqual(calls, ['bytes=0-3', 'bytes=4-7', 'bytes=8-11']);
});
test('seeking and suffix requests retain exact byte offsets across chunks', async () => {
  for (const [range, expected] of [['bytes=3-9', 'defghij'], ['bytes=9-', 'jkl'], ['bytes=-3', 'jkl']]) {
    const response = await fetchMedia(server([]), entry, { headers: { Range: range } });
    assert.equal(response.status, 206); assert.equal(await response.text(), expected);
  }
});
test('invalid ranges and HEAD do not issue media requests', async () => {
  const fetch = () => assert.fail('unnecessary request');
  assert.equal((await fetchMedia(fetch, entry, { headers: { Range: 'bytes=20-' } })).status, 416);
  const head = await fetchMedia(fetch, entry, { method: 'HEAD' }); assert.equal(head.headers.get('Content-Length'), '12');
});
test('truncated or rejected range data cannot silently corrupt audio', async () => {
  const truncated = await fetchMedia(async () => new Response('ab', { status: 206, headers: { 'Content-Range': 'bytes 0-3/12' } }), entry);
  await assert.rejects(truncated.text(), /incomplete/);
  const rejected = await fetchMedia(async () => new Response(null, { status: 403 }), entry);
  await assert.rejects(rejected.text(), /rejected/);
});
