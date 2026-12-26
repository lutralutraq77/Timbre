/* Repairs copies of songs and checks files for damage.
   Filter chains and rules are ported from Audical's audio.py. GPL-3.0-only. */
const fsp = require('node:fs/promises');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { createHash, randomUUID } = require('node:crypto');
const { pipeline } = require('node:stream/promises');
const { safeName } = require('./library-tools.cjs');

const REPAIRS = {
  declick: { suffix: 'restored', chain: 'adeclick,adeclip' },
  denoise: { suffix: 'restored', chain: 'adeclick,adeclip,afftdn=nr=12:nf=-40' },
  vinyl: { suffix: 'restored', chain: "firequalizer=gain='if(lt(f,30),-60,0)',adeclick,adeclip,afftdn=nr=16:nf=-35:nt=v" },
  strong: { suffix: 'restored', chain: 'adeclick,adeclip,afftdn=nr=20:nf=-30' },
  enhance: { suffix: 'enhanced', chain: null }
};
const FORMATS = { FLAC: { ext: 'flac', args: ['-c:a', 'flac', '-compression_level', '5'] }, 'MP3 320': { ext: 'mp3', args: ['-c:a', 'libmp3lame', '-b:a', '320k'] } };
// Rebuilt peaks can pass full scale, so every repair ends in a limiter.
const LIMITER = 'alimiter=level=disabled:limit=0.891';
// Prints how far the audio is. FFmpeg 7 and 8 leave the time out of -progress when a song has a cover.
const POSITION = 'ametadata=mode=add:key=timbre:value=1,ametadata=mode=print:key=timbre:file=-:direct=1';
const PROBES = [11000, 13000, 14000, 15000, 16000, 17000, 18000];

function ffmpeg(args, { signal, onLine, onData, stall = 180000 } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn('/usr/bin/ffmpeg', ['-hide_banner', '-nostdin', ...args], { stdio: ['ignore', 'pipe', 'pipe'], signal });
    let errors = '', line = '', timer; const alive = () => { clearTimeout(timer); timer = setTimeout(() => child.kill('SIGKILL'), stall); }; alive();
    child.stdout.on('data', data => { alive(); if (onData) onData(data); else if (onLine) { const lines = (line + data).split('\n'); line = lines.pop(); lines.forEach(onLine); } });
    child.stderr.on('data', data => { alive(); errors = (errors + data).slice(-20000); });
    child.on('error', error => { clearTimeout(timer); reject(error.code === 'ENOENT' ? new Error('Install FFmpeg to use this.') : error); });
    child.on('close', code => { clearTimeout(timer); resolve({ code, errors }); });
  });
}
async function loudness(file, start, above, signal) {
  const filter = (above ? `firequalizer=gain='if(lt(f,${above}),-90,0)',` : '') + 'astats=measure_perchannel=none';
  const { errors } = await ffmpeg(['-loglevel', 'info', ...(start ? ['-ss', String(start)] : []), '-t', '30', '-i', file, '-map', '0:a:0', '-af', filter, '-f', 'null', '-'], { signal });
  const match = /RMS level dB:\s*(-?[\d.]+|-?inf)/.exec(errors);
  if (!match) throw new Error('This file could not be measured.');
  return match[1].includes('inf') ? -120 : Number(match[1]);
}
// A lossy encoder cuts high sound off in one steep step; natural music fades out.
async function findCutoff(file, duration, signal) {
  const start = duration > 90 ? Math.floor(duration / 3) : 0, whole = await loudness(file, start, 0, signal);
  if (whole < -60) return null;
  let previous = null;
  for (const [i, probe] of PROBES.entries()) {
    const level = await loudness(file, start, probe, signal);
    if (previous !== null && previous - level >= 15 && level <= whole - 50) return PROBES[i];
    previous = level;
  }
  return null;
}
async function freeName(directory, name, extension) {
  for (let n = 1; ; n++) { const file = path.join(directory, `${name}${n > 1 ? ` ${n}` : ''}.${extension}`); if (!await fsp.lstat(file).catch(() => null)) return file; }
}
// Writes a repaired copy beside the song. The song itself is only read.
async function repair(file, kind, format, { duration = 0, signal, progress = () => {} } = {}) {
  const spec = Object.hasOwn(REPAIRS, kind) && REPAIRS[kind], output = Object.hasOwn(FORMATS, format) && FORMATS[format];
  if (!spec || !output) throw new Error('Choose a repair and a format.');
  let chain = spec.chain;
  if (!chain) {
    const cutoff = await findCutoff(file, duration, signal);
    if (!cutoff) throw new Error('This song already has its full treble, so there is nothing to add.');
    chain = `aexciter=amount=1:drive=8.5:blend=0:freq=${Math.max(4000, Math.trunc(cutoff * 0.55))}:ceil=${Math.min(20000, Math.trunc(cutoff * 1.3))}`;
  }
  const directory = path.dirname(file), stem = `${safeName(path.basename(file, path.extname(file)))} (${spec.suffix})`, staged = path.join(directory, `.timbre-repair-${randomUUID()}.${output.ext}`);
  // Lossy audio holds nothing below 16 bits; storing more only wastes space.
  const depth = output.ext === 'flac' ? ['-sample_fmt', /\.(flac|wav)$/i.test(file) ? 's32' : 's16'] : [];
  try {
    const { code, errors } = await ffmpeg(['-loglevel', 'error', '-y', '-filter_threads', '1', '-i', file, '-map', '0:a:0', '-map', '0:v:0?', '-c:v', 'copy', '-disposition:v', 'attached_pic', '-af', `${chain},${LIMITER},${POSITION}`, ...depth, ...output.args, staged],
      { signal, onLine: line => { const time = /pts_time:(\d+(?:\.\d+)?)/.exec(line); if (time && duration) progress(Math.min(0.99, time[1] / duration)); } });
    signal?.throwIfAborted();
    if (code !== 0 || !(await fsp.stat(staged).catch(() => null))?.size) { console.warn('Repair failed:', errors.slice(-500)); throw new Error('This song could not be repaired.'); }
    const target = await freeName(directory, stem, output.ext);
    await fsp.rename(staged, target); return target;
  } catch (error) {
    if (['EACCES', 'EPERM', 'EROFS'].includes(error.code)) throw new Error('Timbre does not have permission to save beside this song.');
    throw error;
  } finally { await fsp.rm(staged, { force: true }).catch(() => {}); }
}

async function storedFlac(file) {
  const handle = await fsp.open(file); try {
    const head = Buffer.alloc(10); await handle.read(head, 0, 10, 0);
    // FLAC files can begin with an ID3 tag.
    const skip = head.toString('latin1', 0, 3) === 'ID3' ? 10 + ((head[6] & 127) << 21 | (head[7] & 127) << 14 | (head[8] & 127) << 7 | head[9] & 127) : 0;
    const info = Buffer.alloc(42); await handle.read(info, 0, 42, skip);
    if (info.toString('latin1', 0, 4) !== 'fLaC') return null;
    const sum = info.subarray(26, 42).toString('hex');
    return { bits: ((info[20] & 1) << 4 | info[21] >> 4) + 1, sum: /^0+$/.test(sum) ? '' : sum };
  } finally { await handle.close(); }
}
async function hashFile(file, signal) { const hash = createHash('sha256'); await pipeline(fs.createReadStream(file), hash, { signal }); return hash.digest('hex'); }
// Returns null for a sound file, or one sentence about what is wrong.
async function checkFile(file, { duration = 0, signal } = {}) {
  const stat = await fsp.stat(file).catch(() => null);
  if (!stat) return 'The file is missing.';
  if (!stat.size) return 'The file is empty.';
  if (/\.flac$/i.test(file)) {
    const stored = await storedFlac(file);
    if (!stored) return 'This is not a FLAC file.';
    const raw = { 8: ['s8', 'pcm_s8'], 16: ['s16le', 'pcm_s16le'], 24: ['s24le', 'pcm_s24le'], 32: ['s32le', 'pcm_s32le'] }[stored.bits];
    if (stored.sum && raw) {
      const hash = createHash('md5'), { code } = await ffmpeg(['-loglevel', 'error', '-i', file, '-map', '0:a:0', '-c:a', raw[1], '-f', raw[0], '-'], { signal, onData: data => hash.update(data) });
      signal?.throwIfAborted();
      return code === 0 && hash.digest('hex') === stored.sum ? null : 'The audio does not match the checksum saved in the file.';
    }
  }
  let end = 0;
  const { code } = await ffmpeg(['-loglevel', 'error', '-i', file, '-map', '0:a:0', '-f', 'null', '-progress', 'pipe:1', '-'], { signal, onLine: line => { const time = /^out_time_us=(\d+)/.exec(line); if (time) end = time[1] / 1e6; } });
  signal?.throwIfAborted();
  if (code !== 0) return 'The audio cannot be decoded.';
  // Stray decoder warnings are normal in lossy files; missing sound is not.
  return duration > 0 && end < duration - Math.max(3, duration * 0.02) ? `Only ${Math.floor(end / 60)}:${String(Math.floor(end % 60)).padStart(2, '0')} of the audio can be played.` : null;
}
// `history` remembers contents, so a file whose bytes changed on their own is noticed.
async function checkFiles(files, history, { signal, progress = () => {} } = {}) {
  const problems = [], waiting = [...files]; let done = 0;
  await Promise.all([0, 1].map(async () => {
    for (let next; (next = waiting.shift());) {
      signal?.throwIfAborted();
      try {
        let problem = await checkFile(next.file, { duration: next.duration, signal });
        const stat = await fsp.stat(next.file).catch(() => null);
        if (stat) {
          const key = `${stat.size}:${Math.trunc(stat.mtimeMs)}`, sum = await hashFile(next.file, signal), before = history[next.file];
          if (!problem && before?.key === key && before.sum !== sum) problem = 'The contents changed although nothing saved the file. The disk may be failing.';
          else if (!problem) history[next.file] = { key, sum };
        }
        if (problem) problems.push({ id: next.id, problem });
      } catch (error) { signal?.throwIfAborted(); problems.push({ id: next.id, problem: ['EACCES', 'EPERM'].includes(error.code) ? 'Timbre is not allowed to read this file.' : 'The file could not be checked.' }); }
      progress(++done, files.length);
    }
  }));
  return problems;
}
module.exports = { REPAIRS, FORMATS, repair, findCutoff, checkFile, checkFiles, freeName };
