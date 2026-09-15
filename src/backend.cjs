const { spawn } = require('node:child_process');
const path = require('node:path');
const VIDEO_ID = /^[a-zA-Z0-9_-]{11}$/;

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
function trackFrom(entry) {
  if (!entry || !VIDEO_ID.test(entry.id || '') || entry.is_live || entry.duration === 0) return null;
  return { id: entry.id, title: String(entry.track || entry.title || 'Untitled').slice(0, 500),
    artist: String(entry.artist || entry.uploader || entry.channel || 'YouTube').slice(0, 300),
    duration: Number(entry.duration) || 0, kind: 'youtube',
    artwork: `https://i.ytimg.com/vi/${entry.id}/hqdefault.jpg` };
}
class Backend {
  constructor(root) { this.python = path.join(root, '.venv/bin/python'); this.jobs = new Set(); this.cache = new Map(); this.pendingStreams = new Map(); }
  run(args, timeout = 45000) {
    if (this.jobs.size >= 6) return Promise.reject(new Error('Several music requests are still loading. Try again in a moment.'));
    return new Promise((resolve, reject) => {
      const child = spawn(this.python, ['-m', 'yt_dlp', '--ignore-config', '--no-warnings',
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
          const message = timedOut ? 'The music service took too long. Please retry.' :
            /sign in|confirm you|bot/i.test(err) ? 'YouTube requires sign-in for this request. Try another track; local music still works.' :
            /resolve|network|connection|timed out/i.test(err) ? 'Cannot reach YouTube. Check your connection and retry.' :
            /unavailable|private|removed|not available/i.test(err) ? 'This track is unavailable. Choose another song.' :
            'YouTube could not provide this track. Try again or update the music backend (see README).';
          reject(new Error(message)); return;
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
    return (data.entries || [data]).map(trackFrom).filter(Boolean);
  }
  async related(track) {
    if (!VIDEO_ID.test(track.id)) throw new Error('Invalid song.');
    const data = await this.run(['--flat-playlist', '--dump-single-json', '--playlist-end', '25', '--',
      `https://www.youtube.com/watch?v=${track.id}&list=RD${track.id}`]);
    return (data.entries || []).map(trackFrom).filter(Boolean);
  }
  async stream(id, refresh = false) {
    if (!VIDEO_ID.test(id)) throw new Error('Invalid song.');
    if (refresh) this.cache.delete(id);
    const cached = this.cache.get(id);
    if (cached && cached.expires > Date.now()) return cached;
    // Hover, queue preloading, and Play share the same extraction instead of competing.
    if (this.pendingStreams.has(id)) return this.pendingStreams.get(id);
    const pending = this.extractStream(id).finally(() => this.pendingStreams.delete(id));
    this.pendingStreams.set(id, pending); return pending;
  }
  async extractStream(id) {
    const data = await this.run(['--no-playlist', '--dump-single-json', '-f', 'bestaudio[ext=m4a]/bestaudio', '--',
      `https://www.youtube.com/watch?v=${id}`], 60000);
    const url = new URL(data.url);
    if (url.protocol !== 'https:' || !url.hostname.endsWith('.googlevideo.com')) throw new Error('The music service returned an unsupported stream.');
    const serverExpiry = Number(url.searchParams.get('expire')) * 1000;
    const expires = Math.min(Date.now() + 30 * 60 * 1000, serverExpiry > 0 ? serverExpiry - 60000 : Infinity);
    const extension = ['m4a', 'webm', 'opus', 'ogg', 'mp3'].includes(data.ext) ? data.ext : 'm4a';
    const stream = { url: url.href, headers: data.http_headers || {}, expires, extension };
    if (this.cache.size > 100) this.cache.delete(this.cache.keys().next().value);
    this.cache.set(id, stream); return stream;
  }
  close() { for (const job of this.jobs) job.kill('SIGKILL'); }
}
module.exports = { Backend, youtubeId, trackFrom, VIDEO_ID };
