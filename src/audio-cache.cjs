const { fetchMedia } = require('./media-fetch.cjs');
// Keep a bounded, in-memory start buffer. Never store signed URLs or audio on disk.
class AudioCache {
  constructor(fetch, { bytes = 1024 * 1024, entries = 6 } = {}) {
    this.fetch = fetch; this.bytes = bytes; this.limit = entries;
    this.cache = new Map(); this.pending = new Map();
  }
  warm(entry) {
    if (this.cache.has(entry.url)) return Promise.resolve(true);
    if (this.pending.has(entry.url)) return this.pending.get(entry.url);
    if (this.pending.size >= 2) return Promise.resolve(false);
    const job = this.load(entry).catch(() => false).finally(() => this.pending.delete(entry.url));
    this.pending.set(entry.url, job); return job;
  }
  async load(entry) {
    const response = await fetchMedia(this.fetch, entry, { headers: { ...entry.headers, Range: `bytes=0-${this.bytes - 1}` }, signal: AbortSignal.timeout(15000) });
    const range = /^bytes 0-(\d+)\/(\d+)$/.exec(response.headers.get('Content-Range') || '');
    if (response.status !== 206 || !range || Number(range[1]) >= this.bytes) {
      await response.body?.cancel(); return false;
    }
    const expected = Number(range[1]) + 1, chunks = []; let length = 0;
    if (!Number.isSafeInteger(Number(range[2])) || Number(range[2]) < expected) { await response.body?.cancel(); return false; }
    const reader = response.body.getReader();
    try {
      while (true) {
        const { done, value } = await reader.read(); if (done) break;
        length += value.byteLength;
        if (length > expected) { await reader.cancel(); return false; }
        chunks.push(Buffer.from(value));
      }
    } finally { reader.releaseLock(); }
    if (length !== expected) return false;
    this.cache.delete(entry.url);
    this.cache.set(entry.url, { data: Buffer.concat(chunks), total: Number(range[2]), type: response.headers.get('Content-Type') || 'audio/mp4' });
    while (this.cache.size > this.limit) this.cache.delete(this.cache.keys().next().value);
    return true;
  }
  async respond(request, entry) {
    const cached = this.cache.get(entry.url), range = request.headers.get('Range');
    const match = range ? /^bytes=(\d+)-(\d*)$/.exec(range) : null;
    if (!cached || (range && !match)) return this.forward(request, entry);
    const start = match ? Number(match[1]) : 0;
    const end = match?.[2] ? Math.min(Number(match[2]), cached.total - 1) : cached.total - 1;
    if (start >= cached.data.length || start > end) return this.forward(request, entry);
    this.cache.delete(entry.url); this.cache.set(entry.url, cached);
    const headers = { 'Content-Type': cached.type, 'Content-Length': String(end - start + 1), 'Accept-Ranges': 'bytes' };
    if (range) headers['Content-Range'] = `bytes ${start}-${end}/${cached.total}`;
    if (request.method === 'HEAD') return new Response(null, { status: range ? 206 : 200, headers });
    const prefix = cached.data.subarray(start, Math.min(end + 1, cached.data.length));
    if (end < cached.data.length) return new Response(prefix, { status: range ? 206 : 200, headers });
    const abort = new AbortController();
    const signal = AbortSignal.any([request.signal, abort.signal]);
    let reader, first = true;
    // Return cached bytes immediately. Only subsequent pulls wait on the network.
    const stream = new ReadableStream({
      pull: async controller => {
        if (first) { first = false; controller.enqueue(prefix); return; }
        try {
          if (!reader) {
            const response = await fetchMedia(this.fetch, entry, { headers: { ...entry.headers, Range: `bytes=${cached.data.length}-${end}` }, signal });
            const actual = response.headers.get('Content-Range');
            if (response.status !== 206 || actual !== `bytes ${cached.data.length}-${end}/${cached.total}`) {
              await response.body?.cancel(); throw new Error('Audio range changed; reload the track.');
            }
            reader = response.body.getReader();
          }
          const { done, value } = await reader.read();
          if (done) controller.close(); else controller.enqueue(value);
        } catch (error) { controller.error(error); }
      },
      cancel: async () => { abort.abort(); if (reader) await reader.cancel().catch(() => {}); }
    });
    return new Response(stream, { status: range ? 206 : 200, headers });
  }
  forward(request, entry) {
    const headers = { ...entry.headers };
    if (request.headers.has('Range')) headers.Range = request.headers.get('Range');
    return fetchMedia(this.fetch, entry, { method: request.method, headers, signal: request.signal });
  }
}
module.exports = { AudioCache };
