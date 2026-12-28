// Writes what today's app makes of the answers in ./answers, for the test in src/music.rs.
// The answers are YouTube Music's own form with made-up names. Run: node rust/core/tests/today.cjs
const fs = require('fs'), path = require('path');
const { parseSongs, parseSuggestions, parseCollections, parseArtistPage, parseAlbumPage } = require('../../../src/search.cjs');
const { parseRadio } = require('../../../android/desktop/related.cjs');
const folder = path.join(__dirname, 'answers');
const read = name => JSON.parse(fs.readFileSync(path.join(folder, name + '.json')));
const { artistId, ...artist } = parseArtistPage(read('artist'), 'UC0123456789012345678901');
const { songs, ...album } = parseAlbumPage(read('album'), 'MPREb_abcdefghijk');
const search = read('search');
fs.writeFileSync(path.join(folder, 'expected.json'), JSON.stringify({
  search: { songs: parseSongs(search), ...parseCollections(search) }, suggest: parseSuggestions(read('suggest')).terms,
  artist, album: { album, songs }, radio: parseRadio(read('next')).map(song => song.id),
}, null, 1) + '\n');
