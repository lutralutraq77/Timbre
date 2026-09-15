const { test } = require('node:test');
const assert = require('node:assert/strict');
const { AudioCache } = require('../src/audio-cache.cjs');
const entry = { url: 'https://a.googlevideo.com/audio', headers: {} };
function fixture(options = {}) {
  const data = Buffer.from('0123456789abcdefghij'), calls = [];
  const fetch = async (url, init) => {
    calls.push({ url, ...init });
    const range = /^bytes=(\d+)-(\d*)$/.exec(init.headers.Range || '');
    const start = range ? Number(range[1]) : 0;
    const end = range?.[2] ? Math.min(Number(range[2]), data.length - 1) : data.length - 1;
    const headers = { 'Content-Type': 'audio/mp4', 'Content-Length': String(end - start + 1) };
    if (range) headers['Content-Range'] = `bytes ${start}-${end}/${data.length}`;
    return new Response(init.method === 'HEAD' ? null : data.subarray(start, end + 1), { status: range ? 206 : 200, headers });
  };
  return { data, calls, cache: new AudioCache(fetch, { bytes: 8, ...options }) };
}
test('warm buffer and remote remainder reproduce every audio byte exactly once', async () => {
  const { cache, data, calls } = fixture(); await cache.warm(entry);
  const response = await cache.respond(new Request('https://local/audio', { headers: { Range: 'bytes=0-' } }), entry);
  assert.equal(response.status, 206); assert.equal(response.headers.get('Content-Range'), 'bytes 0-19/20');
  assert.deepEqual(Buffer.from(await response.arrayBuffer()), data);
  assert.deepEqual(calls.map(call => call.headers.Range), ['bytes=0-7', 'bytes=8-19']);
});
test('seeking inside the buffer needs no network request', async () => {
  const { cache, calls } = fixture(); await cache.warm(entry);
  const response = await cache.respond(new Request('https://local/audio', { headers: { Range: 'bytes=3-6' } }), entry);
  assert.equal(await response.text(), '3456'); assert.equal(calls.length, 1);
});
test('seeking across the buffer boundary joins the correct ranges', async () => {
  const { cache } = fixture(); await cache.warm(entry);
  const response = await cache.respond(new Request('https://local/audio', { headers: { Range: 'bytes=5-12' } }), entry);
  assert.equal(await response.text(), '56789abc');
});
test('uncached seeks forward to the original stream', async () => {
  const { cache, calls } = fixture(); await cache.warm(entry);
  const response = await cache.respond(new Request('https://local/audio', { headers: { Range: 'bytes=12-15' } }), entry);
  assert.equal(await response.text(), 'cdef'); assert.equal(calls.at(-1).headers.Range, 'bytes=12-15');
});
test('full GET and HEAD preserve content length and status', async () => {
  const { cache, data } = fixture(); await cache.warm(entry);
  const response = await cache.respond(new Request('https://local/audio'), entry);
  assert.equal(response.status, 200); assert.deepEqual(Buffer.from(await response.arrayBuffer()), data);
  const head = await cache.respond(new Request('https://local/audio', { method: 'HEAD' }), entry);
  assert.equal(head.headers.get('Content-Length'), '20'); assert.equal(await head.text(), '');
});
test('cache has a fixed size and evicts the oldest track', async () => {
  const { cache } = fixture({ entries: 2 });
  for (const url of ['a', 'b', 'c']) await cache.warm({ ...entry, url });
  assert.deepEqual([...cache.cache.keys()], ['b', 'c']);
});
test('servers ignoring Range do not cause an unbounded background download', async () => {
  let cancelled = false;
  const cache = new AudioCache(async () => new Response(new ReadableStream({ cancel() { cancelled = true; } }), { status: 200 }));
  assert.equal(await cache.warm(entry), false); assert.equal(cancelled, true); assert.equal(cache.cache.size, 0);
});
test('failed buffering is optional and does not poison the next attempt', async () => {
  let calls = 0;
  const cache = new AudioCache(async () => { calls++; throw new Error('offline'); });
  assert.equal(await cache.warm(entry), false); assert.equal(await cache.warm(entry), false);
  assert.equal(calls, 2); assert.equal(cache.pending.size, 0);
});
test('cached bytes arrive before the tail network response', async () => {
  const { cache } = fixture(); await cache.warm(entry);
  let release;
  cache.fetch = () => new Promise(resolve => { release = resolve; });
  const response = await cache.respond(new Request('https://local/audio'), entry);
  const reader = response.body.getReader();
  assert.equal(Buffer.from((await reader.read()).value).toString(), '01234567');
  const tail = reader.read();
  await new Promise(resolve => setImmediate(resolve));
  release(new Response('89abcdefghij', { status: 206, headers: { 'Content-Range': 'bytes 8-19/20' } }));
  assert.equal(Buffer.from((await tail).value).toString(), '89abcdefghij');
  assert.equal((await reader.read()).done, true);
});
test('a mismatched tail is rejected rather than corrupting audio', async () => {
  const { cache } = fixture(); await cache.warm(entry);
  cache.fetch = async () => new Response('wrong', { status: 200 });
  const response = await cache.respond(new Request('https://local/audio'), entry);
  await assert.rejects(response.arrayBuffer(), /Audio range changed/);
});
