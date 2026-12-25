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

test('combined search preserves the best-match cover card and channel artist', () => {
  const cover = { musicCardShelfRenderer: {
    title: { runs: [{ text: 'The Plot In You - Silence (MAPHRA Vocal Cover)' }] },
    onTap: { watchEndpoint: { videoId: 'M1IZdScIFew' } },
    subtitle: { runs: [{ text: 'MAPHRA', navigationEndpoint: { browseEndpoint: {
      browseEndpointContextSupportedConfigs: { browseEndpointContextMusicConfig: { pageType: 'MUSIC_PAGE_TYPE_USER_CHANNEL' } }
    } } }, { text: '3:12' }] }
  } };
  const duplicate = { musicResponsiveListItemRenderer: { ...item, playlistItemData: { videoId: 'M1IZdScIFew' } } };
  const songs = parseSongs({ contents: [cover, response, duplicate] });
  assert.equal(songs[0].id, 'M1IZdScIFew'); assert.equal(songs[0].artist, 'MAPHRA');
  assert.equal(songs[0].duration, 192); assert.equal(songs.length, 2);
});
test('normal search does not exclude videos with the released-song filter', async () => {
  let body;
  const search = fixture(async (_url, options) => { body = JSON.parse(options.body); return Response.json(response); });
  await search.request('search', 'silence maphra');
  assert.equal(body.query, 'silence maphra'); assert.equal(body.params, undefined);
});
test('artist details follow the track browse ID and coalesce repeated requests',async()=>{
 let calls=0;const id='UC'+'a'.repeat(22);const service=new MusicSearch(async(url,options)=>{
  calls++;if(!options?.body)return new Response('"INNERTUBE_CLIENT_VERSION":"test"');
  const body=JSON.parse(options.body);assert.equal(body.browseId,id);
  return new Response(JSON.stringify({header:{musicImmersiveHeaderRenderer:{title:{runs:[{text:'Artist'}]},description:{runs:[{text:'Artist biography from YouTube Music'}]},thumbnail:{musicThumbnailRenderer:{thumbnail:{thumbnails:[{url:'https://lh3.googleusercontent.com/artist'}]}}}}}}));
 });
 const track={id:'12345678901',kind:'youtube',artistId:id};const[a,b]=await Promise.all([service.artist(track),service.artist(track)]);
 assert.equal(calls,2);assert.equal(a.artistId,id);assert.match(a.description,/YouTube Music/);assert.match(b.artwork,/googleusercontent/);await service.artist(track);assert.equal(calls,2);
});
test('old saved songs resolve only their own attached artist, not a recommendation',async()=>{
 const id='UC'+'b'.repeat(22);const service=new MusicSearch(async(url,options)=>{
  if(!options?.body)return new Response('"INNERTUBE_CLIENT_VERSION":"test"');
  if(url.includes('/next?'))return new Response(JSON.stringify({items:[{playlistPanelVideoRenderer:{videoId:'other-song1',longBylineText:{runs:[{navigationEndpoint:{browseEndpoint:{browseId:'UC'+'c'.repeat(22)}}}]}}},{playlistPanelVideoRenderer:{videoId:'12345678901',longBylineText:{runs:[{navigationEndpoint:{browseEndpoint:{browseId:id}}}]}}}]}));
  assert.equal(JSON.parse(options.body).browseId,id);return new Response(JSON.stringify({header:{musicImmersiveHeaderRenderer:{title:{runs:[{text:'Correct artist'}]}}}}));
 });assert.equal((await service.artist({id:'12345678901',kind:'youtube'})).name,'Correct artist');
 await assert.rejects(service.artist({id:'local:track',kind:'local'}),/no associated/);
});

test('artist header artwork accepts the current YouTube host and rejects lookalikes',async()=>{
 const {cleanArtistMetadata}=require('../src/search.cjs');
 const artistId='UC'+'a'.repeat(22);
 const artwork='https://yt3.googleusercontent.com/artist=w2880-h1200-l90-rj';
 const service=fixture(async()=>Response.json({header:{musicImmersiveHeaderRenderer:{
  title:{runs:[{text:'Artist'}]},thumbnail:{musicThumbnailRenderer:{thumbnail:{thumbnails:[
   {url:'https://yt3.googleusercontent.com/artist=w540-h225',width:540,height:225},
   {url:artwork,width:2880,height:1200}
  ]}}}
 }}}));
 const result=await service.artist({kind:'youtube',id:'dQw4w9WgXcQ',artistId});
 assert.equal(result.artwork,artwork);
 assert.equal(cleanArtistMetadata({artist:result}).artist.artwork,artwork);
 for(const url of ['https://yt3.googleusercontent.com.evil.test/image','http://yt3.googleusercontent.com/image'])
  assert.equal(cleanArtistMetadata({artist:{...result,artwork:url}}).artist.artwork,'');
});

test('music results retain associated album names and YouTube Music cover thumbnails',()=>{
 const row=JSON.parse(JSON.stringify(item));
 row.flexColumns[1].musicResponsiveListItemFlexColumnRenderer.text.runs.push({text:'Album title',navigationEndpoint:{browseEndpoint:{browseEndpointContextSupportedConfigs:{browseEndpointContextMusicConfig:{pageType:'MUSIC_PAGE_TYPE_ALBUM'}}}}});
 row.thumbnail={musicThumbnailRenderer:{thumbnail:{thumbnails:[{url:'https://lh3.googleusercontent.com/album-cover'}]}}};
 const result=parseSongs({musicResponsiveListItemRenderer:row})[0];
 assert.equal(result.album,'Album title');assert.equal(result.artwork,'https://lh3.googleusercontent.com/album-cover');
});
const runs = (text, browseId, pageType) => ({ runs: [{ text, ...(browseId ? { navigationEndpoint: { browseEndpoint: { browseId, browseEndpointContextSupportedConfigs: { browseEndpointContextMusicConfig: { pageType } } } } } : {}) }] });
const thumb = name => ({ musicThumbnailRenderer: { thumbnail: { thumbnails: [{ url: 'https://lh3.googleusercontent.com/' + name }] } } });
const column = text => ({ musicResponsiveListItemFlexColumnRenderer: { text } });
const card = (title, id, subtitle) => ({ musicTwoRowItemRenderer: { title: runs(title), subtitle: runs(subtitle), navigationEndpoint: { browseEndpoint: { browseId: id } }, thumbnailRenderer: thumb(id) } });
const carousel = (title, ...contents) => ({ musicCarouselShelfRenderer: { header: { musicCarouselShelfBasicHeaderRenderer: { title: runs(title) } }, contents } });
const ARTIST = 'UC' + 'a'.repeat(22), OTHER = 'UC' + 'b'.repeat(22);
const artistPage = { header: { musicImmersiveHeaderRenderer: { title: runs('The Band'), thumbnail: thumb('band'), monthlyListenerCount: runs('2M monthly audience') } }, contents: [
  { musicShelfRenderer: { title: runs('Top songs', 'VLOLAKfixture'), contents: [{ musicResponsiveListItemRenderer: { playlistItemData: { videoId: 'dQw4w9WgXcQ' }, flexColumns: [column(runs('Hit')), column(runs('The Band', ARTIST, 'MUSIC_PAGE_TYPE_ARTIST')), column(runs('1B plays')), column(runs('First', 'MPREb_first01', 'MUSIC_PAGE_TYPE_ALBUM'))] } }] } },
  carousel('Albums', card('First', 'MPREb_first01', 'Album • 1999')), carousel('Singles & EPs', card('Small', 'MPREb_small01', '2001')),
  carousel('Fans might also like', card('Neighbour', OTHER, '1M')), carousel('Videos', { musicTwoRowItemRenderer: { title: runs('Clip'), navigationEndpoint: { watchEndpoint: { videoId: 'M1IZdScIFew' } } } }),
  { musicDescriptionShelfRenderer: { description: runs('A band.') } }] };
test('artist-only search returns artists with ids and pictures, skipping songs', async () => {
  let body; const search = fixture(async (_url, options) => { body = JSON.parse(options.body); return Response.json({ contents: [{ musicResponsiveListItemRenderer: { navigationEndpoint: { browseEndpoint: { browseId: ARTIST } }, thumbnail: thumb('band'), flexColumns: [column(runs('The Band')), column(runs('Artist'))] } }, response] }); });
  assert.deepEqual(await search.request('artists', 'band'), [{ id: ARTIST, name: 'The Band', artwork: 'https://lh3.googleusercontent.com/band' }]); assert.ok(body.params);
});
test('artist page separates songs, albums, singles and similar artists', async () => {
  let calls = 0; const search = fixture(async () => { calls++; return Response.json(artistPage); });
  const [page] = await Promise.all([search.artistPage({ id: ARTIST }), search.artistPage({ id: ARTIST })]); assert.equal(calls, 1);
  assert.equal(page.name, 'The Band'); assert.equal(page.moreSongs, 'VLOLAKfixture'); assert.equal(page.listeners, '2M monthly audience'); assert.equal(page.description, 'A band.');
  assert.deepEqual(page.songs.map(t => [t.id, t.artist, t.artistId, t.album, t.albumId]), [['dQw4w9WgXcQ', 'The Band', ARTIST, 'First', 'MPREb_first01']]);
  assert.deepEqual(page.albums.map(a => [a.title, a.year]), [['First', '1999']]); assert.deepEqual(page.singles.map(a => a.title), ['Small']); assert.deepEqual(page.similar.map(a => a.id), [OTHER]);
});
test('an artist known only by name is matched exactly, never guessed', async () => {
  const search = fixture(async url => Response.json(url.includes('/search') ? { contents: [{ musicResponsiveListItemRenderer: { navigationEndpoint: { browseEndpoint: { browseId: ARTIST } }, flexColumns: [column(runs('The Band'))] } }] } : artistPage));
  assert.equal((await search.artistPage({ name: 'the band' })).artistId, ARTIST);
  await assert.rejects(search.artistPage({ name: 'Band' }), /no page/);
});
test('a failed artist page can be retried', async () => {
  let calls = 0; const search = fixture(async () => ++calls === 1 ? new Response('', { status: 500 }) : Response.json(artistPage));
  await assert.rejects(search.artistPage({ id: ARTIST }), /unavailable/); assert.equal((await search.artistPage({ id: ARTIST })).name, 'The Band');
});
test('album page fills in the artist, cover, year and song lengths', async () => {
  const search = fixture(async () => Response.json({ header: { musicResponsiveHeaderRenderer: { title: runs('First'), straplineTextOne: runs('The Band', ARTIST, 'MUSIC_PAGE_TYPE_ARTIST'), subtitle: { runs: [{ text: 'Album' }, { text: ' • ' }, { text: '1999' }] }, thumbnail: thumb('cover') } },
    contents: { musicShelfRenderer: { contents: [{ musicResponsiveListItemRenderer: { ...item, flexColumns: [column(runs('Hit')), column({})], fixedColumns: [{ musicResponsiveListItemFixedColumnRenderer: { text: runs('4:05') } }] } }] } } }));
  const album = await search.albumPage('MPREb_first01'), [song] = album.songs;
  assert.deepEqual([album.title, album.artist, album.artistId, album.year], ['First', 'The Band', ARTIST, '1999']);
  assert.deepEqual([song.artist, song.artistId, song.album, song.duration, song.artwork], ['The Band', ARTIST, 'First', 245, 'https://lh3.googleusercontent.com/cover']);
  await assert.rejects(search.albumPage('../x'), /not available/);
});
test("an artist's best-match card names its songs and yields real artists and albums without another request", async () => {
  let calls = 0; const albumRow = { navigationEndpoint: { browseEndpoint: { browseId: 'MPREb_first01' } }, thumbnail: thumb('cover'), flexColumns: [column(runs('First')), column({ runs: [{ text: 'Album' }, runs('The Band', ARTIST, 'MUSIC_PAGE_TYPE_ARTIST').runs[0], { text: '1999' }] })] };
  const search = fixture(async () => { calls++; return Response.json({ contents: [{ musicCardShelfRenderer: { title: runs('The Band', ARTIST, 'MUSIC_PAGE_TYPE_ARTIST'), subtitle: runs('Artist'), thumbnail: thumb('band'), contents: [{ musicResponsiveListItemRenderer: item }] } }, { musicResponsiveListItemRenderer: albumRow }] }); });
  const [song] = await search.request('search', 'The  Band'); assert.equal(song.artist, 'The Band'); assert.equal(song.artistId, ARTIST);
  assert.deepEqual(search.collections('the band'), { artists: [{ id: ARTIST, name: 'The Band', artwork: 'https://lh3.googleusercontent.com/band' }], albums: [{ id: 'MPREb_first01', title: 'First', artist: 'The Band', artistId: ARTIST, year: '1999', artwork: 'https://lh3.googleusercontent.com/cover' }] });
  assert.equal(calls, 1); assert.deepEqual(search.collections('unknown'), { artists: [], albums: [] });
});
test('search still works when the start page has no client version', async () => {
  let pages = 0, version;
  const search = new MusicSearch(async (_url, options) => {
    if (!options.body) { pages++; return new Response('<title>Before you continue</title>'); }
    version = JSON.parse(options.body).context.client.clientVersion; return Response.json(response);
  });
  assert.equal((await search.request('search', 'song')).length, 1);
  const [, year, month, day] = /^1\.(\d{4})(\d{2})(\d{2})\.\d{2}\.\d{2}$/.exec(version), age = Date.now() - Date.parse(`${year}-${month}-${day}`);
  assert.ok(age > 0 && age < 9 * 24 * 60 * 60 * 1000);
  await search.request('search', 'another song'); assert.equal(pages, 1);
  search.fallbackUntil = 0; await search.request('search', 'third song'); assert.equal(pages, 2);
});
test('a search that loses its connection is tried once more, then explains itself', async () => {
  let calls = 0; const flaky = fixture(async () => { if (++calls === 1) throw new TypeError('fetch failed'); return Response.json(response); });
  assert.equal((await flaky.request('search', 'song')).length, 1); assert.equal(calls, 2);
  calls = 0; const offline = fixture(async () => { calls++; throw new TypeError('fetch failed'); });
  await assert.rejects(offline.request('search', 'song'), /Check your connection/); assert.equal(calls, 2);
});
test('a search cancelled by typing is not sent again', async () => {
  let calls = 0; const search = fixture((_url, options) => { calls++; return new Promise((_resolve, reject) => options.signal.addEventListener('abort', () => reject(options.signal.reason))); });
  const job = search.request('search', 'song'), rejection = assert.rejects(job, /abort/i);
  await new Promise(resolve => setImmediate(resolve)); search.cancel(); await rejection; assert.equal(calls, 1);
});
test('a client version that is no longer accepted is replaced within the same search', async () => {
  const versions = [], search = new MusicSearch(async (_url, options) => {
    if (!options.body) return new Response('"INNERTUBE_CLIENT_VERSION":"new"');
    versions.push(JSON.parse(options.body).context.client.clientVersion); return versions.at(-1) === 'new' ? Response.json(response) : new Response('', { status: 400 });
  });
  search.context = { client: { clientName: 'WEB_REMIX', clientVersion: 'old' } };
  assert.equal((await search.request('search', 'song')).length, 1); assert.deepEqual(versions, ['old', 'new']);
  const refused = fixture(async () => new Response('', { status: 400 })); refused.client = async () => ({ client: {} });
  await assert.rejects(refused.request('search', 'song'), /temporarily unavailable/);
});
test('an answer cut off halfway is fetched again, and an unreadable one is explained', async () => {
  let calls = 0; const cut = fixture(async () => ++calls === 1 ? new Response(new ReadableStream({ start: c => c.error(new TypeError('terminated')) })) : Response.json(response));
  assert.equal((await cut.request('search', 'song')).length, 1); assert.equal(calls, 2);
  await assert.rejects(fixture(async () => new Response('<html>')).request('search', 'song'), /temporarily unavailable/);
});
test('an unreachable service is reported within fifteen seconds', async t => {
  const limits = []; let now = 0; t.mock.method(Date, 'now', () => now);
  t.mock.method(AbortSignal, 'timeout', ms => { limits.push(ms); return new AbortController().signal; });
  const search = fixture(async () => { now += limits.at(-1); throw new DOMException('', 'TimeoutError'); });
  await assert.rejects(search.request('search', 'song'), /Check your connection/); assert.deepEqual(limits, [8000, 7000]);
});
