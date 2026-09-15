const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { downloadTo } = require('../src/download.cjs');
const entry = { url: 'https://a.googlevideo.com/audio', headers: {} };
async function directory(t) { const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'musical-download-test-')); t.after(() => fs.rm(dir, { recursive: true, force: true })); return dir; }
test('downloads exact bytes, reports completion and removes its temporary file', async t => {
  const dir = await directory(t), file = path.join(dir, 'song.m4a'), progress = [];
  await downloadTo(async () => new Response('music', { headers: { 'content-type': 'audio/mp4', 'content-length': '5' } }), entry, file, { progress: data => progress.push(data) });
  assert.equal(await fs.readFile(file, 'utf8'), 'music'); assert.deepEqual(await fs.readdir(dir), ['song.m4a']); assert.equal(progress.at(-1).complete, true);
});
test('failed downloads preserve existing files', async t => {
  const dir = await directory(t), file = path.join(dir, 'song.m4a'); await fs.writeFile(file, 'original');
  await assert.rejects(downloadTo(async () => new Response('short', { headers: { 'content-type': 'audio/mp4', 'content-length': '30' } }), entry, file), /incomplete/);
  assert.equal(await fs.readFile(file, 'utf8'), 'original'); assert.deepEqual(await fs.readdir(dir), ['song.m4a']);
});
test('cancellation removes only the partial download', async t => {
  const dir = await directory(t), file = path.join(dir, 'song.m4a'), abort = new AbortController();
  const stream = new ReadableStream({ start(controller) { controller.enqueue(new Uint8Array(200)); } });
  const job = downloadTo(async () => new Response(stream, { headers: { 'content-type': 'audio/mp4' } }), entry, file, { signal: abort.signal, progress: () => abort.abort() });
  await assert.rejects(job, /abort/i); assert.deepEqual(await fs.readdir(dir), []);
});
test('HTML errors are never saved as audio', async t => {
  const dir = await directory(t);
  await assert.rejects(downloadTo(async () => new Response('<html>Error</html>', { headers: { 'content-type': 'text/html' } }), entry, path.join(dir, 'song.m4a')), /did not return audio/);
  assert.deepEqual(await fs.readdir(dir), []);
});
