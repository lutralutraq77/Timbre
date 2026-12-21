/* Remembers music folders and finds what changed in them. GPL-3.0-only. */
const fsp = require('node:fs/promises');
const path = require('node:path');
const LIMIT = 10000;
const audio = /\.(mp3|m4a|flac|ogg|opus|wav|aac|webm|m4b)$/i;
const inside = (folder, file) => file.startsWith(folder.endsWith('/') ? folder : folder + '/');
const signatureOf = stat => `${stat.size}:${Math.trunc(stat.mtimeMs)}`;

// `problems` lists directories that could not be read: files in them are not gone.
async function walk(directory, { signal, limit = LIMIT, result = [], problems = [] } = {}) {
  signal?.throwIfAborted();
  let entries;
  try { entries = await fsp.readdir(directory, { withFileTypes: true }); }
  catch { problems.push(directory); return { files: result, problems }; }
  for (const entry of entries.sort((a, b) => a.name < b.name ? -1 : 1)) {
    if (result.length >= limit) { problems.push(directory); break; }
    if (entry.isSymbolicLink() || entry.name.startsWith('.')) continue;
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) await walk(file, { signal, limit, result, problems });
    else if (audio.test(file)) result.push(file);
  }
  return { files: result, problems };
}
class Folders {
  constructor(file) { this.file = file; this.folders = []; this.signatures = new Map(); this.ignored = new Set(); this.writes = Promise.resolve(); }
  async init() {
    try {
      const data = JSON.parse(await fsp.readFile(this.file, 'utf8'));
      this.folders = (Array.isArray(data.folders) ? data.folders : []).filter(f => typeof f?.path === 'string' && path.isAbsolute(f.path)).map(f => ({ path: f.path, book: f.book === true }));
      this.signatures = new Map(Object.entries(data.signatures || {}).filter(([, v]) => typeof v === 'string'));
      this.ignored = new Set((Array.isArray(data.ignored) ? data.ignored : []).filter(f => typeof f === 'string'));
    } catch {}
  }
  save() {
    const data = JSON.stringify({ folders: this.folders, signatures: Object.fromEntries(this.signatures), ignored: [...this.ignored] });
    this.writes = this.writes.catch(() => {}).then(async () => { await fsp.writeFile(this.file + '.tmp', data, { mode: 0o600 }); await fsp.rename(this.file + '.tmp', this.file); });
    return this.writes;
  }
  async add(folder, book = false) {
    folder = path.resolve(folder);
    // A folder already covered by a parent of the same kind needs no entry of its own.
    if (!this.folders.some(f => f.book === book && (f.path === folder || inside(f.path, folder))))
      this.folders = [...this.folders.filter(f => f.path !== folder && !(f.book === book && inside(folder, f.path))), { path: folder, book }];
    for (const file of this.ignored) if (inside(folder, file)) this.ignored.delete(file);
    await this.save();
  }
  async remove(folder) { this.folders = this.folders.filter(f => f.path !== folder); await this.save(); }
  async ignore(files) { for (const file of files) { this.ignored.add(file); this.signatures.delete(file); } await this.save(); }
  async remember(files) {
    for (const file of files) { const stat = await fsp.stat(file).catch(() => null); if (stat) this.signatures.set(file, signatureOf(stat)); this.ignored.delete(file); }
    await this.save();
  }
  folderOf(file) { return this.folders.filter(f => inside(f.path, file)).sort((a, b) => b.path.length - a.path.length)[0]; }
  // `library` holds the files Timbre knows. Nothing is changed here, only reported.
  async scan(library, { signal, limit = LIMIT } = {}) {
    const known = new Set(library), found = new Set(), unavailable = [], problems = [];
    for (const folder of this.folders) {
      const seen = await walk(folder.path, { signal, limit });
      // An unplugged drive often leaves an empty folder behind.
      const away = seen.problems.includes(folder.path) && !seen.files.length || (!seen.files.length && library.some(f => inside(folder.path, f)));
      if (away) { unavailable.push(folder.path); problems.push(folder.path); } else problems.push(...seen.problems);
      for (const file of seen.files) found.add(file);
    }
    const fresh = [], changed = [], missing = [], states = new Map();
    for (const file of new Set([...known, ...found])) {
      signal?.throwIfAborted();
      const stat = await fsp.stat(file).catch(error => error.code === 'ENOENT' || error.code === 'ENOTDIR' ? null : undefined);
      if (stat) states.set(file, signatureOf(stat));
      if (known.has(file)) {
        if (stat === null && !problems.some(p => inside(p, file)) && (this.folderOf(file) || await fsp.stat(path.dirname(file)).then(() => true, () => false))) missing.push(file);
        else if (stat && this.signatures.has(file) && this.signatures.get(file) !== states.get(file)) changed.push(file);
      } else if (stat?.size && !this.ignored.has(file)) fresh.push(file);
    }
    // Moving or renaming keeps the size and date, so one exact pair is the same file.
    const moved = [], tally = files => { const count = new Map(); for (const [file, s] of files) { const key = path.extname(file).toLowerCase() + s; count.set(key, [...(count.get(key) || []), file]); } return count; };
    const gone = tally(missing.filter(f => this.signatures.has(f)).map(f => [f, this.signatures.get(f)])), arrived = tally(fresh.map(f => [f, states.get(f)]));
    for (const [signature, [from, ...more]] of gone) {
      const to = arrived.get(signature); if (more.length || to?.length !== 1) continue;
      moved.push({ from, to: to[0] }); missing.splice(missing.indexOf(from), 1); fresh.splice(fresh.indexOf(to[0]), 1);
    }
    return { fresh, changed, missing, moved, unavailable, states };
  }
}
module.exports = { Folders, walk, inside, LIMIT };
