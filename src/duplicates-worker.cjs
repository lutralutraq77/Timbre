/* Runs the duplicate search away from the player. GPL-3.0-only. */
const { parentPort, workerData } = require('node:worker_threads');
const { execFile } = require('node:child_process');
const { soundPrint, findDuplicates, RATE, SECONDS } = require('./duplicates.cjs');
const decode = file => new Promise((resolve, reject) => execFile('/usr/bin/ffmpeg', ['-hide_banner', '-loglevel', 'error', '-nostdin', '-t', String(SECONDS), '-i', file, '-map', '0:a:0', '-ac', '1', '-ar', String(RATE), '-f', 's16le', '-'],
  { encoding: 'buffer', maxBuffer: RATE * 2 * (SECONDS + 5), timeout: 60000 }, (error, out) => error ? reject(error) : resolve(out)));
(async () => {
  const waiting = [...workerData.files], total = waiting.length, items = [], failed = [];
  await Promise.all([0, 1, 2].map(async () => {
    for (let next; (next = waiting.shift());) {
      try { const data = await decode(next.file); items.push({ id: next.id, duration: next.duration, prints: soundPrint(new Int16Array(data.buffer.slice(data.byteOffset, data.byteOffset + data.length - data.length % 2))) }); }
      catch { failed.push(next.id); }
      parentPort.postMessage({ done: items.length + failed.length, total });
    }
  }));
  const order = new Map(workerData.files.map((f, i) => [f.id, i])); items.sort((a, b) => order.get(a.id) - order.get(b.id));
  parentPort.postMessage({ groups: findDuplicates(items), failed });
})();
