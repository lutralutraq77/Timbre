// Adapt N-Zik/InnerTubeX bounded-range streams to Electron's continuous body.
async function fetchMedia(fetch, entry, options = {}) {
  if (!entry.requireBoundedRange && !entry.useRangeChunks) return fetch(entry.url, options);
  const total = Number(entry.contentLength);
  if (!Number.isSafeInteger(total) || total <= 0) throw new Error('The playback engine did not provide the audio length.');
  const headersIn = new Headers(options.headers || entry.headers);
  const range = headersIn.get('Range');
  const match = range && /^bytes=(\d*)-(\d*)$/.exec(range);
  if (range && (!match || (!match[1] && !match[2]))) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${total}` } });
  const start = !range ? 0 : match[1] ? Number(match[1]) : Math.max(0, total - Number(match[2]));
  const end = range && match[1] && match[2] ? Math.min(Number(match[2]), total - 1) : total - 1;
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start > end || start >= total) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${total}` } });
  const headers = { 'Content-Type': entry.mimeType || 'audio/mp4', 'Content-Length': String(end - start + 1), 'Accept-Ranges': 'bytes' };
  if (range) headers['Content-Range'] = `bytes ${start}-${end}/${total}`;
  if (options.method === 'HEAD') return new Response(null, { status: range ? 206 : 200, headers });
  const abort = new AbortController(), signal = options.signal ? AbortSignal.any([options.signal, abort.signal]) : abort.signal;
  const chunkSize = Math.max(1, Math.min(Number(entry.rangeChunkSizeBytes) || 1024 * 1024, 10 * 1024 * 1024));
  let offset = start, reader = null, expected = 0, received = 0;
  const body = new ReadableStream({
    async pull(controller) {
      try {
        while (true) {
        signal.throwIfAborted();
        if (!reader) {
          if (offset > end) { controller.close(); return; }
          const last = Math.min(end, offset + chunkSize - 1);
          const outgoing = new Headers(headersIn); outgoing.set('Range', `bytes=${offset}-${last}`);
          const response = await fetch(entry.url, { ...options, method: 'GET', headers: outgoing, signal });
          if (response.status !== 206 || response.headers.get('Content-Range') !== `bytes ${offset}-${last}/${total}`) {
            await response.body?.cancel(); throw new Error('Audio range was rejected. Retry the track.');
          }
          expected = last - offset + 1; received = 0; reader = response.body.getReader();
        }
        const { value, done } = await reader.read();
        if (done) {
          reader.releaseLock(); reader = null;
          if (received !== expected) throw new Error('Audio range was incomplete. Retry the track.');
          offset += received;
          if (offset > end) { controller.close(); return; }
        } else {
          received += value.byteLength;
          if (received > expected) { await reader.cancel(); throw new Error('Audio range exceeded its declared length.'); }
          controller.enqueue(value); return;
        }
        }
      } catch (error) { abort.abort(); await reader?.cancel().catch(() => {}); controller.error(error); }
    },
    async cancel() { abort.abort(); await reader?.cancel().catch(() => {}); }
  });
  return new Response(body, { status: range ? 206 : 200, headers });
}
module.exports = { fetchMedia };
