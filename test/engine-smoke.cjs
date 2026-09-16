const { app } = require('electron');
const path = require('node:path');
const assert = require('node:assert/strict');
const { Backend } = require('../src/backend.cjs');
const { NzikTokens } = require('../src/nzik-tokens.cjs');
const { AudioCache } = require('../src/audio-cache.cjs');
const root = path.resolve(__dirname, '..');
const runtimeRoot = process.argv.includes('--packaged') ? path.join(root, 'dist/linux-unpacked/resources/app') : root;
app.setPath('userData', path.join(root, 'test-output/engine-profile'));
app.whenReady().then(async () => {
  const tokens = new NzikTokens(runtimeRoot), get = tokens.get.bind(tokens);
  let requested = 0, supplied = 0;
  tokens.get = async (...args) => { requested++; const result = await get(...args); if (result) supplied++; return result; };
  const backend = new Backend(runtimeRoot, { tokens, metadataExecutable: process.argv.includes('--packaged') ? path.join(runtimeRoot, '.runtime/tools/yt-dlp') : null });
  try {
    const cache = new AudioCache((...args) => fetch(...args));
    for (const id of ['pk9qhimEE-w', '5Y0da_fSK8I', 'Zi_XLOBDo_Y']) {
      const stream = await backend.stream(id);
      assert.equal(stream.engine, 'InnerTubeX v0.6.0');
      assert.equal(await cache.warm(stream), true);
      console.log('PASS original engine + audio buffer', { client: stream.client, bounded: stream.requireBoundedRange });
    }
    console.log('TOKEN ADAPTER', { requested, supplied });
    if (requested) assert.ok(supplied > 0, 'Electron port of N-Zik token generator produces tokens');
    backend.close(); app.exit(0);
  } catch (error) { console.error(error.message); console.log('TOKEN ADAPTER', { requested, supplied }); backend.close(); app.exit(1); }
});
