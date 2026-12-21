/* Finds song details online and writes them into audio files. GPL-3.0-only. */
const fsp = require('node:fs/promises');
const path = require('node:path');
const { execFile } = require('node:child_process');
const { promisify } = require('node:util');
const { randomUUID } = require('node:crypto');
const { rank } = require('./tag-matching.cjs');
const exec = promisify(execFile);

const TAGLIB = new Set(['.mp3', '.flac', '.m4a', '.m4b', '.ogg', '.opus', '.wav']);
const DEEZER = 'https://api.deezer.com', MUSICBRAINZ = 'https://musicbrainz.org/ws/2';
const canTag = file => TAGLIB.has(path.extname(file).toLowerCase()) || path.extname(file).toLowerCase() === '.webm';
const text = (value, limit = 500) => String(value ?? '').replace(/[\x00-\x1f]/g, ' ').trim().slice(0, limit);
const whole = (value, max) => { const n = Math.trunc(Number(value)); return n > 0 && n <= max ? n : 0; };
const yearOf = value => whole(String(value || '').slice(0, 4), 9999);

function cleanTags(values) {
  const tags = { title: text(values?.title), artist: text(values?.artist), album: text(values?.album), year: whole(values?.year, 9999), trackNumber: whole(values?.trackNumber, 999) };
  if (!tags.title) throw new Error('Enter a title.');
  // Only present when a match supplied them; otherwise the file keeps its own.
  for (const [key, value] of Object.entries({ albumArtist: text(values.albumArtist), discNumber: whole(values.discNumber, 99), isrc: text(values.isrc, 20) })) if (value) tags[key] = value;
  return tags;
}
function writeTaglib(file, tags) {
  const { File, TagTypes } = require('node-taglib-sharp');
  const audio = File.createFromPath(file);
  try {
    const tag = audio.tag;
    // Unchanged fields stay as they are, so several artists or a full date survive.
    if ((tag.title || '') !== tags.title) tag.title = tags.title;
    if ((tag.performers || []).join(', ') !== tags.artist) tag.performers = tags.artist ? [tags.artist] : [];
    if ((tag.album || '') !== tags.album) tag.album = tags.album || undefined;
    if ((tag.year || 0) !== tags.year) tag.year = tags.year;
    if ((tag.track || 0) !== tags.trackNumber) tag.track = tags.trackNumber;
    if (tags.albumArtist) tag.albumArtists = [tags.albumArtist];
    if (tags.discNumber) tag.disc = tags.discNumber;
    if (tags.isrc) tag.isrc = tags.isrc;
    // The library keeps a WAV file's album artist in the field that players read as its artist.
    const info = path.extname(file) === '.wav' && audio.getTag(TagTypes.RiffInfo, true);
    if (info) info.albumArtists = tags.artist ? [tags.artist] : [];
    audio.save();
  } finally { audio.dispose(); }
  const check = File.createFromPath(file);
  try { if (check.tag.title !== tags.title) throw new Error('The tags could not be verified.'); } finally { check.dispose(); }
}
// The tag library cannot write WebM, so FFmpeg copies the audio beside new tags.
async function writeWebm(source, output, tags) {
  const fields = { title: tags.title, artist: tags.artist, album: tags.album, date: tags.year || '', track: tags.trackNumber || '',
    ...(tags.albumArtist ? { album_artist: tags.albumArtist } : {}), ...(tags.discNumber ? { disc: tags.discNumber } : {}), ...(tags.isrc ? { ISRC: tags.isrc } : {}) };
  try {
    await exec('/usr/bin/ffmpeg', ['-hide_banner', '-loglevel', 'error', '-n', '-i', source, '-map', '0', '-c', 'copy', ...Object.entries(fields).flatMap(([k, v]) => ['-metadata', `${k}=${v}`]), '-f', 'webm', output], { timeout: 120000 });
  } catch (error) { throw new Error(error.code === 'ENOENT' ? 'Install FFmpeg to write tags to WebM files.' : 'The tags could not be written to this WebM file.'); }
}
const writing = new Set();
// A tagged copy replaces the original in one step, so an interruption cannot damage it.
async function writeTags(file, values) {
  const tags = cleanTags(values);
  if (!canTag(file)) throw new Error(`${path.extname(file).slice(1).toUpperCase() || 'This'} files cannot store tags.`);
  const target = await fsp.realpath(file).catch(() => { throw new Error('This local file was moved or deleted. Import it again.'); });
  if (writing.has(target)) throw new Error('This file is already being changed.');
  writing.add(target);
  const extension = path.extname(target).toLowerCase(), staged = path.join(path.dirname(target), `.timbre-tag-${randomUUID()}${extension}`);
  try {
    const before = await fsp.stat(target);
    if (extension === '.webm') { await writeWebm(target, staged, tags); await fsp.chmod(staged, before.mode); }
    else {
      await fsp.copyFile(target, staged);
      try { writeTaglib(staged, tags); } catch { throw new Error('The tags could not be written. The file was left unchanged.'); }
    }
    const handle = await fsp.open(staged, 'r+');
    try { await handle.sync(); } finally { await handle.close(); }
    const now = await fsp.stat(target);
    if (now.size !== before.size || now.mtimeMs !== before.mtimeMs) throw new Error('The file changed while its tags were being written. Try again.');
    await fsp.rename(staged, target);
    return { ...tags, size: (await fsp.stat(target)).size };
  } catch (error) {
    if (['EACCES', 'EPERM', 'EROFS'].includes(error.code)) throw new Error('Timbre does not have permission to change this file.');
    if (error.code === 'ENOSPC') throw new Error('There is not enough free space to write the tags safely.');
    throw error;
  } finally { writing.delete(target); await fsp.rm(staged, { force: true }).catch(() => {}); }
}

function defaultQuery(track) {
  const title = text(track.title).replace(/^\d{1,3}\s*[-._]\s*/, '').replace(/_/g, ' ');
  return [title, track.artist === 'Unknown artist' ? '' : text(track.artist, 300)].filter(Boolean).join(' ');
}
class TagFinder {
  constructor(fetch, { agent = 'Timbre', timeout = 10000, delay = ms => new Promise(resolve => setTimeout(resolve, ms)) } = {}) {
    Object.assign(this, { fetch, agent, timeout, delay }); this.nextMusicBrainz = 0;
  }
  async json(url, service) {
    let response;
    try { response = await this.fetch(url, { headers: { Accept: 'application/json', 'User-Agent': this.agent }, signal: AbortSignal.timeout(this.timeout) }); }
    catch { throw new Error(`Cannot reach ${service}.`); }
    if (!response.ok) { await response.body?.cancel(); throw new Error([429, 503].includes(response.status) ? `${service} is busy. Try again in a moment.` : `${service} returned an error.`); }
    let data; try { data = await response.json(); } catch { throw new Error(`${service} returned an unreadable answer.`); }
    if (data?.error) throw new Error(data.error.code === 4 ? `${service} is busy. Try again in a moment.` : `${service} could not find that.`);
    return data;
  }
  async deezer(query) {
    const data = await this.json(`${DEEZER}/search?${new URLSearchParams({ q: query, limit: '15' })}`, 'Deezer');
    return (Array.isArray(data?.data) ? data.data : []).filter(item => item?.id && item.title).map(item => ({ provider: 'deezer', id: String(item.id),
      title: text(item.title), artist: text(item.artist?.name, 300), album: text(item.album?.title), duration: Number(item.duration) || 0, year: 0, trackNumber: 0 }));
  }
  async musicbrainz(facts) {
    const quote = value => `"${value.replace(/["\\]/g, ' ')}"`;
    const query = facts.query ? facts.query.replace(/[^\p{L}\p{N}\s]/gu, ' ') : [`recording:${quote(facts.title)}`, facts.artist ? `artist:${quote(facts.artist)}` : ''].filter(Boolean).join(' AND ');
    // MusicBrainz allows one request a second.
    const wait = this.nextMusicBrainz - Date.now(); this.nextMusicBrainz = Math.max(Date.now(), this.nextMusicBrainz) + 1000;
    if (wait > 0) await this.delay(wait);
    const data = await this.json(`${MUSICBRAINZ}/recording?${new URLSearchParams({ query, fmt: 'json', limit: '10' })}`, 'MusicBrainz');
    return (Array.isArray(data?.recordings) ? data.recordings : []).filter(item => item?.id && item.title).map(item => {
      const release = item.releases?.[0] || {}, artist = (item['artist-credit'] || []).map(c => (c?.name || '') + (c?.joinphrase || '')).join('');
      return { provider: 'musicbrainz', id: String(item.id), title: text(item.title), artist: text(artist, 300), album: text(release.title), duration: Math.round((Number(item.length) || 0) / 1000), year: yearOf(release.date), trackNumber: 0 };
    });
  }
  async search(track, typed) {
    const usual = defaultQuery(track), query = text(typed, 200) || usual;
    if (!query) throw new Error('Enter a song or artist to look up.');
    const artist = track.artist === 'Unknown artist' ? '' : text(track.artist, 300);
    const facts = { duration: Number(track.duration) || 0, ...(query === usual ? { title: usual.slice(0, usual.length - (artist ? artist.length + 1 : 0)), artist, album: text(track.album) } : { query }) };
    const problems = []; let records = [];
    try { records = await this.deezer(query); } catch (error) { problems.push(error); }
    if (records.length < 3) try { records.push(...await this.musicbrainz(facts)); } catch (error) { problems.push(error); }
    if (!records.length && problems.length) throw problems[0];
    return rank(facts, records).slice(0, 12).map(({ record, confidence }) => ({ ...record, confidence: Math.round(confidence * 100) / 100 }));
  }
  // Deezer's search leaves out the year and track number; its song page has them.
  async details(id) {
    if (!/^\d{1,20}$/.test(id)) throw new Error('Invalid match.');
    const data = await this.json(`${DEEZER}/track/${id}`, 'Deezer');
    const names = (Array.isArray(data.contributors) ? data.contributors : []).map(c => text(c?.name, 100)).filter(Boolean);
    return { title: text(data.title), artist: (names.length ? names : [text(data.artist?.name)]).join(', '), album: text(data.album?.title), year: yearOf(data.album?.release_date) || yearOf(data.release_date),
      trackNumber: whole(data.track_position, 999), discNumber: whole(data.disk_number, 99), albumArtist: text(data.album?.artist?.name || data.artist?.name), isrc: text(data.isrc, 20) };
  }
}
module.exports = { TagFinder, canTag, cleanTags, defaultQuery, writeTags };
