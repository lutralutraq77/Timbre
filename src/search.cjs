const { VIDEO_ID } = require('./backend.cjs');
const UA = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36';
function collect(value, key, found = []) {
  if (!value || typeof value !== 'object') return found;
  if (value[key]) found.push(value[key]);
  for (const child of Object.values(value)) collect(child, key, found);
  return found;
}
function parseSongs(data) {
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
    const artists = meta.filter(run => ['MUSIC_PAGE_TYPE_ARTIST', 'MUSIC_PAGE_TYPE_USER_CHANNEL'].includes(run.navigationEndpoint?.browseEndpoint?.browseEndpointContextSupportedConfigs?.browseEndpointContextMusicConfig?.pageType)).map(run => run.text);
    const durationText = meta.find(run => /^\d+(?::\d{2}){1,2}$/.test(run.text || ''))?.text;
    seen.add(id); songs.push({ id, title: title.slice(0, 500), artist: artists.join(', ') || 'YouTube Music',
      duration: durationText ? durationText.split(':').reduce((n, part) => n * 60 + Number(part), 0) : 0,
      kind: 'youtube', artwork: `https://i.ytimg.com/vi/${id}/hqdefault.jpg` });
  }
  return songs.slice(0, 50);
}
function parseSuggestions(data) {
  const terms = collect(data, 'searchSuggestionRenderer').map(item =>
    (item.navigationEndpoint?.searchEndpoint?.query || (item.suggestion?.runs || []).map(run => run.text || '').join('')).slice(0, 300)).filter(Boolean);
  return { terms: [...new Set(terms)].slice(0, 7), songs: parseSongs(data).slice(0, 3) };
}
class MusicSearch {
  constructor(fetch) { this.fetch = fetch; this.context = null; this.contextJob = null; this.cache = new Map(); this.active = new Map(); }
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
      const context = await this.client(); controller.signal.throwIfAborted();
      // Include music videos/covers as well as released songs in a single ranked search.
      const body = kind === 'suggest' ? { input: query } : { query };
      const endpoint = kind === 'suggest' ? 'music/get_search_suggestions' : 'search';
      const response = await this.fetch(`https://music.youtube.com/youtubei/v1/${endpoint}?prettyPrint=false`, {
        method: 'POST', headers: { 'Content-Type': 'application/json', 'User-Agent': UA, Origin: 'https://music.youtube.com' },
        body: JSON.stringify({ context, ...body }), signal: AbortSignal.any([controller.signal, AbortSignal.timeout(8000)])
      });
      if (!response.ok) { if (response.status === 400) this.context = null; throw new Error('Music search is temporarily unavailable. Please retry.'); }
      const data = await response.json(); controller.signal.throwIfAborted();
      if (data.error) throw new Error('Music search is temporarily unavailable. Please retry.');
      const value = kind === 'suggest' ? parseSuggestions(data) : parseSongs(data);
      this.cache.delete(key); this.cache.set(key, { value, expires: Date.now() + 5 * 60 * 1000 });
      while (this.cache.size > 80) this.cache.delete(this.cache.keys().next().value);
      return value;
    })().finally(() => { if (this.active.get(kind) === operation) this.active.delete(kind); });
    this.active.set(kind, operation); return operation.job;
  }
}
module.exports = { MusicSearch, parseSongs, parseSuggestions };
