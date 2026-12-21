/* Read-only client for a paired Audical server. GPL-3.0-only.
   Track metadata is replicated to this device; audio and covers are streamed. */
const fsp = require('node:fs/promises');
const path = require('node:path');
const { createHash } = require('node:crypto');

const TRACK_ID = /^audical:([0-9a-f]{12}):(\d{1,15})$/;
const PAGE = 1000;
const COVERS = 200;

function normalizeUrl(value) {
  let text = String(value || '').trim();
  if (!text) throw new Error('Enter the address of your Audical server.');
  const hasScheme = /^[a-z][a-z\d+.-]*:\/\//i.test(text);
  if (!hasScheme) text = `http://${text}`;
  let url;
  try { url = new URL(text); } catch { throw new Error('That server address is not valid.'); }
  if (!['http:', 'https:'].includes(url.protocol) || !url.hostname) throw new Error('Use an http or https server address.');
  if (url.username || url.password) throw new Error('Leave the username and password out of the server address.');
  // A bare host means Audical's own default port; a full URL is used as typed.
  if (!hasScheme && !url.port) url.port = '8765';
  return url.origin + url.pathname.replace(/\/+$/, '');
}
const serverKey = url => createHash('sha256').update(url).digest('hex').slice(0, 12);
const text = (value, limit) => String(value ?? '').slice(0, limit);
const positive = value => Math.max(0, Number(value) || 0);

function trackFrom(key, row) {
  const id = Number(row?.id);
  if (!Number.isSafeInteger(id) || id < 0) return null;
  const track = { id: `audical:${key}:${id}`, title: text(row.title || row.name || 'Untitled', 500), artist: text(row.artist || 'Unknown artist', 300),
    albumArtist: text(row.album_artist, 300), album: text(row.album, 500), year: positive(row.year), trackNumber: positive(row.track_no), discNumber: positive(row.disc_no),
    duration: positive(row.duration), kind: 'audical', format: text(row.format || row.ext || 'Audio', 30), size: positive(row.size), bitrate: positive(row.bitrate),
    sampleRate: positive(row.sample_rate), channels: positive(row.channels), added: positive(row.added) * 1000, hasArtwork: row.has_art === true };
  track.artwork = track.hasArtwork ? coverUrl(track.id) : '';
  return track;
}
const coverUrl = id => `musical://app/server-cover/${encodeURIComponent(id)}`;

class Audical {
  constructor(directory, { fetch = globalThis.fetch, onChange = () => {}, timeout = 20000 } = {}) {
    this.configFile = path.join(directory, 'audical.json');
    this.libraryFile = path.join(directory, 'audical-library.json');
    this.fetch = fetch; this.onChange = onChange; this.timeout = timeout;
    this.config = null; this.tracks = new Map(); this.cursor = 0; this.snapshot = ''; this.syncedAt = 0;
    this.error = ''; this.syncing = null; this.covers = new Map(); this.generation = 0;
  }
  async init() {
    try {
      const config = JSON.parse(await fsp.readFile(this.configFile, 'utf8'));
      if (typeof config.token !== 'string' || !config.token) return;
      this.config = { url: normalizeUrl(config.url), token: config.token, accessKey: text(config.accessKey, 500) };
    } catch { return; }
    try {
      const cached = JSON.parse(await fsp.readFile(this.libraryFile, 'utf8'));
      if (cached.key !== this.key || !Array.isArray(cached.tracks)) return;
      this.tracks = new Map(cached.tracks.filter(t => TRACK_ID.test(t?.id)).map(t => [t.id, t]));
      this.cursor = positive(cached.cursor); this.snapshot = text(cached.snapshot, 100); this.syncedAt = positive(cached.syncedAt);
    } catch { /* A missing or damaged copy is fetched again. */ }
  }
  get key() { return this.config ? serverKey(this.config.url) : ''; }
  state() {
    return { connected: !!this.config, url: this.config?.url || '', tracks: this.tracks.size, syncing: !!this.syncing, syncedAt: this.syncedAt, error: this.error };
  }
  library() { return [...this.tracks.values()]; }
  changed() { this.onChange(this.state()); }
  async write(file, value) {
    await fsp.mkdir(path.dirname(file), { recursive: true });
    await fsp.writeFile(`${file}.tmp`, JSON.stringify(value), { mode: 0o600 });
    await fsp.rename(`${file}.tmp`, file);
  }
  async request(config, route, { method = 'GET', body, headers = {}, signal, timeout = this.timeout } = {}) {
    const controller = new AbortController();
    const abort = () => controller.abort();
    if (signal?.aborted) abort(); else signal?.addEventListener('abort', abort, { once: true });
    // The limit covers waiting for the reply; audio may then stream for as long as it plays.
    const timer = setTimeout(abort, timeout);
    let response;
    try {
      // Redirects are not followed: they could carry the device token to another server.
      response = await this.fetch(config.url + route, { method, redirect: 'manual', signal: controller.signal,
        headers: { ...headers, ...(config.token ? { Authorization: `Bearer ${config.token}` } : {}), ...(config.accessKey ? { 'X-Muscal-Key': config.accessKey } : {}),
          ...(body ? { 'Content-Type': 'application/json' } : {}) }, body: body ? JSON.stringify(body) : undefined });
    } catch (error) {
      if (signal?.aborted) throw error;
      throw new Error(`Cannot reach Audical at ${config.url}. Check that it is running and that this device can reach it.`);
    } finally { clearTimeout(timer); }
    if (response.status >= 300 && response.status < 400) {
      await response.body?.cancel();
      throw new Error('That address redirects somewhere else. Enter the final address of your Audical server.');
    }
    return response;
  }
  async fail(response) {
    let data = {};
    try { data = await response.json(); } catch { /* Not an Audical error body. */ }
    if (data?.reason === 'not_paired') return Object.assign(new Error('Audical no longer recognises this device. Disconnect, then connect again with a new pairing code.'), { status: response.status });
    if (response.status === 401) return Object.assign(new Error('Audical needs its access key. Check the key and try again.'), { status: 401 });
    const detail = typeof data?.error === 'string' ? data.error.slice(0, 200) : `status ${response.status}`;
    return Object.assign(new Error(`Audical refused the request: ${detail}`), { status: response.status });
  }
  async json(config, route, options = {}) {
    const response = await this.request(config, route, options);
    if (!response.ok) throw await this.fail(response);
    try { return await response.json(); } catch { throw new Error('That address did not answer like an Audical server.'); }
  }
  async connect(address, code, accessKey = '', name = 'Timbre') {
    const config = { url: normalizeUrl(address), token: '', accessKey: text(accessKey, 500).trim() };
    code = String(code || '').trim();
    if (!code) throw new Error('Enter a pairing code from Audical.');
    const paired = await this.json(config, '/api/pair', { method: 'POST', body: { code, name: text(name, 60), platform: 'timbre-desktop' } });
    if (typeof paired?.token !== 'string' || !paired.token) throw new Error('That address did not answer like an Audical server.');
    config.token = paired.token;
    const sameServer = this.config && this.config.url === config.url;
    this.generation++; this.syncing = null; this.error = ''; this.config = config;
    if (!sameServer) this.forget();
    await this.write(this.configFile, config);
    this.changed();
    return this.state();
  }
  forget() { this.tracks = new Map(); this.cursor = 0; this.snapshot = ''; this.syncedAt = 0; this.covers.clear(); }
  async disconnect() {
    this.generation++; this.syncing = null; this.config = null; this.error = ''; this.forget();
    await Promise.all([this.configFile, this.libraryFile].map(file => fsp.rm(file, { force: true })));
    this.changed();
    return this.state();
  }
  sync() {
    if (!this.config) return Promise.reject(new Error('Connect to an Audical server first.'));
    if (this.syncing) return this.syncing;
    const generation = this.generation;
    const job = this.pull(generation).then(() => { if (generation === this.generation) this.error = ''; })
      .catch(error => { if (generation === this.generation) this.error = error.message; })
      .then(() => { if (this.syncing === job) this.syncing = null; if (generation === this.generation) this.changed(); return this.state(); });
    this.syncing = job; this.changed();
    return job;
  }
  async pull(generation) {
    const config = this.config, key = this.key;
    let tracks = new Map(this.tracks), cursor = this.cursor, snapshot = this.snapshot, after = 0, started = -1, restarts = 0;
    const restart = () => {
      if (++restarts > 3) throw new Error('The Audical library kept changing during sync. Try again in a moment.');
      tracks = new Map(); cursor = 0; snapshot = ''; after = 0; started = -1;
    };
    if (!cursor) tracks = new Map();
    for (;;) {
      const page = await this.json(config, `/api/sync/changes?since=${cursor}&limit=${PAGE}&after=${after}&started=${started}`);
      if (generation !== this.generation) return;
      if (!page || !Array.isArray(page.changes)) throw new Error('This Audical server is too old to share its library. Update Audical and try again.');
      // A new snapshot id means the cursor refers to a journal that no longer exists.
      if (page.reset || (snapshot && page.snapshot_id !== snapshot)) { restart(); continue; }
      snapshot = text(page.snapshot_id, 100);
      for (const change of page.changes) {
        if (change.kind === 'delete') tracks.delete(`audical:${key}:${Number(change.id)}`);
        else { const track = trackFrom(key, change.track); if (track) tracks.set(track.id, track); }
      }
      if (page.full) {
        if (page.done) { cursor = positive(page.next_seq); break; }
        const next = positive(page.next_after);
        if (next <= after) throw new Error('Audical sent an incomplete library. Try again.');
        after = next; started = positive(page.head);
      } else {
        const next = positive(page.next_seq);
        if (next <= cursor) break;
        cursor = next;
        if (cursor >= positive(page.head)) break;
      }
    }
    this.tracks = tracks; this.cursor = cursor; this.snapshot = snapshot; this.syncedAt = Date.now();
    await this.write(this.libraryFile, { key, cursor, snapshot, syncedAt: this.syncedAt, tracks: [...tracks.values()] });
    // A disconnect during the write must not leave the old library behind.
    if (generation !== this.generation && this.key !== key) await fsp.rm(this.libraryFile, { force: true });
  }
  remoteId(id) {
    const match = TRACK_ID.exec(id);
    if (!match) throw new Error('Invalid song.');
    if (!this.config) throw new Error('Connect to your Audical server to play this song.');
    if (match[1] !== this.key) throw new Error('This song belongs to a different Audical server.');
    return match[2];
  }
  // Asks for one byte so problems surface as a message, and so the server
  // finishes any conversion (ALAC) before the song is due to start.
  async prepare(id) {
    const response = await this.request(this.config, `/api/stream/${this.remoteId(id)}`, { headers: { Range: 'bytes=0-0' }, timeout: 120000 });
    if (!response.ok) throw await this.fail(response);
    await response.body?.cancel();
    return true;
  }
  async respond(request, id) {
    const range = request.headers.get('Range');
    const upstream = await this.request(this.config, `/api/stream/${this.remoteId(id)}`, { headers: range ? { Range: range } : {}, signal: request.signal, timeout: 120000 });
    const headers = {};
    for (const name of ['content-type', 'content-length', 'content-range', 'accept-ranges']) {
      const value = upstream.headers.get(name);
      if (value) headers[name] = value;
    }
    if (request.method === 'HEAD' || !upstream.body) { await upstream.body?.cancel(); return new Response(null, { status: upstream.status, headers }); }
    return new Response(upstream.body, { status: upstream.status, headers });
  }
  async cover(id) {
    if (this.covers.has(id)) { const hit = this.covers.get(id); this.covers.delete(id); this.covers.set(id, hit); return hit; }
    const key = this.key;
    const response = await this.request(this.config, `/api/artwork/${this.remoteId(id)}?size=large`);
    const type = response.headers.get('content-type') || '';
    if (!response.ok || !/^image\/(jpeg|png|webp|gif)\b/i.test(type)) { await response.body?.cancel(); return null; }
    const cover = { type, data: Buffer.from(await response.arrayBuffer()) };
    if (key === this.key) { this.covers.set(id, cover); while (this.covers.size > COVERS) this.covers.delete(this.covers.keys().next().value); }
    return cover;
  }
  // Autoplay continues through the server library after the current song.
  related(id, count = 50) {
    const tracks = this.library(), index = tracks.findIndex(t => t.id === id);
    return [...tracks.slice(index + 1), ...tracks.slice(0, Math.max(0, index))].slice(0, count);
  }
}
module.exports = { Audical, TRACK_ID, coverUrl, normalizeUrl, trackFrom };
