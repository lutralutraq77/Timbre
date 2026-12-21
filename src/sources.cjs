/* Finds music on the Internet Archive and SoundCloud. GPL-3.0-only.
   Ported from Audical's core/sources. SoundCloud songs are only saved when the
   artist offers them for download. */
const path = require('node:path');
const ARCHIVE = 'https://archive.org';
const RANK = ['flac', 'wav', 'm4a', 'ogg', 'opus', 'mp3'];
const LABELS = { flac: 'flac', '24bit flac': 'flac', wave: 'wav', 'vbr mp3': 'mp3', mp3: 'mp3', '320kbps mp3': 'mp3', '256kbps mp3': 'mp3', '192kbps mp3': 'mp3', '128kbps mp3': 'mp3', '64kbps mp3': 'mp3', 'ogg vorbis': 'ogg', opus: 'opus', aac: 'm4a' };
const SOUNDCLOUD = /^https:\/\/(?:(?:www\.|m\.)?soundcloud\.com|api(?:-v2)?\.soundcloud\.com\/tracks)\/[^\s]+$/;
const text = (value, limit = 300) => String((Array.isArray(value) ? value.filter(Boolean).join(', ') : value) ?? '').replace(/[\x00-\x1f]/g, ' ').trim().slice(0, limit);
const seconds = value => { const parts = String(value || '').split(':').map(Number); return parts.every(Number.isFinite) ? Math.round(parts.reduce((n, p) => n * 60 + p, 0)) : 0; };
const year = value => Number(/\b(1[89]|20)\d\d\b/.exec(String(value || ''))?.[0]) || 0;

function soundcloudError(message) {
  if (/requested format.*not available|format is not available|no video formats/i.test(message)) return 'The artist does not offer this song for download. You can listen to it on SoundCloud.';
  if (/404|not found|does not exist|private/i.test(message)) return 'This song is private or no longer on SoundCloud.';
  if (/geo|your country/i.test(message)) return 'This song is not available in your country.';
  return 'Cannot reach SoundCloud. Try again in a moment.';
}
class Sources {
  // ytdlp(args) runs yt-dlp and returns its JSON.
  constructor(fetch, ytdlp, { agent = 'Timbre', timeout = 20000 } = {}) { Object.assign(this, { fetch, ytdlp, agent, timeout }); }
  async archive(url) {
    let response;
    try { response = await this.fetch(url, { headers: { Accept: 'application/json', 'User-Agent': this.agent }, signal: AbortSignal.timeout(this.timeout) }); } catch { throw new Error('Cannot reach the Internet Archive.'); }
    if (!response.ok) { await response.body?.cancel(); throw new Error('The Internet Archive is not answering. Try again in a moment.'); }
    try { return await response.json(); } catch { throw new Error('The Internet Archive returned an unreadable answer.'); }
  }
  async search(provider, query) {
    query = text(query, 200); if (!query) throw new Error('Enter something to search for.');
    if (provider === 'soundcloud') {
      let data; try { data = await this.ytdlp(['--flat-playlist', '--dump-single-json', '--', `scsearch15:${query}`]); } catch (error) { throw new Error(soundcloudError(error.detail || error.message)); }
      return (data.entries || []).filter(e => SOUNDCLOUD.test(e?.url || '') && e._type !== 'playlist').map(e => ({ provider, id: e.url, title: text(e.title) || 'Untitled', artist: text(e.uploader || e.channel), duration: Math.round(Number(e.duration) || 0) }));
    }
    if (provider !== 'archive') throw new Error('Choose where to search.');
    // Words such as "title:" would otherwise be read as search commands.
    const words = query.replace(/([+\-&|!(){}[\]^"~*?:\\/])/g, '\\$1');
    const params = new URLSearchParams({ q: `${words} AND mediatype:(audio)`, rows: '25', page: '1', output: 'json' });
    for (const field of ['identifier', 'title', 'creator', 'year']) params.append('fl[]', field);
    const data = await this.archive(`${ARCHIVE}/advancedsearch.php?${params}`);
    return (data?.response?.docs || []).filter(d => /^[\w.-]+$/.test(d?.identifier || '')).map(d => ({ provider, id: d.identifier, title: text(d.title) || d.identifier, artist: text(d.creator), year: year(d.year), album: true }));
  }
  // The songs in one Archive item. Of each song's formats only the best is listed.
  async songs(identifier) {
    if (!/^[\w.-]+$/.test(identifier || '')) throw new Error('That is not an Internet Archive item.');
    const data = await this.archive(`${ARCHIVE}/metadata/${encodeURIComponent(identifier)}`), about = data?.metadata || {}, best = new Map();
    for (const entry of Array.isArray(data?.files) ? data.files : []) {
      const name = String(entry?.name || ''), label = String(entry?.format || '').toLowerCase(), extension = LABELS[label] || path.extname(name).slice(1).toLowerCase();
      if (!RANK.includes(extension) || label === 'apple lossless audio' || String(entry.private) === 'true' || path.extname(name).slice(1).toLowerCase() !== extension || name.split('/').includes('..')) continue;
      const song = { name, extension, size: Number(entry.size) || 0, title: text(entry.title) || path.basename(name, path.extname(name)), artist: text(entry.artist || entry.creator || about.creator), track: parseInt(entry.track) || 0, duration: seconds(entry.length) };
      const key = entry.source === 'derivative' && entry.original ? entry.original : name, other = best.get(key), rank = s => RANK.indexOf(s.extension) * 1e12 - s.size;
      if (!other || rank(song) < rank(other)) best.set(key, song);
    }
    if (!best.size) throw new Error('This item has no songs Timbre can play.');
    return { id: identifier, title: text(about.title) || identifier, artist: text(about.creator), year: year(about.date || about.year),
      songs: [...best.values()].sort((a, b) => a.name.localeCompare(b.name, 'en', { numeric: true })) };
  }
  // The files to save, looked up again so the window can never choose an address.
  async downloads(provider, id, names) {
    if (provider === 'archive') {
      const item = await this.songs(id), wanted = new Set(Array.isArray(names) ? names : []);
      const chosen = item.songs.filter(s => wanted.has(s.name)); if (!chosen.length) throw new Error('Choose at least one song.');
      return { folder: [item.artist, item.title].filter(Boolean).join(' - '), songs: chosen.map(s => ({ ...s, album: item.title, year: item.year, trackNumber: s.track,
        entry: { url: `${ARCHIVE}/download/${encodeURIComponent(id)}/${s.name.split('/').map(encodeURIComponent).join('/')}`, headers: { 'User-Agent': this.agent }, extension: s.extension } })) };
    }
    if (provider !== 'soundcloud' || !SOUNDCLOUD.test(id || '')) throw new Error('That is not a SoundCloud song.');
    let data; try { data = await this.ytdlp(['--no-playlist', '-f', 'download', '--dump-single-json', '--', id]); } catch (error) { throw new Error(soundcloudError(error.detail || error.message)); }
    const extension = String(data?.ext || '').toLowerCase();
    if (!/^https:\/\//.test(data?.url || '') || !/^(mp3|m4a|flac|ogg|opus|wav|aac)$/.test(extension)) throw new Error('This song is in a format Timbre cannot play.');
    return { folder: '', songs: [{ title: text(data.title) || 'Untitled', artist: text(data.artist || data.uploader), album: '', year: 0, trackNumber: 0, duration: Number(data.duration) || 0, entry: { url: data.url, headers: data.http_headers || {}, extension } }] };
  }
}
module.exports = { Sources, soundcloudError };
