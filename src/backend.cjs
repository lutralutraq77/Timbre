const { spawn } = require('node:child_process');
const path = require('node:path');
const { InnerTubeEngine } = require('./innertubex.cjs');
const VIDEO_ID = /^[a-zA-Z0-9_-]{11}$/;

function requestError(stderr, timedOut = false) {
  let message, retryable = false;
  if (timedOut) {
    message = 'The music service took too long. Please retry.'; retryable = true;
  } else if (/confirm.{0,20}(?:not a bot|you.re not a bot)|not a bot|HTTP Error 429|too many requests/i.test(stderr)) {
    message = 'YouTube is temporarily blocking music requests. Wait a little, then press Retry. Local music still works.';
    retryable = true;
  } else if (/sign in|confirm your age|login required/i.test(stderr)) {
    message = 'This track requires a YouTube account or age verification. Musical does not support sign-in; choose another song.';
  } else if (/resolve|network|connection|timed out|HTTP Error 5\d\d/i.test(stderr)) {
    message = 'Cannot reach YouTube. Check your connection and retry.'; retryable = true;
  } else if (/unavailable|private|removed|not available/i.test(stderr)) {
    message = 'This track is unavailable. Choose another song.';
  } else {
    message = 'YouTube could not provide this track. Try again or update the music backend (see README).';
  }
  return Object.assign(new Error(message), {
    retryable,
    fallbackAllowed: retryable || /requested format.*not available|no video formats|only images/i.test(stderr)
  });
}

function youtubeId(value) {
  if (VIDEO_ID.test(value)) return value;
  try {
    const url = new URL(value);
    if (url.protocol !== 'https:') return null;
    const host = url.hostname;
    const id = host === 'youtu.be' ? url.pathname.slice(1) :
      ['youtube.com', 'www.youtube.com', 'music.youtube.com', 'm.youtube.com'].includes(host)
        ? (url.searchParams.get('v') || url.pathname.match(/^\/(?:shorts|embed)\/([^/]+)$/)?.[1]) : null;
    return VIDEO_ID.test(id || '') ? id : null;
  } catch { return null; }
}
// Live broadcasts play as endless streams; autoplay keeps them out so a song never leads into one.
function trackFrom(entry, allowLive = false) {
  const live = entry?.is_live === true || entry?.live_status === 'is_live';
  if (!entry || !VIDEO_ID.test(entry.id || '') || (live && !allowLive) || entry.duration === 0) return null;
  return { id: entry.id, title: String(entry.track || entry.title || 'Untitled').slice(0, 500),
    artist: String(entry.artist || entry.uploader || entry.channel || 'YouTube').slice(0, 300),
    duration: Number(entry.duration) || 0, kind: 'youtube',
    artwork: `https://i.ytimg.com/vi/${entry.id}/hqdefault.jpg` };
}
class Backend {
  constructor(root, { delay = ms => new Promise(resolve => setTimeout(resolve, ms)), engine = null, tokens = null, metadataExecutable = null } = {}) {
    this.python = metadataExecutable || path.join(root, '.venv/bin/python'); this.metadataArgs = metadataExecutable ? [] : ['-m', 'yt_dlp']; this.jobs = new Set(); this.cache = new Map(); this.pendingStreams = new Map(); this.relatedCache = new Map(); this.pendingRelated = new Map();
    this.delay = delay; this.closed = false; this.failedClients = new Map();
    this.engine = engine || new InnerTubeEngine(root, { tokens });
  }
  async run(args, timeout = 45000) {
    try { return await this.runOnce(args, timeout); }
    catch (error) {
      if (!error.retryable || this.closed) throw error;
      // A single delayed retry handles intermittent service failures without looping.
      await this.delay(1500);
      if (this.closed) throw error;
      return this.runOnce(args, timeout);
    }
  }
  runOnce(args, timeout = 45000) {
    if (this.closed) return Promise.reject(new Error('Music backend is closed.'));
    if (this.jobs.size >= 6) return Promise.reject(new Error('Several music requests are still loading. Try again in a moment.'));
    return new Promise((resolve, reject) => {
      const child = spawn(this.python, [...this.metadataArgs, '--ignore-config', '--no-warnings',
        '--no-progress', '--socket-timeout', '12', '--retries', '1', '--extractor-retries', '1',
        '--js-runtimes', 'node:/usr/bin/node', ...args], { stdio: ['ignore', 'pipe', 'pipe'] });
      this.jobs.add(child); let out = '', err = '', timedOut = false;
      const timer = setTimeout(() => { timedOut = true; child.kill('SIGKILL'); }, timeout);
      child.stdout.on('data', data => { out += data; if (out.length > 12_000_000) child.kill('SIGKILL'); });
      child.stderr.on('data', data => { err = (err + data).slice(-6000); });
      child.on('error', () => { clearTimeout(timer); this.jobs.delete(child); reject(new Error('Music backend is missing. Run scripts/setup.sh.')); });
      child.on('close', code => {
        clearTimeout(timer); this.jobs.delete(child);
        if (code !== 0) {
          reject(Object.assign(requestError(err, timedOut), { detail: err })); return;
        }
        try { resolve(JSON.parse(out)); } catch { reject(new Error('The music service returned an invalid response. Please retry.')); }
      });
    });
  }
  async search(query) {
    if (typeof query !== 'string' || !query.trim() || query.length > 300) throw new Error('Enter a song or artist (up to 300 characters).');
    const id = youtubeId(query.trim());
    if (/^https?:/i.test(query.trim()) && !id) throw new Error('Paste a YouTube song link, or search by song or artist.');
    const data = await this.run(['--flat-playlist', '--dump-single-json', '--playlist-end', '25', '--',
      id ? `https://www.youtube.com/watch?v=${id}` : `ytsearch25:${query.trim()}`]);
    return (data.entries || [data]).map(entry => trackFrom(entry, true)).filter(Boolean);
  }
  async related(track) {
    if (!VIDEO_ID.test(track.id)) throw new Error('Invalid song.');
    if (this.closed) throw new Error('Music backend is closed.');
    const cached = this.relatedCache.get(track.id);
    if (cached && cached.expires > Date.now()) return structuredClone(cached.tracks);
    if (!this.pendingRelated.has(track.id)) {
      const job = this.run(['--flat-playlist', '--dump-single-json', '--playlist-end', '25', '--',
        `https://www.youtube.com/watch?v=${track.id}&list=RD${track.id}`]).then(data => {
        const tracks = (data.entries || []).map(entry => trackFrom(entry)).filter(Boolean);
        if (!this.closed && tracks.length) {
          this.relatedCache.delete(track.id);
          this.relatedCache.set(track.id, { tracks, expires: Date.now() + 5 * 60 * 1000 });
          while (this.relatedCache.size > 50) this.relatedCache.delete(this.relatedCache.keys().next().value);
        }
        return tracks;
      }).finally(() => this.pendingRelated.delete(track.id));
      this.pendingRelated.set(track.id, job);
    }
    return structuredClone(await this.pendingRelated.get(track.id));
  }
  async stream(id, refresh = false) {
    if (!VIDEO_ID.test(id)) throw new Error('Invalid song.');
    const previous = refresh ? this.cache.get(id) : null;
    if (refresh) {
      this.cache.delete(id);
      const client = previous?.profile || previous?.client;
      if (client) {
        const failed = this.failedClients.get(id) || new Map();
        failed.set(client, Date.now() + 5 * 60 * 1000); this.failedClients.set(id, failed);
        if (this.failedClients.size > 100) this.failedClients.delete(this.failedClients.keys().next().value);
      }
    }
    const failed = this.failedClients.get(id);
    if (failed) for (const [client, expires] of failed) if (expires <= Date.now()) failed.delete(client);
    const excludedClients = failed ? [...failed.keys()] : [];
    const cached = this.cache.get(id);
    if (cached && cached.expires > Date.now()) return cached;
    // Hover, queue preloading, and Play share the same extraction instead of competing.
    if (this.pendingStreams.has(id)) return this.pendingStreams.get(id);
    const pending = this.extractStream(id, refresh, excludedClients).finally(() => this.pendingStreams.delete(id));
    this.pendingStreams.set(id, pending); return pending;
  }
  async extractStream(id, refresh = false, excludedClients = []) {
    const data = await this.engine.extract(id, refresh, excludedClients);
    if (data.configRefreshed) this.failedClients.clear();
    const url = new URL(data.url);
    if (url.protocol !== 'https:' || !url.hostname.endsWith('.googlevideo.com')) throw new Error('The playback engine returned an unsupported stream.');
    const serverExpiry = Number(url.searchParams.get('expire')) * 1000;
    const expires = Math.min(Date.now() + 30 * 60 * 1000, Number(data.expires) || Infinity,
      serverExpiry > 0 ? serverExpiry - 60000 : Infinity);
    const extension = /webm|opus/.test(data.mimeType || '') ? 'webm' : 'm4a';
    const stream = { ...data, id, live: url.searchParams.get('live') === '1', url: url.href, headers: data.headers || {}, expires, extension };
    if (this.cache.size > 100) this.cache.delete(this.cache.keys().next().value);
    this.cache.set(id, stream); return stream;
  }
  close() { this.closed = true; this.relatedCache.clear(); this.engine.close(); for (const job of this.jobs) job.kill('SIGKILL'); }
}
module.exports = { Backend, youtubeId, trackFrom, VIDEO_ID, requestError };
