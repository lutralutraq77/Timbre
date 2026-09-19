const { fetchMedia } = require('./media-fetch.cjs');
const fs = require('node:fs');
const fsp = require('node:fs/promises');
const path = require('node:path');
const { randomUUID } = require('node:crypto');
const { Readable, Transform } = require('node:stream');
const { pipeline } = require('node:stream/promises');
async function downloadTo(fetch, entry, destination, { signal, progress = () => {} } = {}) {
  const partial = path.join(path.dirname(destination), `.musical-${randomUUID()}.part`);
  try {
    const response = await fetchMedia(fetch, entry, { headers: entry.headers, signal });
    if (!response.ok || !response.body) { await response.body?.cancel(); throw new Error('The audio could not be downloaded. Please retry.'); }
    const type = response.headers.get('content-type') || '';
    if (type && !/^(audio\/|video\/|application\/octet-stream)/i.test(type)) { await response.body.cancel(); throw new Error('The server did not return audio.'); }
    const total = Number(response.headers.get('content-length')) || 0;
    let received = 0, last = 0;
    const counter = new Transform({ transform(chunk, _encoding, callback) {
      received += chunk.length;
      if (Date.now() - last >= 200) { last = Date.now(); progress({ received, total }); }
      callback(null, chunk);
    } });
    await pipeline(Readable.fromWeb(response.body), counter, fs.createWriteStream(partial, { flags: 'wx', mode: 0o600 }), { signal });
    if (signal) signal.throwIfAborted();
    if (!received || (total && total !== received)) throw new Error('The download was incomplete. Please retry.');
    await fsp.rename(partial, destination);
    progress({ received, total: received, complete: true });
    return destination;
  } finally { await fsp.unlink(partial).catch(error => { if (error.code !== 'ENOENT') throw error; }); }
}
// Keep a handle open while the save dialog is shown so cache eviction cannot
// remove the source underneath an explicitly requested download.
async function openCachedDownload(file) {
  if (!file) return null;
  let handle;
  try {
    handle = await fsp.open(file, 'r');
    const { size } = await handle.stat();
    const header = Buffer.alloc(12);
    await handle.read(header, 0, header.length, 0);
    const extension = header.readUInt32BE(0) === 0x1a45dfa3 ? 'webm' : header.toString('ascii', 4, 8) === 'ftyp' ? 'm4a' : null;
    if (!extension || size < 12) { await handle.close(); return null; }
    return {
      entry: { url: 'https://cache.invalid/audio', extension, headers: {} },
      fetch: async () => new Response(Readable.toWeb(handle.createReadStream({ start: 0, autoClose: false })), {
        headers: { 'Content-Type': extension === 'webm' ? 'audio/webm' : 'audio/mp4', 'Content-Length': String(size) }
      }),
      close: () => handle.close()
    };
  } catch (error) {
    await handle?.close();
    if (error.code === 'ENOENT') return null;
    throw error;
  }
}
module.exports = { downloadTo, openCachedDownload };
