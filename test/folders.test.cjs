const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { Folders } = require('../src/folders.cjs');
async function setup(t, names) {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'timbre-folders-')); t.after(() => fs.rm(dir, { recursive: true, force: true }));
  const music = path.join(dir, 'Music'); await fs.mkdir(path.join(music, 'Album'), { recursive: true });
  const files = names.map(n => path.join(music, n)); for (const file of files) await fs.writeFile(file, 'sound of ' + path.basename(file));
  const folders = new Folders(path.join(dir, 'folders.json')); await folders.init(); await folders.add(music); await folders.remember(files);
  return { dir, music, files, folders };
}
test('new, changed, deleted, moved and renamed files are told apart', async t => {
  const { music, files, folders } = await setup(t, ['a.mp3', 'b.flac', 'c.ogg', 'Album/d.m4a', 'e.mp3']);
  assert.deepEqual((({ states, ...r }) => r)(await folders.scan(files)), { fresh: [], changed: [], missing: [], moved: [], unavailable: [] });
  await fs.writeFile(path.join(music, 'new.opus'), 'new'); await fs.writeFile(path.join(music, 'cover.jpg'), 'x'); await fs.writeFile(path.join(music, '.hidden.mp3'), 'x'); await fs.writeFile(path.join(music, 'empty.mp3'), '');
  await fs.writeFile(files[0], 'other sound'); await fs.rm(files[2]); await fs.rename(files[3], path.join(music, 'renamed.m4a'));
  const result = await folders.scan(files);
  assert.deepEqual(result.fresh, [path.join(music, 'new.opus')]); assert.deepEqual(result.changed, [files[0]]); assert.deepEqual(result.missing, [files[2]]);
  assert.deepEqual(result.moved, [{ from: files[3], to: path.join(music, 'renamed.m4a') }]);
});
test('an unplugged or emptied drive never makes songs look deleted', async t => {
  const { dir, music, files, folders } = await setup(t, ['a.mp3', 'b.mp3']);
  await fs.rename(music, path.join(dir, 'away')); let result = await folders.scan(files);
  assert.deepEqual([result.missing, result.unavailable], [[], [music]]);
  await fs.mkdir(music); result = await folders.scan(files); assert.deepEqual([result.missing, result.unavailable], [[], [music]]);
});
test('identical copies are not mistaken for a move', async t => {
  const { music, files, folders } = await setup(t, ['a.mp3']), stat = await fs.stat(files[0]);
  for (const name of ['x.mp3', 'y.mp3']) { await fs.copyFile(files[0], path.join(music, name)); await fs.utimes(path.join(music, name), stat.atime, stat.mtime); }
  await fs.rm(files[0]); const result = await folders.scan(files);
  assert.deepEqual(result.moved, []); assert.equal(result.missing.length, 1); assert.equal(result.fresh.length, 2);
});
test('removed songs stay away until their folder is added again, and settings survive a restart', async t => {
  const { dir, music, files, folders } = await setup(t, ['a.mp3', 'b.mp3']); await folders.ignore([files[1]]);
  assert.deepEqual((await folders.scan([files[0]])).fresh, []);
  const again = new Folders(path.join(dir, 'folders.json')); await again.init(); assert.deepEqual(again.folders, [{ path: music, book: false }]); assert.deepEqual((await again.scan([files[0]])).fresh, []);
  await again.add(path.join(music, 'Album')); assert.equal(again.folders.length, 1);
  await again.add(music); assert.deepEqual((await again.scan([files[0]])).fresh, [files[1]]);
});
