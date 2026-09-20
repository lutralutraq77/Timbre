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
