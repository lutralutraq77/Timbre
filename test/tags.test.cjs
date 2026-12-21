const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { execFileSync, spawnSync } = require('node:child_process');
const { rank, similarity, variantsIn } = require('../src/tag-matching.cjs');
const { TagFinder, canTag, cleanTags, defaultQuery, writeTags } = require('../src/tags.cjs');

const json = (data, status = 200) => new Response(JSON.stringify(data), { status });
function finder(answers) {
  const calls = [], waits = [];
  const fetch = async (url, options) => { calls.push({ url: new URL(url), options }); const host = new URL(url).host; const answer = answers[host]; if (!answer) throw new TypeError('fetch failed'); return answer(new URL(url)); };
  return { calls, waits, tags: new TagFinder(fetch, { agent: 'Timbre/test', delay: async ms => { waits.push(ms); } }) };
}
const deezerSong = (id, extra = {}) => ({ id, title: 'Blue Monday', duration: 449, artist: { name: 'New Order' }, album: { title: 'Substance' }, ...extra });

test('ranking prefers the right length and puts other recordings lower', () => {
  const facts = { title: 'Blue Monday', artist: 'New Order', duration: 449 };
  const make = (title, duration, artist = 'New Order') => ({ title, duration, artist, album: '' });
  const order = rank(facts, [make('Blue Monday (Live)', 449), make('Blue Monday', 245), make('Blue Monday', 449, 'Orgy'), make('Blue Monday - 2011 Remaster', 448)]).map(r => r.record);
  assert.equal(order[0].title, 'Blue Monday - 2011 Remaster');
  assert.equal(order[1].artist, 'Orgy');
  assert.deepEqual([...variantsIn('Song (Radio Edit)')].sort(), ['edit', 'radio edit']);
  assert.equal(variantsIn('Live and Let Die').has('live'), true);
  assert.equal(variantsIn('In the Mix').size, 0);
  assert.equal(similarity('Déjà Vu', 'deja vu (feat. Someone)'), 1);
});
test('file names are tidied into a search', () => {
  assert.equal(defaultQuery({ title: '03 - Blue_Monday', artist: 'Unknown artist' }), 'Blue Monday');
  assert.equal(defaultQuery({ title: 'Blue Monday', artist: 'New Order' }), 'Blue Monday New Order');
});
test('Deezer alone is used when it finds enough', async () => {
  const { tags, calls } = finder({ 'api.deezer.com': () => json({ data: [deezerSong(1, { duration: 200 }), deezerSong(2), deezerSong(3, { duration: 300 })] }) });
  const found = await tags.search({ title: 'Blue Monday', artist: 'New Order', duration: 449 });
  assert.equal(found[0].id, '2'); assert.equal(found.length, 3); assert.equal(calls.length, 1);
  assert.equal(calls[0].url.searchParams.get('q'), 'Blue Monday New Order');
  assert.equal(calls[0].options.headers['User-Agent'], 'Timbre/test');
});
test('MusicBrainz fills in when Deezer finds little or fails, at one request a second', async () => {
  const recordings = [{ id: 'abc', title: 'Blue Monday', length: 449000, 'artist-credit': [{ name: 'New Order', joinphrase: ' & ' }, { name: 'Guest' }], releases: [{ title: 'Power', date: '1983-05-02' }] }];
  const { tags, calls, waits } = finder({ 'musicbrainz.org': () => json({ recordings }) });
  const track = { title: 'Blue "Monday"', artist: 'New Order', duration: 449 };
  const [match] = await tags.search(track);
  assert.deepEqual({ ...match, confidence: 0 }, { provider: 'musicbrainz', id: 'abc', title: 'Blue Monday', artist: 'New Order & Guest', album: 'Power', duration: 449, year: 1983, trackNumber: 0, confidence: 0 });
  assert.equal(calls[1].url.searchParams.get('query'), 'recording:"Blue  Monday " AND artist:"New Order"');
  await tags.search(track, 'something: else (typed)');
  assert.equal(calls[3].url.searchParams.get('query'), 'something  else  typed ');
  assert.equal(waits.length, 1); assert.ok(waits[0] > 500 && waits[0] <= 1000);
});
test('lookup problems are explained, and an empty answer is not an error', async () => {
  await assert.rejects(finder({}).tags.search({ title: 'x' }), /Cannot reach Deezer/);
  await assert.rejects(finder({ 'api.deezer.com': () => json({ error: { code: 4 } }) }).tags.search({ title: 'x' }), /Deezer is busy/);
  await assert.rejects(finder({ 'api.deezer.com': () => new Response('<html>') }).tags.search({ title: 'x' }), /unreadable/);
  assert.deepEqual(await finder({ 'api.deezer.com': () => json({ data: [] }), 'musicbrainz.org': () => json({}, 503) }).tags.search({ title: 'x' }).catch(e => e.message), 'MusicBrainz is busy. Try again in a moment.');
  assert.deepEqual(await finder({ 'api.deezer.com': () => json({ data: [] }), 'musicbrainz.org': () => json({ recordings: [] }) }).tags.search({ title: 'x' }), []);
});
test('a chosen Deezer match brings its year, position and artists', async () => {
  const { tags } = finder({ 'api.deezer.com': url => { assert.equal(url.pathname, '/track/2'); return json(deezerSong(2, { track_position: 7, disk_number: 2, isrc: 'GBAAP8300001', contributors: [{ name: 'New Order' }, { name: 'Guest' }], album: { title: 'Substance', release_date: '1987-08-17' } })); } });
  assert.deepEqual(await tags.details('2'), { title: 'Blue Monday', artist: 'New Order, Guest', album: 'Substance', year: 1987, trackNumber: 7, discNumber: 2, albumArtist: 'New Order', isrc: 'GBAAP8300001' });
  await assert.rejects(tags.details('../user/1'), /Invalid match/);
});
test('typed values are cleaned and a title is required', () => {
  assert.deepEqual(cleanTags({ title: ' A\nB ', artist: null, year: '20x', trackNumber: '7' }), { title: 'A B', artist: '', album: '', year: 0, trackNumber: 7 });
  assert.throws(() => cleanTags({ title: ' ' }), /Enter a title/);
  assert.equal(canTag('/x/Song.FLAC'), true); assert.equal(canTag('/x/song.aac'), false);
});

const ffmpeg = spawnSync('ffmpeg', ['-version']).status === 0;
const run = (...args) => execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args]);
const sound = file => execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-i', file, '-map', '0:a', '-c', 'copy', '-f', 'md5', '-']).toString();
const read = file => {
  const data = JSON.parse(execFileSync('ffprobe', ['-v', 'error', '-show_format', '-show_streams', '-of', 'json', file]));
  const all = Object.assign({}, ...data.streams.map(s => s.tags), data.format.tags);
  return { streams: data.streams.length, tags: Object.fromEntries(Object.entries(all).map(([k, v]) => [k.toLowerCase(), v])) };
};
const codecs = { mp3: 'libmp3lame', flac: 'flac', m4a: 'aac', ogg: 'libvorbis', opus: 'libopus', wav: 'pcm_s16le', webm: 'libopus' };
async function folder(t) { const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'timbre-tags-')); t.after(() => fs.rm(dir, { recursive: true, force: true })); return dir; }
const tone = (file, codec, ...extra) => run('-f', 'lavfi', '-i', 'sine=frequency=440:duration=1', '-c:a', codec, ...extra, file);

test('tags are written to every supported format without touching the audio', { skip: !ffmpeg && 'FFmpeg is not installed' }, async t => {
  const dir = await folder(t);
  for (const [extension, codec] of Object.entries(codecs)) await t.test(extension, async () => {
    const file = path.join(dir, `song.${extension}`); tone(file, codec, '-metadata', 'title=Old', '-metadata', 'artist=Someone', '-metadata', 'genre=Pop'); await fs.chmod(file, 0o640);
    const before = sound(file);
    const saved = await writeTags(file, { title: 'Café del Mar ☀', artist: 'Énergie', album: 'Álbum', year: '1999', trackNumber: '7', albumArtist: 'Various', discNumber: 2 });
    const { tags } = read(file), info = await fs.stat(file);
    assert.equal(tags.title, 'Café del Mar ☀'); assert.equal(tags.artist, 'Énergie'); assert.equal(tags.album, 'Álbum');
    assert.match(tags.date || tags.year, /^1999/); assert.equal(parseInt(tags.track), 7);
    assert.equal(tags.genre, 'Pop'); assert.equal(sound(file), before);
    assert.equal(saved.size, info.size); assert.equal(info.mode & 0o777, 0o640);
    await writeTags(file, { title: 'Only a title' });
    const cleared = read(file).tags; assert.equal(cleared.title, 'Only a title'); assert.ok(!cleared.artist); assert.ok(!cleared.album);
    assert.equal(sound(file), before);
  });
  assert.deepEqual((await fs.readdir(dir)).filter(name => name.startsWith('.')), []);
});
test('covers and untouched fields survive', { skip: !ffmpeg && 'FFmpeg is not installed' }, async t => {
  const dir = await folder(t), cover = path.join(dir, 'c.jpg'); run('-f', 'lavfi', '-i', 'color=red:s=64x64', '-frames:v', '1', cover);
  for (const [extension, codec] of [['mp3', 'libmp3lame'], ['flac', 'flac'], ['m4a', 'aac']]) {
    const file = path.join(dir, `s.${extension}`);
    run('-f', 'lavfi', '-i', 'sine=duration=1', '-i', cover, '-map', '0', '-map', '1', '-c:a', codec, '-c:v', 'copy', '-disposition:v', 'attached_pic', '-metadata', 'title=Old', '-metadata', 'date=1999-05-04', file);
    await writeTags(file, { title: 'New', year: 1999 });
    const after = read(file); assert.equal(after.streams, 2, extension); assert.equal(after.tags.title, 'New'); assert.equal(after.tags.date, '1999-05-04', extension);
  }
});
test('a file that cannot be tagged is left exactly as it was', async t => {
  const dir = await folder(t), broken = path.join(dir, 'broken.flac'), aac = path.join(dir, 'song.aac');
  await fs.writeFile(broken, 'not audio'); await fs.writeFile(aac, 'x');
  await assert.rejects(writeTags(broken, { title: 'x' }), /left unchanged/);
  await assert.rejects(writeTags(aac, { title: 'x' }), /AAC files cannot store tags/);
  await assert.rejects(writeTags(path.join(dir, 'gone.mp3'), { title: 'x' }), /moved or deleted/);
  assert.equal(await fs.readFile(broken, 'utf8'), 'not audio');
  assert.deepEqual((await fs.readdir(dir)).sort(), ['broken.flac', 'song.aac']);
});
test('a linked song is changed in place and two changes cannot overlap', { skip: !ffmpeg && 'FFmpeg is not installed' }, async t => {
  const dir = await folder(t), file = path.join(dir, 'real.mp3'), link = path.join(dir, 'link.mp3');
  tone(file, 'libmp3lame'); await fs.symlink(file, link);
  const results = await Promise.allSettled([writeTags(link, { title: 'One' }), writeTags(file, { title: 'Two' })]);
  assert.deepEqual(results.map(r => r.status).sort(), ['fulfilled', 'rejected']);
  assert.match(results.find(r => r.reason).reason.message, /already being changed/);
  assert.equal((await fs.lstat(link)).isSymbolicLink(), true);
  assert.match(read(file).tags.title, /One|Two/);
});
