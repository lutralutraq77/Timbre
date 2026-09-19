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
test('cached downloads preserve original bytes and format even if evicted during save dialog',async t=>{
 const {openCachedDownload}=require('../src/download.cjs');const dir=await directory(t);
 for(const [extension,header] of [['webm','1a45dfa30000000000000000'],['m4a','00000018667479704d344120']]){
  const source=path.join(dir,'cache.audio'),destination=path.join(dir,'song.'+extension);
  const bytes=Buffer.concat([Buffer.from(header,'hex'),Buffer.from('cached audio')]);await fs.writeFile(source,bytes);
  const cached=await openCachedDownload(source);assert.equal(cached.entry.extension,extension);await fs.unlink(source);
  try{await downloadTo(cached.fetch,cached.entry,destination);assert.deepEqual(await fs.readFile(destination),bytes);}finally{await cached.close();}
 }
 assert.equal(await openCachedDownload(path.join(dir,'missing')),null);
 const invalid=path.join(dir,'invalid.audio');await fs.writeFile(invalid,'not audio');assert.equal(await openCachedDownload(invalid),null);
});
test('cancelling a cached download leaves an existing destination untouched',async t=>{
 const {openCachedDownload}=require('../src/download.cjs');const dir=await directory(t),source=path.join(dir,'cache.audio'),file=path.join(dir,'saved.webm');
 await fs.writeFile(source,Buffer.concat([Buffer.from('1a45dfa30000000000000000','hex'),Buffer.alloc(100000)]));await fs.writeFile(file,'existing');
 const cached=await openCachedDownload(source),abort=new AbortController();
 try{await assert.rejects(downloadTo(cached.fetch,cached.entry,file,{signal:abort.signal,progress:()=>abort.abort()}),/abort/i);}finally{await cached.close();}
 assert.equal(await fs.readFile(file,'utf8'),'existing');assert.deepEqual((await fs.readdir(dir)).sort(),['cache.audio','saved.webm']);
});
