const { VIDEO_ID } = require('./backend.cjs');
const UA = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36';
function collect(value, key, found = []) {
  if (!value || typeof value !== 'object') return found;
  if (value[key]) found.push(value[key]);
  for (const child of Object.values(value)) collect(child, key, found);
  return found;
}
const ARTIST_ID = /^UC[\w-]{22}$/, ALBUM_ID = /^MPREb_[\w-]{5,40}$/, LIST_ID = /^VL[\w-]{5,80}$/;
// YouTube Music's own filter for "artists only" search results.
const ARTISTS_ONLY = 'EgWKAQIgAWoKEAkQChAFEAMQBA%3D%3D';
const textOf = value => (value?.runs || []).map(run => run.text || '').join('') || value?.simpleText || '';
const imageOf = value => collect(value, 'thumbnails').flat().map(t => t.url).filter(safeArtistImage).at(-1) || '';
function parseArtists(data) {
  const artists = new Map();
  for (const item of collect(data, 'musicResponsiveListItemRenderer')) {
    const id = item.navigationEndpoint?.browseEndpoint?.browseId, name = textOf(item.flexColumns?.[0]?.musicResponsiveListItemFlexColumnRenderer?.text);
    if (ARTIST_ID.test(id || '') && name && !artists.has(id)) artists.set(id, { id, name: name.slice(0, 300), artwork: imageOf(item.thumbnail) });
  }
  return [...artists.values()].slice(0, 20);
}
function parseArtistPage(data, id) {
  const header = ['musicImmersiveHeaderRenderer', 'musicVisualHeaderRenderer', 'musicResponsiveHeaderRenderer', 'musicDetailHeaderRenderer'].flatMap(key => collect(data, key))[0] || {};
  const name = textOf(header.title).slice(0, 300), shelf = collect(data, 'musicShelfRenderer')[0];
  const more = [shelf?.bottomEndpoint, shelf?.title?.runs?.[0]?.navigationEndpoint].map(e => e?.browseEndpoint?.browseId).find(x => LIST_ID.test(x || '')) || '';
  const albums = [], singles = [], similar = [], seen = new Set();
  for (const row of collect(data, 'musicCarouselShelfRenderer')) {
    const title = textOf(row.header?.musicCarouselShelfBasicHeaderRenderer?.title);
    for (const { musicTwoRowItemRenderer: item } of row.contents || []) {
      const browseId = item?.navigationEndpoint?.browseEndpoint?.browseId || '', label = textOf(item?.title).slice(0, 500);
      if (!label || seen.has(browseId)) continue;
      const artwork = imageOf(item.thumbnailRenderer);
      if (ARTIST_ID.test(browseId)) { seen.add(browseId); similar.push({ id: browseId, name: label, artwork }); }
      else if (ALBUM_ID.test(browseId)) { seen.add(browseId); (/single|\bEPs?\b/i.test(title) ? singles : albums).push({ id: browseId, title: label, artist: name, year: textOf(item.subtitle).match(/\b(?:19|20)\d{2}\b/)?.[0] || '', artwork }); }
    }
  }
  const description = textOf(collect(data, 'musicDescriptionShelfRenderer')[0]?.description) || textOf(header.description);
  const listeners = textOf(header.monthlyListenerCount);
  return { artistId: id, name, description: description.slice(0, 5000), artwork: imageOf(header), listeners: listeners.slice(0, 100), moreSongs: more,
    songs: parseSongs(shelf || {}).map(t => ({ ...t, artist: t.artist === 'YouTube Music' ? name : t.artist, artistId: t.artistId || id })), albums, singles, similar };
}
function parseAlbumPage(data, id) {
  const header = ['musicResponsiveHeaderRenderer', 'musicDetailHeaderRenderer'].flatMap(key => collect(data, key))[0] || {};
  const runs = [...(header.straplineTextOne?.runs || []), ...(header.subtitle?.runs || [])];
  const by = runs.filter(run => ARTIST_ID.test(run.navigationEndpoint?.browseEndpoint?.browseId || ''));
  const title = textOf(header.title).slice(0, 500), artist = by.map(run => run.text).join(', ') || textOf(header.straplineTextOne) || 'Various Artists';
  const artistId = by[0]?.navigationEndpoint.browseEndpoint.browseId || '', artwork = imageOf(header.thumbnail), year = runs.map(run => run.text).find(text => /^(19|20)\d{2}$/.test(text || '')) || '';
  return { id, title, artist, artistId, year, artwork, songs: parseSongs(collect(data, 'musicShelfRenderer')).map((t, i) => ({ ...t, album: title, year, trackNumber: i + 1,
    artist: t.artist === 'YouTube Music' ? artist : t.artist, artistId: t.artistId || artistId, artwork: artwork || t.artwork })) };
}
// Artists and albums found by an ordinary search. The best match is a card; the rest are list rows.
function parseCollections(data) {
  const artists = new Map(), albums = new Map();
  for (const card of collect(data, 'musicCardShelfRenderer')) {
    const lead = card.title?.runs?.[0], id = lead?.navigationEndpoint?.browseEndpoint?.browseId || '';
    if (ARTIST_ID.test(id)) artists.set(id, { id, name: lead.text.slice(0, 300), artwork: imageOf(card.thumbnail) });
    else if (ALBUM_ID.test(id)) albums.set(id, albumRow(id, lead.text, card.subtitle?.runs, card.thumbnail));
  }
  for (const artist of parseArtists(data)) if (!artists.has(artist.id)) artists.set(artist.id, artist);
  for (const item of collect(data, 'musicResponsiveListItemRenderer')) {
    const id = item.navigationEndpoint?.browseEndpoint?.browseId || '', columns = (item.flexColumns || []).map(c => c.musicResponsiveListItemFlexColumnRenderer?.text);
    if (ALBUM_ID.test(id) && textOf(columns[0]) && !albums.has(id)) albums.set(id, albumRow(id, textOf(columns[0]), columns.slice(1).flatMap(c => c?.runs || []), item.thumbnail));
  }
  return { artists: [...artists.values()], albums: [...albums.values()] };
}
function albumRow(id, title, runs = [], thumbnail) {
  const by = runs.filter(run => ARTIST_ID.test(run.navigationEndpoint?.browseEndpoint?.browseId || ''));
  return { id, title: title.slice(0, 500), artist: by.map(run => run.text).join(', ') || 'Various Artists', artistId: by[0]?.navigationEndpoint.browseEndpoint.browseId || '',
    year: runs.map(run => run.text).find(text => /^(19|20)\d{2}$/.test(text || '')) || '', artwork: imageOf(thumbnail) };
}
function parseSongs(data) {
  // Songs listed under an artist's own card do not repeat the artist's name.
  const under = new Map();
  for (const card of collect(data, 'musicCardShelfRenderer')) {
    const lead = card.title?.runs?.[0];
    if (ARTIST_ID.test(lead?.navigationEndpoint?.browseEndpoint?.browseId || '')) for (const item of collect(card.contents, 'musicResponsiveListItemRenderer')) under.set(item, lead);
  }
  const seen = new Set(), songs = [];
  // Combined music search puts its best match in a card, not a list row.
  const cards = collect(data, 'musicCardShelfRenderer').map(card => ({
    playlistItemData: { videoId: card.onTap?.watchEndpoint?.videoId || card.title?.runs?.find(run => run.navigationEndpoint?.watchEndpoint?.videoId)?.navigationEndpoint.watchEndpoint.videoId },
    flexColumns: [card.title, card.subtitle].map(text => ({ musicResponsiveListItemFlexColumnRenderer: { text } }))
  }));
  for (const item of [...cards, ...collect(data, 'musicResponsiveListItemRenderer')]) {
    const columns = (item.flexColumns || []).map(c => c.musicResponsiveListItemFlexColumnRenderer?.text?.runs || []);
    const id = item.playlistItemData?.videoId || item.navigationEndpoint?.watchEndpoint?.videoId || columns[0]?.[0]?.navigationEndpoint?.watchEndpoint?.videoId;
    if (!VIDEO_ID.test(id || '') || seen.has(id)) continue;
    const title = (columns[0] || []).map(run => run.text || '').join('');
    if (!title) continue;
    const meta = columns.slice(1).flat();
    const artistRuns = meta.filter(run => ['MUSIC_PAGE_TYPE_ARTIST', 'MUSIC_PAGE_TYPE_USER_CHANNEL'].includes(run.navigationEndpoint?.browseEndpoint?.browseEndpointContextSupportedConfigs?.browseEndpointContextMusicConfig?.pageType));
    if(!artistRuns.length&&under.has(item))artistRuns.push(under.get(item));
    const artists=artistRuns.map(run=>run.text);
    const albumRun=meta.find(run=>run.navigationEndpoint?.browseEndpoint?.browseEndpointContextSupportedConfigs?.browseEndpointContextMusicConfig?.pageType==='MUSIC_PAGE_TYPE_ALBUM');
    const thumbnail=collect(item.thumbnail,'thumbnails').flat().map(t=>t.url).filter(safeArtistImage).at(-1);
    const fixed = (item.fixedColumns || []).flatMap(c => c.musicResponsiveListItemFixedColumnRenderer?.text?.runs || []);
    const durationText = [...meta, ...fixed].find(run => /^\d+(?::\d{2}){1,2}$/.test(run.text || ''))?.text;
    seen.add(id); songs.push({ id, title: title.slice(0, 500), artist: artists.join(', ') || 'YouTube Music',artistId:artistRuns[0]?.navigationEndpoint?.browseEndpoint?.browseId||'',
      artists:artistRuns.map(run=>({name:run.text,id:run.navigationEndpoint.browseEndpoint.browseId||''})),
      duration: durationText ? durationText.split(':').reduce((n, part) => n * 60 + Number(part), 0) : 0,
      kind: 'youtube', album:albumRun?.text||'',albumId:albumRun?.navigationEndpoint.browseEndpoint.browseId||'', artwork:thumbnail||`https://i.ytimg.com/vi/${id}/hqdefault.jpg` });
  }
  return songs.slice(0, 50);
}
function parseSuggestions(data) {
  const terms = collect(data, 'searchSuggestionRenderer').map(item =>
    (item.navigationEndpoint?.searchEndpoint?.query || (item.suggestion?.runs || []).map(run => run.text || '').join('')).slice(0, 300)).filter(Boolean);
  return { terms: [...new Set(terms)].slice(0, 7), songs: parseSongs(data).slice(0, 3) };
}
// Google also accepts versions well over a year old, so a recent date is enough when its page gives none.
function fallbackContext() {
  const day = new Date(Date.now() - 7 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10).replaceAll('-', '');
  return { client: { clientName: 'WEB_REMIX', clientVersion: `1.${day}.01.00`, hl: 'en', gl: 'GB' } };
}
class MusicSearch {
  constructor(fetch) { this.fetch = fetch; this.context = null; this.contextJob = null; this.fallbackUntil = 0; this.cache = new Map(); this.active = new Map();this.artistJobs=new Map(); this.found=new Map(); }
  async client() {
    if (this.context) return this.context;
    if (!this.contextJob) this.contextJob = (async () => {
      // Discover the current web client version instead of pinning the remote API forever.
      const response = await this.fetch('https://music.youtube.com', { headers: { 'User-Agent': UA }, signal: AbortSignal.timeout(5000) });
      if (!response.ok) throw new Error('Music search is temporarily unavailable. Please retry.');
      const html = await response.text();
      const version = html.match(/"INNERTUBE_CLIENT_VERSION"\s*:\s*"([^"]+)"/)?.[1];
      if (!version) throw new Error('Music search is temporarily unavailable. Please retry.');
      return this.context = { client: { clientName: 'WEB_REMIX', clientVersion: version, hl: 'en', gl: 'GB' } };
    })().finally(() => { this.contextJob = null; });
    return this.contextJob;
  }
  // The start page can be a consent or "unusual traffic" notice without a client version. Requests
  // still work then, so one missing version must not stop every search.
  async session() {
    if (!this.context && this.fallbackUntil > Date.now()) return fallbackContext();
    try { return await this.client(); }
    catch { this.fallbackUntil = Date.now() + 10 * 60 * 1000; return fallbackContext(); }
  }
  forgetSession() { this.context = null; this.fallbackUntil = 0; }
  // Tries once more after a lost connection or a client version that is no longer accepted.
  // The second try gets the time that is left, so an unreachable service is reported within seconds.
  async send(endpoint, body, timeout, signal) {
    const deadline = Date.now() + timeout + 7000;
    for (let retry = false; ; retry = true) {
      const context = await this.session(); signal?.throwIfAborted();
      const limit = AbortSignal.timeout(Math.max(1, Math.min(timeout, deadline - Date.now())));
      let response, text;
      try {
        response = await this.fetch(`https://music.youtube.com/youtubei/v1/${endpoint}?prettyPrint=false`, {
          method: 'POST', headers: { 'Content-Type': 'application/json', 'User-Agent': UA, Origin: 'https://music.youtube.com' },
          body: JSON.stringify({ context, ...body }), signal: signal ? AbortSignal.any([signal, limit]) : limit
        });
        text = await response.text();
      } catch (error) {
        if (signal?.aborted) throw error;
        if (retry) throw new Error('YouTube Music could not be reached. Check your connection and try again.');
        continue;
      }
      if (response.status === 400) { this.forgetSession(); if (!retry) continue; }
      if (!response.ok) return null;
      try { return JSON.parse(text); } catch { return null; }
    }
  }
  async post(endpoint, body) {
    const data = await this.send(endpoint, body, 10000);
    if (!data) throw new Error('YouTube Music artist details are unavailable.');
    return data;
  }
  // Shares one request between callers and keeps the answer for half an hour. Failures are not kept.
  async page(key, load) {
    const cached = this.cache.get(key);
    if (cached?.expires > Date.now()) return cached.value;
    if (!this.artistJobs.has(key)) this.artistJobs.set(key, load().then(value => {
      this.cache.set(key, { value, expires: Date.now() + 30 * 60 * 1000 });
      while (this.cache.size > 80) this.cache.delete(this.cache.keys().next().value);
      return value;
    }).finally(() => this.artistJobs.delete(key)));
    return this.artistJobs.get(key);
  }
  // An artist's own page. `ref` holds what the search result knows: an id, a song of theirs, or only a name.
  async artistPage(ref) {
    let id = ARTIST_ID.test(ref?.id || '') ? ref.id : '';
    if (!id && ref?.track) id = (await this.artist(ref.track)).artistId;
    if (!id && ref?.name) {
      const name = ref.name.trim().toLocaleLowerCase('en');
      id = (await this.request('artists', ref.name)).find(a => a.name.toLocaleLowerCase('en') === name)?.id;
    }
    if (!id) throw new Error('YouTube Music has no page for this artist.');
    return this.page('artist-page:' + id, async () => {
      const page = parseArtistPage(await this.post('browse', { browseId: id }), id);
      if (!page.name) throw new Error('YouTube Music has no page for this artist.');
      return page;
    });
  }
  // The artists and albums that came back with a finished search; it makes no request of its own.
  collections(query) { return this.found.get(String(query).trim().replace(/\s+/g, ' ').toLocaleLowerCase('en')) || { artists: [], albums: [] }; }
  async artistSongs(listId) {
    if (!LIST_ID.test(listId || '')) throw new Error('This artist has no longer song list.');
    return this.page('artist-songs:' + listId, async () => parseSongs(collect(await this.post('browse', { browseId: listId }), 'musicPlaylistShelfRenderer')));
  }
  async albumPage(id) {
    if (!ALBUM_ID.test(id || '')) throw new Error('This album is not available.');
    return this.page('album-page:' + id, async () => {
      const album = parseAlbumPage(await this.post('browse', { browseId: id }), id);
      if (!album.songs.length) throw new Error('This album has no songs you can play.');
      return album;
    });
  }
  async artist(track) {
    if(track?.kind!=='youtube'||!VIDEO_ID.test(track.id||''))throw new Error('This artist has no associated YouTube Music track.');
    const key='artist:'+(track.artistId||track.id),cached=this.cache.get(key);
    if(cached?.expires>Date.now())return {...cached.value};
    if(this.artistJobs.has(key))return {...await this.artistJobs.get(key)};
    const job=(async()=>{
      const request=(endpoint,body)=>this.post(endpoint,body);
      let id=track.artistId;
      if(!/^UC[\w-]{22}$/.test(id||'')){
        const data=await request('next',{videoId:track.id,isAudioOnly:true});
        const panel=collect(data,'playlistPanelVideoRenderer').find(item=>item.videoId===track.id);
        id=(panel?.longBylineText?.runs||panel?.shortBylineText?.runs||[]).map(run=>run.navigationEndpoint?.browseEndpoint?.browseId).find(id=>/^UC[\w-]{22}$/.test(id||''));
      }
      if(!/^UC[\w-]{22}$/.test(id||''))throw new Error('No artist profile is attached to this YouTube Music track.');
      const data=await request('browse',{browseId:id});
      const header=['musicImmersiveHeaderRenderer','musicVisualHeaderRenderer','musicDetailHeaderRenderer','musicResponsiveHeaderRenderer'].flatMap(key=>collect(data,key))[0]||{};
      const runs=value=>(value?.runs||[]).map(run=>run.text||'').join('')||value?.simpleText||'';
      const shelf=collect(data,'musicDescriptionShelfRenderer')[0];
      const thumbnails=collect(header,'thumbnails').flat();
      const artwork=thumbnails.map(t=>t.url).filter(safeArtistImage).at(-1)||'';
      const value={artistId:id,name:runs(header.title).slice(0,300),description:(runs(shelf?.description)||runs(header.description)).slice(0,5000),artwork};
      if(!value.name&&!value.description&&!value.artwork)throw new Error('YouTube Music has no artist metadata for this track.');
      this.cache.set(key,{value,expires:Date.now()+30*60*1000});while(this.cache.size>80)this.cache.delete(this.cache.keys().next().value);return value;
    })();this.artistJobs.set(key,job);try{return {...await job};}finally{this.artistJobs.delete(key);}
  }
  cancel(kind) {
    if (kind) { this.active.get(kind)?.controller.abort(); this.active.delete(kind); }
    else for (const key of this.active.keys()) this.cancel(key);
  }
  request(kind, input) {
    if (typeof input !== 'string' || !input.trim() || input.length > 300) return Promise.reject(new Error('Enter a song or artist (up to 300 characters).'));
    const query = input.trim().replace(/\s+/g, ' '), key = `${kind}:${query.toLocaleLowerCase('en')}`;
    const previous = this.active.get(kind);
    if (previous?.key === key) return previous.job;
    this.cancel(kind);
    const cached = this.cache.get(key);
    if (cached?.expires > Date.now()) return Promise.resolve(cached.value);
    const controller = new AbortController();
    const operation = { key, controller };
    operation.job = (async () => {
      // Include music videos/covers as well as released songs in a single ranked search.
      const body = kind === 'suggest' ? { input: query } : kind === 'artists' ? { query, params: ARTISTS_ONLY } : { query };
      const endpoint = kind === 'suggest' ? 'music/get_search_suggestions' : 'search';
      const data = await this.send(endpoint, body, 8000, controller.signal); controller.signal.throwIfAborted();
      if (!data || data.error) throw new Error('Music search is temporarily unavailable. Please retry.');
      const value = kind === 'suggest' ? parseSuggestions(data) : kind === 'artists' ? parseArtists(data) : parseSongs(data);
      if (kind === 'search') this.found.set(query.toLocaleLowerCase('en'), parseCollections(data));
      while (this.found.size > 40) this.found.delete(this.found.keys().next().value);
      this.cache.delete(key); this.cache.set(key, { value, expires: Date.now() + 5 * 60 * 1000 });
      while (this.cache.size > 80) this.cache.delete(this.cache.keys().next().value);
      return value;
    })().finally(() => { if (this.active.get(kind) === operation) this.active.delete(kind); });
    this.active.set(kind, operation); return operation.job;
  }
}
function safeArtistImage(value){try{const u=new URL(value);return u.protocol==='https:'&&['i.ytimg.com','lh3.googleusercontent.com','yt3.ggpht.com','yt3.googleusercontent.com'].includes(u.hostname);}catch{return false;}}
function cleanArtistMetadata(value){return Object.fromEntries(Object.entries(value||{}).slice(0,2000).filter(([key,v])=>key.length<=300&&v&&typeof v==='object'&&/^UC[\w-]{22}$/.test(v.artistId||'')).map(([key,v])=>[key,{artistId:v.artistId,name:String(v.name||'').slice(0,300),description:String(v.description||'').slice(0,5000),artwork:safeArtistImage(v.artwork)?v.artwork:''}]));}
module.exports = { MusicSearch, parseSongs, parseSuggestions, parseArtists, parseCollections, parseArtistPage, parseAlbumPage,cleanArtistMetadata, safeArtistImage };
