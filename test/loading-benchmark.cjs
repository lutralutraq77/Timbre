// Isolated live timing; never prints media URLs, headers or token values.
const { app } = require('electron');
const path = require('node:path');
const fs = require('node:fs/promises');
const { performance } = require('node:perf_hooks');
const { Backend } = require('../src/backend.cjs');
const { NzikTokens } = require('../src/nzik-tokens.cjs');
const { AudioCache } = require('../src/audio-cache.cjs');
const root = path.resolve(__dirname, '..');
app.setPath('userData', path.join(root, 'test-output/loading-profile'));
app.whenReady().then(async () => {
  const backend = new Backend(root, { tokens: new NzikTokens(root) });
  const cache = new AudioCache((...args) => fetch(...args));
  const timing = { measuredAt: new Date().toISOString(), prepared: process.argv.includes('--prepare'), tracks: [] };
  try {
    let start = performance.now(); await backend.engine.start(); timing.startupMs = Math.round(performance.now() - start);
    if (timing.prepared) { start = performance.now(); await backend.engine.prepare(); timing.preparationMs = Math.round(performance.now() - start); }
    for (const id of ['pk9qhimEE-w', '5Y0da_fSK8I', 'Zi_XLOBDo_Y']) {
      start = performance.now(); const entry = await backend.stream(id); const resolved = performance.now();
      const warmed = await cache.warm(entry); const buffered = performance.now();
      const again = await backend.stream(id);
      timing.tracks.push({ extractionMs: Math.round(resolved - start), bufferMs: Math.round(buffered - resolved), cachedResolveMs: Math.round(performance.now() - buffered), warmed, sameEntry: again === entry, client: entry.client });
    }
    console.log(JSON.stringify(timing, null, 2));
    await fs.writeFile(path.join(root, 'test-output', timing.prepared ? 'loading-prepared.json' : 'loading-baseline.json'), JSON.stringify(timing, null, 2));
    backend.close(); app.exit(timing.tracks.every(t => t.warmed && t.sameEntry) ? 0 : 1);
  } catch (error) { console.error(error.message); backend.close(); app.exit(1); }
});
