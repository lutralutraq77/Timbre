const test = require('node:test');
const assert = require('node:assert/strict');
const { Sources, soundcloudError } = require('../src/sources.cjs');
const make = (answer, ytdlp) => { const urls = []; return { urls, sources: new Sources(async url => { urls.push(new URL(url)); return new Response(JSON.stringify(answer(new URL(url)))); }, ytdlp) }; };
const item = { metadata: { title: 'Live at Home', creator: ['Band', 'Guest'], date: '1977-05-08' }, files: [
  { name: 'd1t10.flac', format: 'Flac', source: 'original', title: 'Ten', track: '10', length: '61.5', size: '900' }, { name: 'd1t02.flac', format: '24bit Flac', source: 'original', title: 'Two', length: '04:41', size: '800' },
  { name: 'd1t02.mp3', format: 'VBR MP3', source: 'derivative', original: 'd1t02.flac', size: '100' }, { name: 'only #1.mp3', format: 'VBR MP3', source: 'original' }, { name: 'x.m4a', format: 'Apple Lossless Audio' }, { name: 'secret.mp3', format: 'VBR MP3', private: 'true' }, { name: 'cover.jpg', format: 'JPEG' }] };

test('Archive searches are limited to audio and cannot inject search commands', async () => {
  const { sources, urls } = make(() => ({ response: { docs: [{ identifier: 'gd77', title: 'Show', creator: ['A', 'B'], year: 1977 }, { identifier: '../bad' }] } }));
  assert.deepEqual(await sources.search('archive', 'live: at'), [{ provider: 'archive', id: 'gd77', title: 'Show', artist: 'A, B', year: 1977, album: true }]);
  assert.equal(urls[0].searchParams.get('q'), 'live\\: at AND mediatype:(audio)');
});
test('an Archive item lists each song once in its best format', async () => {
  const { sources } = make(() => item), found = await sources.songs('gd77');
  assert.deepEqual(found.songs.map(s => [s.title, s.extension, s.duration]), [['Two', 'flac', 281], ['Ten', 'flac', 62], ['only #1', 'mp3', 0]]);
  assert.equal(found.year, 1977); await assert.rejects(sources.songs('../x'), /not an Internet Archive item/);
});
test('downloads are looked up again instead of trusting the window', async () => {
  const { sources } = make(() => item), { folder, songs } = await sources.downloads('archive', 'gd77', ['only #1.mp3', 'secret.mp3', '../../etc/passwd']);
  assert.equal(folder, 'Band, Guest - Live at Home'); assert.equal(songs.length, 1); assert.equal(songs[0].entry.url, 'https://archive.org/download/gd77/only%20%231.mp3'); assert.equal(songs[0].album, 'Live at Home');
  await assert.rejects(sources.downloads('archive', 'gd77', ['nope']), /at least one/);
});
test('SoundCloud only saves songs the artist offers', async () => {
  const calls = [], { sources } = make(() => ({}), async args => { calls.push(args); if (args.includes('--flat-playlist')) return { entries: [{ url: 'https://api.soundcloud.com/tracks/1', title: 'T', uploader: 'U', duration: 12.4 }, { url: 'https://evil.test/1' }] };
    if (args.at(-1).endsWith('/2')) throw Object.assign(new Error('x'), { detail: 'ERROR: Requested format is not available' }); return { url: 'https://cdn.test/a', ext: 'wav', title: 'T', uploader: 'U' }; });
  assert.deepEqual(await sources.search('soundcloud', 'q'), [{ provider: 'soundcloud', id: 'https://api.soundcloud.com/tracks/1', title: 'T', artist: 'U', duration: 12 }]);
  const { songs } = await sources.downloads('soundcloud', 'https://api.soundcloud.com/tracks/1'); assert.equal(songs[0].entry.extension, 'wav'); assert.ok(calls[1].includes('download'));
  await assert.rejects(sources.downloads('soundcloud', 'https://api.soundcloud.com/tracks/2'), /does not offer/); await assert.rejects(sources.downloads('soundcloud', 'https://evil.test/1'), /not a SoundCloud/);
  assert.match(soundcloudError('timed out'), /Cannot reach/);
});
