const { test } = require('node:test');
const assert = require('node:assert/strict');
const { youtubeId, trackFrom, Backend } = require('../src/backend.cjs');
test('accepts YouTube song URLs and IDs, rejects unrelated or unsafe URLs', () => {
  const id = 'dQw4w9WgXcQ';
  for (const value of [id, `https://youtu.be/${id}`, `https://music.youtube.com/watch?v=${id}&list=x`]) assert.equal(youtubeId(value), id);
  for (const value of ['https://evil.example/watch?v=dQw4w9WgXcQ', 'file:///etc/passwd', '--exec=sh', 'https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ', 'short']) assert.equal(youtubeId(value), null);
});
test('search entries omit channels and live streams', () => {
  assert.equal(trackFrom({ id: 'UCZGBua-dvwfSdcF9AskDIgw' }), null);
  assert.equal(trackFrom({ id: 'dQw4w9WgXcQ', is_live: true }), null);
  assert.equal(trackFrom({ id: 'dQw4w9WgXcQ', title: 'Song', duration: 60 }).title, 'Song');
});
test('invalid search inputs never start a backend process', async () => {
  const backend = new Backend('/tmp'); backend.run = () => { throw new Error('must not run'); };
  await assert.rejects(backend.search(''), /Enter a song/);
  await assert.rejects(backend.search('https://example.com/a'), /YouTube song link/);
});
test('overlapping preload and playback share one stream extraction', async () => {
  const backend = new Backend('/tmp'); let calls = 0, release;
  backend.run = async () => { calls++; await new Promise(resolve => { release = resolve; }); return { url: 'https://a.googlevideo.com/audio' }; };
  const first = backend.stream('dQw4w9WgXcQ'), second = backend.stream('dQw4w9WgXcQ');
  release(); const [a, b] = await Promise.all([first, second]);
  assert.equal(calls, 1); assert.equal(a, b); assert.equal(backend.pendingStreams.size, 0);
  await backend.stream('dQw4w9WgXcQ'); assert.equal(calls, 1);
});
test('failed extraction can retry and explicit Retry bypasses the cached URL', async () => {
  const backend = new Backend('/tmp'); let calls = 0;
  backend.run = async () => { if (++calls === 1) throw new Error('offline'); return { url: `https://a.googlevideo.com/audio?v=${calls}` }; };
  await assert.rejects(backend.stream('dQw4w9WgXcQ'), /offline/);
  const first = await backend.stream('dQw4w9WgXcQ');
  const refreshed = await backend.stream('dQw4w9WgXcQ', true);
  assert.notEqual(first.url, refreshed.url); assert.equal(calls, 3);
});
