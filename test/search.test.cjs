const { test } = require('node:test');
const assert = require('node:assert/strict');
const { MusicSearch, parseSongs, parseSuggestions } = require('../src/search.cjs');
const item = { playlistItemData: { videoId: 'dQw4w9WgXcQ' }, flexColumns: [
  { musicResponsiveListItemFlexColumnRenderer: { text: { runs: [{ text: 'Song' }] } } },
  { musicResponsiveListItemFlexColumnRenderer: { text: { runs: [{ text: '3:33' }] } } }
] };
const response = { contents: [{ musicResponsiveListItemRenderer: item }] };
function fixture(fetch) { const search = new MusicSearch(fetch); search.context = { client: { clientName: 'WEB_REMIX' } }; return search; }
test('music results include playable songs, duration and no duplicate IDs', () => {
  const songs = parseSongs({ contents: [response, response, { musicResponsiveListItemRenderer: { flexColumns: [] } }] });
  assert.equal(songs.length, 1); assert.equal(songs[0].duration, 213); assert.equal(songs[0].title, 'Song');
});
test('suggestions include completion text and directly playable songs', () => {
  const result = parseSuggestions({ contents: [response, { searchSuggestionRenderer: { suggestion: { runs: [{ text: 'Rick ' }, { text: 'Astley' }] } } }] });
  assert.deepEqual(result.terms, ['Rick Astley']); assert.equal(result.songs.length, 1);
});
test('repeated and concurrent searches use one request and normalize whitespace', async () => {
  let calls = 0; const search = fixture(async () => { calls++; return Response.json(response); });
  await Promise.all([search.request('search', ' Rick  Astley '), search.request('search', 'Rick Astley')]);
  await search.request('search', 'rick astley'); assert.equal(calls, 1);
});
test('typing a new query aborts the old request without aborting suggestions', async () => {
  const signals = [];
  const search = fixture((_url, options) => new Promise((resolve, reject) => {
    signals.push(options.signal); options.signal.addEventListener('abort', () => reject(options.signal.reason));
    if (JSON.parse(options.body).query === 'new') resolve(Response.json(response));
  }));
  const old = search.request('search', 'old'); const rejection = assert.rejects(old, /abort/i);
  await new Promise(resolve => setImmediate(resolve));
  const result = await search.request('search', 'new'); await rejection;
  assert.equal(signals[0].aborted, true); assert.equal(result.length, 1);
});
test('failed searches can retry without a poisoned cache', async () => {
  let calls = 0; const search = fixture(async () => ++calls === 1 ? new Response('', { status: 503 }) : Response.json(response));
  await assert.rejects(search.request('search', 'song'), /unavailable/);
  assert.equal((await search.request('search', 'song')).length, 1);
});
test('clearing search aborts both results and suggestions', async () => {
  const signals = []; const search = fixture((_url, options) => new Promise((_resolve, reject) => {
    signals.push(options.signal); options.signal.addEventListener('abort', () => reject(options.signal.reason));
  }));
  const a = search.request('search', 'song'), b = search.request('suggest', 'song');
  const checks = Promise.all([assert.rejects(a), assert.rejects(b)]);
  await new Promise(resolve => setImmediate(resolve)); search.cancel(); await checks;
  assert.ok(signals.every(signal => signal.aborted)); assert.equal(search.active.size, 0);
});

test('N-Zik recommended songs use the renderer watch endpoint', () => {
  const recommended = { ...item, playlistItemData: undefined, navigationEndpoint: { watchEndpoint: { videoId: 'dQw4w9WgXcQ' } } };
  const result = parseSuggestions({ contents: [{ musicResponsiveListItemRenderer: recommended }, {
    searchSuggestionRenderer: { navigationEndpoint: { searchEndpoint: { query: 'Rick Astley' } } }
  }] });
  assert.equal(result.songs[0].id, 'dQw4w9WgXcQ');
  assert.deepEqual(result.terms, ['Rick Astley']);
});
test('startup preparation shares bootstrap with typing and retries after failure', async () => {
  let calls = 0;
  const search = new MusicSearch(async () => {
    calls++;
    if (calls === 1) return new Response('', { status: 503 });
    return new Response('"INNERTUBE_CLIENT_VERSION":"test-version"');
  });
  await assert.rejects(search.client(), /unavailable/);
  const [first, second] = await Promise.all([search.client(), search.client()]);
  assert.equal(first, second);
  assert.equal(first.client.clientVersion, 'test-version');
  await search.client(); assert.equal(calls, 2);
});
