const { app, BrowserWindow, ipcMain, protocol, net, dialog, session, Menu } = require('electron');
const fs = require('node:fs');
const fsp = require('node:fs/promises');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { Readable } = require('node:stream');
const { randomUUID, createHash } = require('node:crypto');
const { execFile } = require('node:child_process');
const { promisify } = require('node:util');
const { Backend, VIDEO_ID } = require('./backend.cjs');
const { AudioCache } = require('./audio-cache.cjs');
const { MusicSearch } = require('./search.cjs');
const { downloadTo } = require('./download.cjs');
const root = path.resolve(__dirname, '..');
const smoke = process.argv.includes('--smoke-test');
app.setName('Musical');
if (smoke) app.setPath('userData', path.join(root, 'test-output/profile'));
if (!app.requestSingleInstanceLock()) app.exit(0);
app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.show(); win.focus(); } });
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');
protocol.registerSchemesAsPrivileged([{ scheme: 'musical', privileges: {
  standard: true, secure: true, supportFetchAPI: true, stream: true, corsEnabled: true
} }]);
const backend = new Backend(root);
const audioCache = new AudioCache((...args) => net.fetch(...args));
// Use Node's stateless HTTP client: Chromium's session can redirect bootstrap
// requests to a consent page that has no music client configuration.
const musicSearch = new MusicSearch((...args) => fetch(...args));
const media = new Map();
const mediaTokens = new WeakMap();
const warming = new Map();
const downloads = new Map();
const downloadPaths = new Set();
const localFiles = new Map();
const extension = /\.(mp3|m4a|flac|ogg|opus|wav|aac|webm)$/i;
let win, statePath, saved = {}, writeChain = Promise.resolve();

function cleanTrack(track) {
  if (!track || typeof track.id !== 'string' || !(VIDEO_ID.test(track.id) || localFiles.has(track.id))) return null;
  const local = localFiles.get(track.id);
  return { id: track.id, title: String(track.title || 'Untitled').slice(0, 500),
    artist: String(track.artist || (local ? 'Local music' : 'YouTube')).slice(0, 300),
    duration: Math.max(0, Number(track.duration) || 0), kind: local ? 'local' : 'youtube',
    artwork: local ? '' : `https://i.ytimg.com/vi/${track.id}/hqdefault.jpg` };
}
function cleanState(state) {
  if (!state || typeof state !== 'object' || JSON.stringify(state).length > 5_000_000) throw new Error('Library is too large to save.');
  const tracks = list => Array.isArray(list) ? list.slice(0, 10000).map(cleanTrack).filter(Boolean) : [];
  return { library: tracks(state.library), favourites: tracks(state.favourites), queue: tracks(state.queue),
    searchHistory: Array.isArray(state.searchHistory) ? state.searchHistory.filter(q => typeof q === 'string' && q.trim()).slice(0, 20).map(q => q.slice(0, 300)) : [],
    index: Math.max(-1, Number.isInteger(state.index) ? state.index : -1),
    playlists: Array.isArray(state.playlists) ? state.playlists.slice(0, 200).map(p => ({
      id: String(p.id).slice(0, 100), name: String(p.name || 'Playlist').slice(0, 100), tracks: tracks(p.tracks)
    })) : [], settings: { autoplay: state.settings?.autoplay !== false, shuffle: state.settings?.shuffle === true,
      repeat: ['off', 'one', 'all'].includes(state.settings?.repeat) ? state.settings.repeat : 'off',
      volume: Math.min(1, Math.max(0, Number.isFinite(state.settings?.volume) ? state.settings.volume : 0.7)) } };
}
function persist() {
  const data = JSON.stringify({ ...saved, localFiles: Object.fromEntries(localFiles) });
  writeChain = writeChain.catch(() => {}).then(async () => {
    await fsp.mkdir(path.dirname(statePath), { recursive: true });
    await fsp.writeFile(`${statePath}.tmp`, data, { mode: 0o600 });
    await fsp.rename(`${statePath}.tmp`, statePath);
  });
  return writeChain;
}
async function importPaths(paths) {
  const tracks = [];
  for (const file of paths.slice(0, 2000)) {
    if (!extension.test(file)) continue;
    const stat = await fsp.stat(file).catch(() => null);
    if (!stat?.isFile()) continue;
    const id = `local:${createHash('sha256').update(file).digest('hex')}`;
    localFiles.set(id, file);
    let info = {};
    try {
      const result = await promisify(execFile)('/usr/bin/ffprobe', ['-v', 'quiet', '-show_format', '-of', 'json', file], { timeout: 5000, maxBuffer: 1024 * 1024 });
      info = JSON.parse(result.stdout).format || {};
    } catch { /* Filename remains usable when optional metadata cannot be read. */ }
    tracks.push(cleanTrack({ id, title: info.tags?.title || path.basename(file, path.extname(file)),
      artist: info.tags?.artist || 'Local music', duration: Number(info.duration) || 0 }));
  }
  await persist(); return tracks;
}
async function folderFiles(directory, result = []) {
  const entries = await fsp.readdir(directory, { withFileTypes: true });
  for (const entry of entries) {
    if (result.length >= 2000) break;
    if (entry.isSymbolicLink() || entry.name.startsWith('.')) continue;
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) await folderFiles(file, result);
    else if (extension.test(file)) result.push(file);
  }
  return result;
}
async function localResponse(request, file) {
  const stat = await fsp.stat(file);
  const types = { '.mp3': 'audio/mpeg', '.m4a': 'audio/mp4', '.flac': 'audio/flac', '.ogg': 'audio/ogg', '.opus': 'audio/ogg', '.wav': 'audio/wav', '.aac': 'audio/aac', '.webm': 'audio/webm' };
  const headers = { 'Content-Type': types[path.extname(file).toLowerCase()] || 'application/octet-stream', 'Accept-Ranges': 'bytes' };
  const range = request.headers.get('Range');
  let start = 0, end = stat.size - 1;
  if (range) {
    const match = /^bytes=(\d*)-(\d*)$/.exec(range);
    if (!match || (!match[1] && !match[2])) return new Response(null, { status: 416 });
    if (!match[1]) start = Math.max(0, stat.size - Number(match[2]));
    else { start = Number(match[1]); if (match[2]) end = Math.min(end, Number(match[2])); }
    if (start > end || start >= stat.size) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${stat.size}` } });
    headers['Content-Range'] = `bytes ${start}-${end}/${stat.size}`;
  }
  headers['Content-Length'] = String(Math.max(0, end - start + 1));
  const body = request.method === 'HEAD' || stat.size === 0 ? null : Readable.toWeb(fs.createReadStream(file, { start, end }));
  return new Response(body, { status: range ? 206 : 200, headers });
}
function handle(channel, action) {
  ipcMain.handle(channel, async (event, ...args) => {
    if (event.sender !== win?.webContents || event.senderFrame !== win.webContents.mainFrame ||
        !event.senderFrame.url.startsWith('musical://app/')) throw new Error('Untrusted request.');
    try { return { ok: true, value: await action(...args) }; }
    catch (error) { return { ok: false, error: error.message }; }
  });
}
app.whenReady().then(async () => {
  statePath = path.join(app.getPath('userData'), 'library.json');
  let startupError = '';
  try {
    const data = JSON.parse(await fsp.readFile(statePath, 'utf8'));
    for (const [id, file] of Object.entries(data.localFiles || {})) {
      if (id.startsWith('local:') && typeof file === 'string' && path.isAbsolute(file) && extension.test(file)) localFiles.set(id, file);
    }
    saved = cleanState(data);
  } catch (error) {
    if (error.code !== 'ENOENT') {
      await fsp.copyFile(statePath, `${statePath}.backup-${Date.now()}`).catch(() => {});
      startupError = 'Your library could not be read. A backup was kept in Musical’s data folder.';
    }
    saved = cleanState({});
  }
  if (smoke) {
    localFiles.clear(); saved = cleanState({});
    const fixtures = [path.join(root, 'test-output/first.wav'), path.join(root, 'test-output/second.wav')];
    saved.library = await importPaths(fixtures); saved.settings.autoplay = false;
  }
  protocol.handle('musical', async request => {
    try {
      const url = new URL(request.url);
      if (!['GET', 'HEAD'].includes(request.method)) return new Response(null, { status: 405 });
      if (url.hostname === 'app') {
        const allowed = new Set(['/index.html', '/style.css', '/renderer.js', '/player.js', '/icon.svg']);
        if (!allowed.has(url.pathname)) return new Response(null, { status: 404 });
        const file = url.pathname === '/icon.svg' ? path.join(root, 'assets/icon.svg') : path.join(__dirname, url.pathname.slice(1));
        return net.fetch(pathToFileURL(file).href);
      }
      if (url.hostname !== 'media') return new Response(null, { status: 404 });
      const entry = media.get(url.pathname.slice(1));
      if (!entry) return new Response(null, { status: 404 });
      if (entry.file) return await localResponse(request, entry.file);
      return await audioCache.respond(request, entry);
    } catch { return new Response('Audio is unavailable', { status: 502 }); }
  });
  session.defaultSession.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));
  session.defaultSession.setPermissionCheckHandler(() => false);
  handle('load', () => ({ ...saved, startupError }));
  handle('save', async state => { saved = cleanState(state); await persist(); });
  handle('search', query => {
    if (typeof query === 'string' && (/^https?:/i.test(query.trim()) || VIDEO_ID.test(query.trim()))) return backend.search(query);
    return musicSearch.request('search', query);
  });
  handle('suggest', query => musicSearch.request('suggest', query));
  handle('cancel-search', () => musicSearch.cancel());
  handle('download', async track => {
    const clean = cleanTrack(track);
    if (!clean || clean.kind !== 'youtube') throw new Error('Choose an online song to download.');
    if (downloads.has(clean.id)) throw new Error('This song is already downloading.');
    if (downloads.size >= 2) throw new Error('Two downloads are running. Wait for one to finish.');
    const controller = new AbortController();
    let finished;
    controller.done = new Promise(resolve => { finished = resolve; });
    downloads.set(clean.id, controller);
    let destination, ownsPath = false;
    try {
      const entry = await backend.stream(clean.id); controller.signal.throwIfAborted();
      const name = clean.title.replace(/[\x00-\x1f/\\:*?"<>|]/g, '_').slice(0, 130);
      const result = await dialog.showSaveDialog(win, { title: 'Download song', buttonLabel: 'Download',
        defaultPath: path.join(app.getPath('music'), `${name}.${entry.extension}`),
        filters: [{ name: 'Audio', extensions: [entry.extension] }] });
      if (result.canceled || !result.filePath) return null;
      controller.signal.throwIfAborted(); destination = result.filePath;
      if (path.extname(destination).toLowerCase() !== `.${entry.extension}`) throw new Error(`Save this audio with the .${entry.extension} extension, then retry.`);
      if (downloadPaths.has(destination)) throw new Error('Another download is using that filename. Choose a different name.');
      downloadPaths.add(destination); ownsPath = true;
      await downloadTo((...args) => net.fetch(...args), entry, destination, { signal: controller.signal, progress: details => {
        if (!win.isDestroyed()) win.webContents.send('download-progress', { id: clean.id, ...details });
      } });
      const imported = await importPaths([destination]);
      if (!imported[0]) throw new Error('Saved the file, but could not add it to Local music.');
      return { ...imported[0], title: clean.title, artist: clean.artist };
    } catch (error) {
      if (controller.signal.aborted) return null;
      throw error;
    } finally { downloads.delete(clean.id); if (ownsPath) downloadPaths.delete(destination); finished(); }
  });
  handle('cancel-download', id => { if (typeof id === 'string') downloads.get(id)?.abort(); });
  handle('related', async track => {
    const clean = cleanTrack(track); if (!clean) throw new Error('Invalid song.');
    if (clean.kind === 'local') return saved.library;
    return backend.related(clean);
  });
  handle('warm', async track => {
    const clean = cleanTrack(track); if (!clean) throw new Error('Invalid song.');
    if (clean.kind === 'local') return true;
    if (warming.has(clean.id)) return warming.get(clean.id);
    if (warming.size >= 2 || backend.jobs.size >= 4) return false;
    const job = backend.stream(clean.id).then(entry => audioCache.warm(entry))
      .catch(() => false).finally(() => warming.delete(clean.id));
    warming.set(clean.id, job); return job;
  });
  handle('stream', async (track, refresh) => {
    const clean = cleanTrack(track); if (!clean) throw new Error('Invalid song.');
    const entry = clean.kind === 'local' ? { file: localFiles.get(clean.id) } : await backend.stream(clean.id, refresh === true);
    if (entry.file) await fsp.access(entry.file).catch(() => { throw new Error('This local file was moved or deleted. Import it again.'); });
    let token = mediaTokens.get(entry);
    if (!token || !media.has(token)) { token = randomUUID(); mediaTokens.set(entry, token); }
    media.set(token, entry);
    if (media.size > 200) media.delete(media.keys().next().value);
    return `musical://media/${token}`;
  });
  handle('import', async folder => {
    const result = await dialog.showOpenDialog(win, folder ? { title: 'Add a music folder', properties: ['openDirectory'] } :
      { title: 'Add music', properties: ['openFile', 'multiSelections'], filters: [{ name: 'Audio', extensions: ['mp3', 'm4a', 'flac', 'ogg', 'opus', 'wav', 'aac', 'webm'] }] });
    if (result.canceled) return [];
    return importPaths(folder ? await folderFiles(result.filePaths[0]) : result.filePaths);
  });
  Menu.setApplicationMenu(null);
  win = new BrowserWindow({ width: 1230, height: 820, minWidth: 850, minHeight: 620,
    title: 'Musical', backgroundColor: '#101411', icon: path.join(root, 'assets/icon.png'),
    show: !smoke, webPreferences: { preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true, sandbox: true, nodeIntegration: false, backgroundThrottling: false } });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', event => event.preventDefault());
  win.webContents.on('will-attach-webview', event => event.preventDefault());
  let closing = false;
  win.on('close', event => {
    if (closing || smoke) return;
    event.preventDefault(); closing = true;
    // Flush the most recent UI change even if the 150 ms save debounce has not fired.
    const lastState = win.webContents.executeJavaScript('ready ? snapshot() : null');
    Promise.race([lastState, new Promise(resolve => setTimeout(() => resolve(null), 1500))])
      .then(async state => { if (state) { saved = cleanState(state); await persist(); } })
      .catch(error => { console.error('Could not flush library:', error.message); })
      .finally(async () => {
        const pending = [...downloads.values()];
        for (const controller of pending) controller.abort();
        backend.close();
        // Let stream teardown remove partial files before the process exits.
        await Promise.all(pending.map(controller => controller.done));
        win.destroy();
      });
  });
  await win.loadURL('musical://app/index.html');
  if (smoke) {
    try { await require('../test/smoke.cjs')({ win, root, localResponse, dialog }); app.exit(0); }
    catch (error) { console.error(error); app.exit(1); }
  }
}).catch(error => { console.error(error); app.exit(1); });
app.on('window-all-closed', () => { backend.close(); writeChain.finally(() => app.quit()); });
app.on('before-quit', () => { musicSearch.cancel(); backend.close(); });
