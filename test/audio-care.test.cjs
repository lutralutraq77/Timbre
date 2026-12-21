const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { Worker } = require('node:worker_threads');
const { execFileSync, spawnSync } = require('node:child_process');
const { repair, findCutoff, checkFile, checkFiles } = require('../src/audio-care.cjs');
const { artwork, metadata } = require('../src/library-tools.cjs');
const skip = spawnSync('ffmpeg', ['-version']).status === 0 ? false : 'FFmpeg is not installed';
const run = (...args) => execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args]);
const folder = async t => { const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'timbre-care-')); t.after(() => fs.rm(dir, { recursive: true, force: true })); return dir; };
// Changing chords over noise: enough detail to tell one "song" from another.
function song(file, seed, length = 30) {
  let s = seed; const random = () => (s = (s * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff, rate = 44100, data = Buffer.alloc(44 + length * rate * 2);
  data.write('RIFF', 0); data.writeUInt32LE(data.length - 8, 4); data.write('WAVEfmt ', 8); data.writeUInt32LE(16, 16); data.writeUInt16LE(1, 20); data.writeUInt16LE(1, 22); data.writeUInt32LE(rate, 24); data.writeUInt32LE(rate * 2, 28); data.writeUInt16LE(2, 32); data.writeUInt16LE(16, 34); data.write('data', 36); data.writeUInt32LE(length * rate * 2, 40);
  let notes = []; for (let i = 0; i < length * rate; i++) { if (i % (rate / 5) === 0) notes = Array.from({ length: 5 }, () => 200 + random() * 1900); let v = (random() - 0.5) * 3000; for (const f of notes) v += 3500 * Math.sin(2 * Math.PI * f * i / rate); data.writeInt16LE(Math.max(-32768, Math.min(32767, v | 0)), 44 + i * 2); }
  return fs.writeFile(file, data);
}
const duplicates = files => new Promise((resolve, reject) => { const worker = new Worker(path.join(__dirname, '../src/duplicates-worker.cjs'), { workerData: { files } }); worker.on('error', reject); worker.on('message', m => { if (m.groups) resolve(m); }); });

test('the same recording is found across formats, tags and small offsets', { skip }, async t => {
  const dir = await folder(t), at = n => path.join(dir, n); await song(at('a.wav'), 1); await song(at('b.wav'), 2);
  run('-i', at('a.wav'), '-c:a', 'libmp3lame', '-b:a', '96k', '-metadata', 'title=Other', at('a.mp3')); run('-i', at('a.wav'), '-c:a', 'libopus', '-b:a', '64k', at('a.opus'));
  run('-i', at('a.wav'), '-af', 'adelay=700,volume=0.5', at('late.flac')); run('-i', at('a.wav'), '-t', '15', at('half.flac'));
  run('-f', 'lavfi', '-i', 'anullsrc', '-t', '30', at('quiet1.flac')); run('-f', 'lavfi', '-i', 'anullsrc', '-t', '30', at('quiet2.flac')); await fs.writeFile(at('broken.mp3'), 'no');
  const files = await Promise.all((await fs.readdir(dir)).sort().map(async id => ({ id, file: at(id), duration: (await metadata(at(id))).duration || 0 })));
  const { groups, failed } = await duplicates(files);
  assert.deepEqual(groups.map(g => g.sort()), [['a.mp3', 'a.opus', 'a.wav', 'late.flac']]); assert.deepEqual(failed, ['broken.mp3']);
});
test('a repair writes a new file with the cover and leaves the song alone', { skip }, async t => {
  const dir = await folder(t), wav = path.join(dir, 'x.wav'), file = path.join(dir, 'Song.mp3'), cover = path.join(dir, 'c.jpg'); await song(wav, 3, 10); run('-f', 'lavfi', '-i', 'color=red:s=64x64', '-frames:v', '1', cover);
  run('-i', wav, '-i', cover, '-map', '0', '-map', '1', '-c:a', 'libmp3lame', '-disposition:v', 'attached_pic', '-metadata', 'title=Song', file);
  const before = await fs.readFile(file), steps = [];
  for (const kind of ['declick', 'denoise', 'vinyl', 'strong']) await repair(file, kind, 'FLAC', { duration: 10, progress: p => steps.push(p) });
  const mp3 = await repair(file, 'denoise', 'MP3 320', { duration: 10 });
  assert.deepEqual((await fs.readdir(dir)).sort(), ['Song (restored) 2.flac', 'Song (restored) 3.flac', 'Song (restored) 4.flac', 'Song (restored).flac', 'Song (restored).mp3', 'Song.mp3', 'c.jpg', 'x.wav']);
  assert.ok((await fs.readFile(file)).equals(before)); assert.ok(steps.length);
  const info = await metadata(path.join(dir, 'Song (restored).flac')); assert.equal(info.title, 'Song'); assert.ok(Math.abs(info.duration - 10) < 0.2); assert.ok(await artwork(mp3));
  await assert.rejects(repair(file, 'constructor', 'FLAC'), /Choose a repair/);
  const stop = new AbortController(); setTimeout(() => stop.abort(), 30); await assert.rejects(repair(file, 'strong', 'FLAC', { duration: 10, signal: stop.signal }));
  assert.equal((await fs.readdir(dir)).filter(n => n.startsWith('.')).length, 0);
});
test('treble is only added to songs that lost it', { skip }, async t => {
  const dir = await folder(t), full = path.join(dir, 'full.flac'), cut = path.join(dir, 'cut.mp3');
  run('-f', 'lavfi', '-i', 'anoisesrc=d=10:c=pink:a=0.5', full); run('-i', full, '-c:a', 'libmp3lame', '-b:a', '64k', cut);
  assert.equal(await findCutoff(full, 10), null); assert.ok(await findCutoff(cut, 10) >= 13000);
  await assert.rejects(repair(full, 'enhance', 'FLAC', { duration: 10 }), /already has its full treble/); assert.match(await repair(cut, 'enhance', 'FLAC', { duration: 10 }), /cut \(enhanced\)\.flac$/);
});
test('damage is reported and healthy files are not', { skip }, async t => {
  const dir = await folder(t), at = n => path.join(dir, n); await song(at('ok.wav'), 4, 12);
  for (const [name, ...args] of [['ok.flac'], ['ok24.flac', '-sample_fmt', 's32'], ['ok.mp3', '-c:a', 'libmp3lame'], ['ok.m4a', '-c:a', 'aac'], ['ok.opus', '-c:a', 'libopus'], ['ok.ogg', '-c:a', 'libvorbis'], ['ok.webm', '-c:a', 'libopus']]) run('-i', at('ok.wav'), ...args, at(name));
  for (const name of await fs.readdir(dir)) assert.equal(await checkFile(at(name), { duration: 12 }), null, name);
  const flac = await fs.readFile(at('ok.flac')); flac.fill(0x55, flac.length >> 1, (flac.length >> 1) + 300); await fs.writeFile(at('bad.flac'), flac); assert.match(await checkFile(at('bad.flac'), { duration: 12 }), /checksum/);
  const mp3 = await fs.readFile(at('ok.mp3')); await fs.writeFile(at('cut.mp3'), mp3.subarray(0, mp3.length / 2)); assert.match(await checkFile(at('cut.mp3'), { duration: 12 }), /^Only 0:0\d/);
  await fs.writeFile(at('fake.flac'), 'nope'); assert.match(await checkFile(at('fake.flac')), /not a FLAC/); assert.match(await checkFile(at('gone.mp3')), /missing/);
});
test('contents that change without being saved are noticed', { skip }, async t => {
  const dir = await folder(t), file = path.join(dir, 'a.wav'); await song(file, 5, 3); await fs.utimes(file, 1e9, 1e9); const history = {}, files = [{ id: '1', file, duration: 3 }];
  assert.deepEqual(await checkFiles(files, history), []); const data = await fs.readFile(file); data[5000] ^= 1; await fs.writeFile(file, data); await fs.utimes(file, 1e9, 1e9);
  assert.match((await checkFiles(files, history))[0].problem, /disk may be failing/); await fs.utimes(file, new Date(), new Date()); assert.deepEqual(await checkFiles(files, history), []);
});
test('tags are read from Ogg and Opus files', { skip }, async t => {
  const dir = await folder(t);
  for (const [name, codec] of [['a.ogg', 'libvorbis'], ['a.opus', 'libopus']]) { const file = path.join(dir, name); run('-f', 'lavfi', '-i', 'sine=duration=1', '-c:a', codec, '-metadata', 'title=Song', '-metadata', 'artist=Band', file); const info = await metadata(file); assert.deepEqual([info.title, info.artist], ['Song', 'Band']); }
});
