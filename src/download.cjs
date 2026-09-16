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
module.exports = { downloadTo };
