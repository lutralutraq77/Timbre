const { test } = require('node:test');
const assert = require('node:assert/strict');
const { youtubeId, trackFrom, Backend: RealBackend } = require('../src/backend.cjs');
class Backend extends RealBackend {
  constructor(...args) { super(...args); this.engine = { extract: async () => ({ url: 'https://a.googlevideo.com/audio' }), close() {} }; }
}
test('accepts YouTube song URLs and IDs, rejects unrelated or unsafe URLs', () => {
  const id = 'dQw4w9WgXcQ';
  for (const value of [id, `https://youtu.be/${id}`, `https://music.youtube.com/watch?v=${id}&list=x`]) assert.equal(youtubeId(value), id);
  for (const value of ['https://evil.example/watch?v=dQw4w9WgXcQ', 'file:///etc/passwd', '--exec=sh', 'https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ', 'short']) assert.equal(youtubeId(value), null);
});
test('search entries omit channels; live streams only where asked for', () => {
  assert.equal(trackFrom({ id: 'UCZGBua-dvwfSdcF9AskDIgw' }), null);
  assert.equal(trackFrom({ id: 'dQw4w9WgXcQ', is_live: true }), null);
  assert.equal(trackFrom({ id: 'dQw4w9WgXcQ', live_status: 'is_live' }), null);
  assert.equal(trackFrom({ id: 'dQw4w9WgXcQ', title: 'Radio', live_status: 'is_live' }, true).title, 'Radio');
  assert.equal(trackFrom({ id: 'dQw4w9WgXcQ', title: 'Song', duration: 60 }).title, 'Song');
});
test('invalid search inputs never start a backend process', async () => {
  const backend = new Backend('/tmp'); backend.run = () => { throw new Error('must not run'); };
  await assert.rejects(backend.search(''), /Enter a song/);
  await assert.rejects(backend.search('https://example.com/a'), /YouTube song link/);
});
test('overlapping preload and playback share the original engine extraction', async () => {
  const backend = new Backend('/tmp'); let calls = 0, release;
  backend.engine.extract = async () => { calls++; await new Promise(resolve => { release = resolve; }); return { url: 'https://a.googlevideo.com/audio' }; };
  const first = backend.stream('dQw4w9WgXcQ'), second = backend.stream('dQw4w9WgXcQ');
  release(); const [a, b] = await Promise.all([first, second]);
  assert.equal(calls, 1); assert.equal(a, b); assert.equal(backend.pendingStreams.size, 0);
  await backend.stream('dQw4w9WgXcQ'); assert.equal(calls, 1);
});
test('Retry refreshes the original cipher configuration and excludes the failed profile', async () => {
  const backend = new Backend('/tmp'), requests = [];
  backend.engine.extract = async (...args) => { requests.push(args); return { url: `https://a.googlevideo.com/audio?v=${requests.length}`, profile: 'WEB' }; };
  const first = await backend.stream('dQw4w9WgXcQ');
  const refreshed = await backend.stream('dQw4w9WgXcQ', true);
  assert.notEqual(first.url, refreshed.url);
  assert.deepEqual(requests[1], ['dQw4w9WgXcQ', true, ['WEB']]);
});
test('engine transport metadata survives extraction and expired URLs are replaced', async () => {
  const backend = new Backend('/tmp'); let calls = 0;
  backend.engine.extract = async () => { calls++; return { url: 'https://a.googlevideo.com/audio', mimeType: 'audio/webm', contentLength: 20000, requireBoundedRange: true, rangeChunkSizeBytes: 512, expires: Date.now() - 1 }; };
  const stream = await backend.stream('dQw4w9WgXcQ');
  assert.equal(stream.extension, 'webm'); assert.equal(stream.requireBoundedRange, true); assert.equal(stream.contentLength, 20000);
  await backend.stream('dQw4w9WgXcQ'); assert.equal(calls, 2);
});
test('engine failures release pending state and do not silently use yt-dlp playback', async () => {
  const backend = new Backend('/tmp'); backend.run = () => assert.fail('legacy extractor must not run');
  backend.engine.extract = async () => { throw new Error('engine failed'); };
  await assert.rejects(backend.stream('dQw4w9WgXcQ'), /engine failed/);
  assert.equal(backend.pendingStreams.size, 0);
});
test('unsupported media hosts are rejected before being cached', async () => {
  const backend = new Backend('/tmp');
  for (const url of ['http://a.googlevideo.com/audio', 'https://googlevideo.com.evil.example/audio', 'file:///etc/passwd']) {
    backend.engine.extract = async () => ({ url });
    await assert.rejects(backend.stream('dQw4w9WgXcQ'), /unsupported stream/);
    assert.equal(backend.cache.size, 0);
  }
});
test('metadata requests retain bounded transient recovery and distinguish account restrictions', async () => {
  const { requestError } = require('../src/backend.cjs');
  const backend = new Backend('/tmp', { delay: async () => {} }); let calls = 0;
  backend.runOnce = async () => { if (++calls === 1) throw requestError('Sign in to confirm you are not a bot'); return {}; };
  await backend.run([]); assert.equal(calls, 2);
  assert.equal(requestError('Sign in to confirm your age').retryable, false);
  assert.equal(requestError('Connection reset').retryable, true);
});
test('failed clients are retained for five minutes and a cipher refresh clears failures', async () => {
  const backend = new Backend('/tmp'), requests = []; let profile = 'WEB', configRefreshed = false;
  backend.engine.extract = async (...args) => { requests.push(args); return { url: 'https://a.googlevideo.com/audio', profile, configRefreshed }; };
  await backend.stream('dQw4w9WgXcQ'); profile = 'VISIONOS'; await backend.stream('dQw4w9WgXcQ', true);
  backend.cache.delete('dQw4w9WgXcQ'); await backend.stream('dQw4w9WgXcQ'); assert.deepEqual(requests.at(-1)[2], ['WEB']);
  configRefreshed = true; await backend.stream('dQw4w9WgXcQ', true); assert.equal(backend.failedClients.size, 0);
});
test('recommendations share one helper request, cache results and isolate callers', async () => {
 const backend=new Backend('/tmp');let calls=0,release;
 backend.run=async()=>{calls++;await new Promise(r=>{release=r;});return {entries:[{id:'dQw4w9WgXcQ',title:'Song',duration:60}]};};
 const track={id:'pk9qhimEE-w'};const first=backend.related(track),second=backend.related(track);release();
 const [a,b]=await Promise.all([first,second]);assert.equal(calls,1);a[0].title='Changed';assert.equal(b[0].title,'Song');
 assert.equal((await backend.related(track))[0].title,'Song');assert.equal(calls,1);
 backend.relatedCache.get(track.id).expires=0;const fresh=backend.related(track);release();await fresh;assert.equal(calls,2);
 backend.close();await assert.rejects(backend.related(track),/closed/);
});
test('failed recommendations can retry and the cache stays bounded', async () => {
 const backend=new Backend('/tmp');backend.run=async()=>{throw new Error('offline');};
 await assert.rejects(backend.related({id:'dQw4w9WgXcQ'}),/offline/);assert.equal(backend.pendingRelated.size,0);
 backend.run=async()=>({entries:[{id:'dQw4w9WgXcQ',title:'Song',duration:60}]});
 for(let i=0;i<55;i++)await backend.related({id:String(i).padStart(11,'0')});
 assert.equal(backend.relatedCache.size,50);
});
