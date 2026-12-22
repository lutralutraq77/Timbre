const { app, BrowserWindow, ipcMain, protocol, net, dialog, session, Menu, shell, Tray } = require('electron');
const fs = require('node:fs');
const fsp = require('node:fs/promises');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { Readable } = require('node:stream');
const { randomUUID, createHash } = require('node:crypto');
const { execFile } = require('node:child_process');
const { promisify } = require('node:util');
const { Worker } = require('node:worker_threads');
const { Backend, VIDEO_ID } = require('./backend.cjs');
const { NzikTokens } = require('./nzik-tokens.cjs');
const { AudioCache } = require('./audio-cache.cjs');
const { liveResponse } = require('./live-stream.cjs');
const { cleanArtistMetadata, safeArtistImage, MusicSearch } = require('./search.cjs');
const { artwork,metadata, transcode, exportZip, OfflineCache, safeName } = require('./library-tools.cjs');
const { Connections } = require('./connections.cjs');
const { TagFinder, canTag, writeTags } = require('./tags.cjs');
const { Folders, walk, LIMIT } = require('./folders.cjs');
const { repair, checkFiles, freeName } = require('./audio-care.cjs');
const { Sources } = require('./sources.cjs');
const { Updates } = require('./updates.cjs');
const { downloadTo, openCachedDownload } = require('./download.cjs');
const { createBackgroundPlayer } = require('./background.cjs');
const root = path.resolve(__dirname, '..');
const smoke = process.argv.includes('--smoke-test');
// Preserve the existing library and single-instance identity across the rename.
app.setPath('userData', path.join(app.getPath('appData'), 'Musical'));
app.setName('Timbre');
const testRoot = smoke && app.isPackaged ? path.join(app.getPath('temp'), 'musical-packaged-test') : root;
if (smoke) app.setPath('userData', path.join(testRoot, 'test-output/profile'));
if (!app.requestSingleInstanceLock()) app.exit(0);
app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.show(); win.focus(); } });
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');
protocol.registerSchemesAsPrivileged([{ scheme: 'musical', privileges: {
  standard: true, secure: true, supportFetchAPI: true, stream: true, corsEnabled: true
} }]);
const backend = new Backend(root, { tokens: new NzikTokens(root), metadataExecutable: app.isPackaged ? path.join(root, '.runtime/tools/yt-dlp') : null });
// Keep signed media requests on the stateless transport, avoiding Chromium's
// session-dependent routing and intermittent preload timeouts.
const audioCache = new AudioCache((...args) => fetch(...args));
// Use Node's stateless HTTP client: Chromium's session can redirect bootstrap
// requests to a consent page that has no music client configuration.
const musicSearch = new MusicSearch((...args) => fetch(...args));
const discoverySearch = new MusicSearch((...args) => fetch(...args));
const tagFinder = new TagFinder((...args) => fetch(...args), { agent: `Timbre/${app.getVersion()}` });
const sources = new Sources((...args) => fetch(...args), args => backend.run(args), { agent: `Timbre/${app.getVersion()}` });
const media = new Map();
const mediaTokens = new WeakMap();
const warming = new Map();
const downloads = new Map();
const downloadPaths = new Set();
const localFiles = new Map();
const extension = /\.(mp3|m4a|flac|ogg|opus|wav|aac|webm|m4b)$/i;
let updates, offlineCache, connections, folders, task;
const exportJobs = new Map();
let win, statePath, saved = {}, writeChain = Promise.resolve();

function cleanTrack(track) {
  if (!track || typeof track.id !== 'string' || !(VIDEO_ID.test(track.id) || localFiles.has(track.id))) return null;
  const local = localFiles.get(track.id);
  return { id: track.id, title: String(track.title || 'Untitled').slice(0, 500),
    artistId:/^UC[\w-]{22}$/.test(track.artistId||'')?track.artistId:'',artist: String(track.artist || (local ? 'Local music' : 'YouTube')).slice(0, 300),
    duration: Math.max(0, Number(track.duration) || 0), kind: local ? 'local' : 'youtube',
    album: String(track.album || '').slice(0,500), year: Math.max(0,Number(track.year)||0), trackNumber:Math.max(0,Number(track.trackNumber)||0),
    format: String(track.format || (local ? path.extname(local).slice(1).toUpperCase() : 'Stream')).slice(0,30),
    size: Math.max(0,Number(track.size)||0),bitrate:Math.max(0,Number(track.bitrate)||0),sampleRate:Math.max(0,Number(track.sampleRate)||0),channels:Math.max(0,Number(track.channels)||0),
    book: local ? track.book === true : false, narrator:String(track.narrator||'').slice(0,300),description:String(track.description||'').slice(0,5000),
    startTime:Math.max(0,Number(track.startTime)||0),endTime:Math.max(0,Number(track.endTime)||0),added:Math.max(0,Number(track.added)||Date.now()),
    downloaded:local&&track.downloaded===true,sourceId:VIDEO_ID.test(track.sourceId||'')?track.sourceId:'',hasArtwork:local&&track.hasArtwork===true,sourceArtwork:safeArtistImage(track.sourceArtwork)?track.sourceArtwork:'',artwork: local ? (track.hasArtwork?`musical://app/cover/${encodeURIComponent(track.id)}`:safeArtistImage(track.sourceArtwork)?track.sourceArtwork:'') : safeArtistImage(track.artwork)?track.artwork:`https://i.ytimg.com/vi/${track.id}/hqdefault.jpg` };
}
function cleanState(state) {
  if (!state || typeof state !== 'object' || JSON.stringify(state).length > 40_000_000) throw new Error('Library is too large to save.');
  const tracks = list => Array.isArray(list) ? list.slice(0, 10000).map(cleanTrack).filter(Boolean) : [];
  const prefs = state.timbre || {};
  const counts = value => Object.fromEntries(Object.entries(value || {}).slice(0,10000).filter(([id,n])=>(VIDEO_ID.test(id)||localFiles.has(id))&&Number.isFinite(n)&&n>=0));
  return { timbre: {artistMetadata:cleanArtistMetadata(prefs.artistMetadata),theme:prefs.theme==='Paper'?'Paper':'Dark',navModel:prefs.navModel==='Top bar'?'Top bar':'Sidebar',cssLive:String(prefs.cssLive||'').slice(0,50000),cacheMb:Math.max(128,Math.min(4096,Number(prefs.cacheMb)||512)),outputId:String(prefs.outputId||'').slice(0,500),discordHideBooks:prefs.discordHideBooks!==false,positions:counts(prefs.positions),playCounts:counts(prefs.playCounts)}, library: tracks(state.library), favourites: tracks(state.favourites), queue: tracks(state.queue),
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
// Online songs arrive without tags. Saving still succeeds if they cannot be added.
async function tagOnlineSong(file, track) {
  if (track.kind !== 'youtube' || !canTag(file)) return;
  await writeTags(file, { ...track, artist: track.artist === 'YouTube' ? '' : track.artist }).catch(error => console.warn('Could not tag the saved song:', error.message));
}
// Moved files keep their id, so an id cannot always be worked out from the path.
function idFor(file) {
  for (const [id, known] of localFiles) if (known === file) return id.replace(/:chapter:\d+$/, '');
  const id = `local:${createHash('sha256').update(file).digest('hex')}`;
  return localFiles.has(id) || localFiles.has(`${id}:chapter:0`) ? `local:${createHash('sha256').update(`${file}\0${randomUUID()}`).digest('hex')}` : id;
}
async function importPaths(paths, bookMode = false, { signal, progress } = {}) {
  const tracks = [];
  const selected = paths.slice(0, LIMIT);
  for (let offset = 0; offset < selected.length && !signal?.aborted; offset += 2) {
    progress?.(offset, selected.length);
    const batch = await Promise.all(selected.slice(offset, offset + 2).map(async file => {
      if (!extension.test(file)) return null;
      const stat = await fsp.stat(file).catch(() => null);
      if (!stat?.isFile()) return null;
      return { file, info: await metadata(file) };
    }));
    for (const item of batch) {
      if (!item) continue;
      const { file, info } = item;
      const id = idFor(file);
      localFiles.set(id, file);
      const base = { ...info, id, title:info.title || path.basename(file,path.extname(file)),artist:info.artist || 'Unknown artist',book:bookMode || info.book,added:Date.now() };
      if(base.book && info.chapters?.length){
        for(const [index,chapter] of info.chapters.entries()){
          const chapterId=`${id}:chapter:${index}`;localFiles.set(chapterId,file);
          tracks.push(cleanTrack({...base,id:chapterId,album:info.album||base.title,title:chapter.title,trackNumber:index+1,duration:chapter.end-chapter.start,startTime:chapter.start,endTime:chapter.end}));
        }
      }else tracks.push(cleanTrack(base));
    }
  }
  await folders?.remember(selected.filter(file => extension.test(file))).catch(() => {});
  await persist(); return tracks;
}
// Long jobs run one at a time, report progress and can be cancelled.
async function runTask(label, work) {
  if (task) throw new Error(`Wait until this is done: ${task.label.toLowerCase()}.`);
  const controller = new AbortController(), current = task = { label, controller };
  const send = value => { if (win && !win.isDestroyed()) win.webContents.send('task-progress', value); };
  let last = 0; send({ label });
  const progress = (done, total) => { if (Date.now() - last > 150) { last = Date.now(); send({ label, done, total }); } };
  const job = (async () => work(controller.signal, progress))();
  controller.done = job.catch(() => {});
  try { return await job; }
  catch (error) { if (controller.signal.aborted) return null; throw error; }
  finally { if (task === current) task = null; send(null); }
}
// Brings the library in line with the files on disk. Songs whose files are gone are only reported.
async function rescan(signal, progress) {
  const tracks = saved.library.filter(t => t.kind === 'local' && localFiles.has(t.id)), byFile = new Map();
  for (const track of tracks) { const file = localFiles.get(track.id); byFile.set(file, [...(byFile.get(file) || []), track]); }
  const result = await folders.scan([...byFile.keys()], { signal });
  for (const { from, to } of result.moved) for (const [id, file] of localFiles) if (file === from) localFiles.set(id, to);
  for (const { from, to } of result.moved) { folders.signatures.delete(from); folders.signatures.set(to, result.states.get(to)); }
  // Files imported before Timbre kept track of changes are taken as they are now.
  for (const file of byFile.keys()) if (!folders.signatures.has(file) && result.states.has(file)) folders.signatures.set(file, result.states.get(file));
  const room = Math.max(0, LIMIT - saved.library.length), fresh = result.fresh.slice(0, room), total = fresh.length + result.changed.length, updated = [], added = [];
  for (const [i, file] of result.changed.entries()) {
    if (signal.aborted) break; progress(i, total);
    const old = byFile.get(file)[0], info = await metadata(file);
    if (old.id.includes(':chapter:') || info.chapters?.length && old.book) { updated.push(...await importPaths([file], true)); continue; }
    updated.push(cleanTrack({ ...old, ...Object.fromEntries(Object.entries({ title: info.title, artist: info.artist, album: info.album, year: info.year, trackNumber: info.trackNumber, narrator: info.narrator }).filter(([, v]) => v)),
      duration: info.duration || old.duration, size: info.size || old.size, bitrate: info.bitrate, sampleRate: info.sampleRate, channels: info.channels, hasArtwork: info.hasArtwork }));
    folders.signatures.set(file, result.states.get(file));
  }
  for (const book of [false, true]) {
    const files = fresh.filter(file => (folders.folderOf(file)?.book === true) === book), before = result.changed.length + added.length;
    if (files.length && !signal.aborted) added.push(...await importPaths(files, book, { signal, progress: done => progress(before + done, total) }));
  }
  await folders.save(); await persist();
  return { added, updated, moved: result.moved.length, missing: result.missing.flatMap(file => byFile.get(file).map(t => t.id)), unavailable: result.unavailable, skipped: result.fresh.length - fresh.length };
}
async function localResponse(request, file) {
  const stat = await fsp.stat(file);
  const types = { '.mp3': 'audio/mpeg', '.m4a': 'audio/mp4', '.m4b':'audio/mp4', '.flac': 'audio/flac', '.ogg': 'audio/ogg', '.opus': 'audio/ogg', '.wav': 'audio/wav', '.aac': 'audio/aac', '.webm': 'audio/webm' };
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
  // Prepare the original engine while the window opens; never delay the UI or
  // fail startup when the network is unavailable.
  void backend.engine.prepare().catch(() => {});
  void musicSearch.client().catch(() => {});
  statePath = path.join(app.getPath('userData'), 'library.json');
  let startupError = '';
  try {
    const data = JSON.parse(await fsp.readFile(statePath, 'utf8'));
    for (const [id, file] of Object.entries(data.localFiles || {})) {
      if (id.startsWith('local:') && typeof file === 'string' && path.isAbsolute(file) && extension.test(file)) localFiles.set(id, file);
    }
    const { localFiles: _files, ...state } = data;
    saved = cleanState(state);
  } catch (error) {
    if (error.code !== 'ENOENT') {
      await fsp.copyFile(statePath, `${statePath}.backup-${Date.now()}`).catch(() => {});
      startupError = 'Your library could not be read. A backup was kept in Musical’s data folder.';
    }
    saved = cleanState({});
  }
  folders = new Folders(path.join(app.getPath('userData'), 'folders.json'));
  if (!smoke) await folders.init();
  if (smoke) {
    localFiles.clear(); saved = cleanState({});
    const fixtures = [path.join(testRoot, 'test-output/first.wav'), path.join(testRoot, 'test-output/second.wav')];
    saved.library = await importPaths(fixtures); saved.settings.autoplay = false;
  }
  protocol.handle('musical', async request => {
    try {
      const url = new URL(request.url);
      if (!['GET', 'HEAD'].includes(request.method)) return new Response(null, { status: 405 });
      if (url.hostname === 'app') {
        if(url.pathname.startsWith('/cover/')){const file=localFiles.get(decodeURIComponent(url.pathname.slice(7)));const data=file?await artwork(file):null;return data?new Response(request.method==='HEAD'?null:data,{headers:{'Content-Type':'image/jpeg'}}):new Response(null,{status:404});}
        const allowed = new Set(['/index.html', '/timbre.css', '/timbre.js', '/icons.css', '/fonts/bootstrap-icons.woff2', '/player.js', '/icon.svg']);
        if (!allowed.has(url.pathname)) return new Response(null, { status: 404 });
        const file = url.pathname === '/icon.svg' ? path.join(root, 'assets/icon.svg') : path.join(__dirname, url.pathname.slice(1));
        return net.fetch(pathToFileURL(file).href);
      }
      if (url.hostname !== 'media') return new Response(null, { status: 404 });
      const entry = media.get(url.pathname.slice(1));
      if (!entry) return new Response(null, { status: 404 });
      if (entry.file) return await localResponse(request, entry.file);
      if (entry.live) return liveResponse((...args) => fetch(...args), refresh => refresh ? backend.stream(entry.id, true) : entry, request);
      return await audioCache.respond(request, entry);
    } catch { return new Response('Audio is unavailable', { status: 502 }); }
  });
  session.defaultSession.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));
  session.defaultSession.setPermissionCheckHandler((_webContents,permission,origin) => permission === 'speaker-selection' && origin.startsWith('musical://app'));
  session.defaultSession.setPermissionRequestHandler((_contents,permission,callback) => callback(permission === 'speaker-selection'));
  offlineCache = new OfflineCache(path.join(app.getPath('userData'),'offline-cache'),id=>backend.stream(id));
  await offlineCache.init(saved.timbre?.cacheMb);
  connections = new Connections(path.join(app.getPath('userData'),'connections.json'),url=>shell.openExternal(url),{onChange:state=>{if(win&&!win.isDestroyed())win.webContents.send('connections-state',state);}});
  if(!smoke) await connections.init();
  const feed = require('../update-feed.json');
  const tokenFile = path.join(app.getPath('userData'), 'github-update-token');
  // Credentials belong to this laptop; they are never bundled in a release.
  let updateToken = process.env.GH_TOKEN || '';
  if (!smoke && !updateToken && feed.private) {
    try {
      const stat = await fsp.stat(tokenFile);
      if ((stat.mode & 0o077) === 0 && stat.uid === process.getuid()) updateToken = (await fsp.readFile(tokenFile, 'utf8')).trim();
    } catch { /* UI explains how to connect private update access. */ }
  }
  const installed = app.isPackaged && Boolean(process.env.APPIMAGE) && !smoke;
  const enabled = installed && (!feed.private || Boolean(updateToken));
  const updater = enabled ? new (require('electron-updater').AppImageUpdater)({ provider: 'github', ...feed, ...(feed.private ? { token: updateToken } : {}) }) : null;
  updates = new Updates({ updater, enabled,
    unavailable: !installed ? 'Automatic updates require the installed AppImage.' : 'Connect GitHub update access on this laptop to enable automatic updates.',
    changed: status => { if (win && !win.isDestroyed()) win.webContents.send('update-status', status); } });
  handle('update-status', () => updates.state);
  handle('check-updates', () => updates.check());
  handle('quit', () => { setImmediate(() => app.quit()); });
  handle('load', () => ({ ...saved, startupError }));
  handle('save', async state => { saved = cleanState(state); await persist(); });
  handle('search', async query => {
    const text = typeof query === 'string' ? query.trim() : '';
    if (/^https?:/i.test(text)) return backend.search(query);
    // Words such as "Tchaikovsky" also have 11 letters; only ID-like text goes straight to a lookup.
    if (VIDEO_ID.test(text) && /[\d_-]|.[A-Z]/.test(text)) return backend.search(query);
    const results = await musicSearch.request('search', query);
    if (!results?.length && VIDEO_ID.test(text)) return backend.search(query).catch(() => results);
    return results;
  });
  handle('suggest', query => musicSearch.request('suggest', query));
  handle('discover', query => discoverySearch.request('search', query));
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
    let destination, cachedDownload, ownsPath = false;
    try {
      cachedDownload = await openCachedDownload(await offlineCache.get(clean.id));
      const entry = cachedDownload?.entry || await backend.stream(clean.id); controller.signal.throwIfAborted();
      if (entry.live) throw new Error('Live streams cannot be downloaded.');
      const name = clean.title.replace(/[\x00-\x1f/\\:*?"<>|]/g, '_').slice(0, 130);
      const result = await dialog.showSaveDialog(win, { title: 'Download song', buttonLabel: 'Download',
        defaultPath: path.join(app.getPath('music'), `${name}.${entry.extension}`),
        filters: [{ name: 'Audio', extensions: [entry.extension] }] });
      if (result.canceled || !result.filePath) return null;
      controller.signal.throwIfAborted(); destination = result.filePath;
      if (path.extname(destination).toLowerCase() !== `.${entry.extension}`) throw new Error(`Save this audio with the .${entry.extension} extension, then retry.`);
      if (downloadPaths.has(destination)) throw new Error('Another download is using that filename. Choose a different name.');
      downloadPaths.add(destination); ownsPath = true;
      await downloadTo(cachedDownload?.fetch || ((...args) => fetch(...args)), entry, destination, { signal: controller.signal, progress: details => {
        if (!win.isDestroyed()) win.webContents.send('download-progress', { id: clean.id, ...details });
      } });
      await tagOnlineSong(destination, clean);
      const imported = await importPaths([destination]);
      if (!imported[0]) throw new Error('Saved the file, but could not add it to Local music.');
      return { ...imported[0], title: clean.title, artist: clean.artist,album:clean.album||imported[0].album,artistId:clean.artistId,sourceArtwork:clean.artwork,artwork:imported[0].artwork||clean.artwork,downloaded:true,sourceId:clean.id };
    } catch (error) {
      if (controller.signal.aborted) return null;
      throw error;
    } finally { try { await cachedDownload?.close(); } finally { downloads.delete(clean.id); if (ownsPath) downloadPaths.delete(destination); finished(); } }
  });
  handle('cancel-download', id => { if (typeof id === 'string') downloads.get(id)?.abort(); });
  handle('related', async track => {
    const clean = cleanTrack(track); if (!clean) throw new Error('Invalid song.');
    if (clean.kind === 'local') {
      // Continue through the music library after the seed, 50 songs at a time.
      const music = saved.library.filter(t => !t.book && t.id !== clean.id);
      const start = saved.library.filter(t => !t.book).findIndex(t => t.id === clean.id);
      return [...music.slice(Math.max(0, start)), ...music.slice(0, Math.max(0, start))].slice(0, 50);
    }
    return backend.related(clean);
  });
  handle('warm', async track => {
    const clean = cleanTrack(track); if (!clean) throw new Error('Invalid song.');
    if (clean.kind === 'local') return true;
    if (warming.has(clean.id)) return warming.get(clean.id);
    if (warming.size >= 2 || backend.jobs.size >= 4) return false;
    const job = backend.stream(clean.id).then(entry => entry.live || audioCache.warm(entry))
      .catch(() => false).finally(() => warming.delete(clean.id));
    warming.set(clean.id, job); return job;
  });
  handle('stream', async (track, refresh) => {
    const clean = cleanTrack(track); if (!clean) throw new Error('Invalid song.');
    const cached = clean.kind==='youtube' && !refresh ? await offlineCache.get(clean.id) : null;
    const entry = clean.kind === 'local' ? { file: localFiles.get(clean.id) } : cached ? {file:cached} : await backend.stream(clean.id, refresh === true);
    if (entry.file) await fsp.access(entry.file).catch(() => { throw new Error('This local file was moved or deleted. Import it again.'); });
    let token = mediaTokens.get(entry);
    if (!token || !media.has(token)) { token = randomUUID(); mediaTokens.set(entry, token); }
    media.set(token, entry);
    if (media.size > 200) media.delete(media.keys().next().value);
    return `musical://media/${token}`;
  });
  handle('import', async (folder,bookMode) => {
    const result = await dialog.showOpenDialog(win, folder ? { title: 'Add a music folder', properties: ['openDirectory'] } :
      { title: 'Add music', properties: ['openFile', 'multiSelections'], filters: [{ name: 'Audio', extensions: ['mp3', 'm4a', 'flac', 'ogg', 'opus', 'wav', 'aac', 'webm', 'm4b'] }] });
    if (result.canceled) return [];
    if (!folder) return importPaths(result.filePaths, bookMode === true);
    const [directory] = result.filePaths, { files, problems } = await walk(directory);
    if (problems.includes(directory) && !files.length) throw new Error('This folder could not be read.');
    await folders.add(directory, bookMode === true);
    return importPaths(files, bookMode === true);
  });
  handle('cache-status',()=>offlineCache.status());
  handle('cache-limit',async mb=>{await offlineCache.init(mb);return offlineCache.status();});
  handle('cache-clear',async()=>{await offlineCache.clear();return offlineCache.status();});
  handle('cache-track',track=>{const clean=cleanTrack(track);if(clean?.kind==='youtube')void offlineCache.store(clean.id);});
  handle('file-details',track=>{const clean=cleanTrack(track);return clean ? {...clean,path:localFiles.get(clean.id)||''} : null;});
  handle('reveal-file',track=>{const clean=cleanTrack(track);const file=clean&&localFiles.get(clean.id);if(file)shell.showItemInFolder(file);});
  handle('local-tree',()=>{const ids=new Set(saved.library.map(t=>t.id));return [...localFiles].filter(([id])=>ids.has(id)).map(([id,file])=>({id,file}));});
  handle('connections-state',()=>connections.state());
  handle('lastfm-connect',(key,secret)=>connections.auth(String(key),String(secret)));
  handle('lastfm-finish',()=>connections.finish());
  handle('lastfm-disconnect',()=>connections.disconnectLastfm());
  const taggable = track => {
    const clean = cleanTrack(track), file = clean && localFiles.get(clean.id);
    if (!file || clean.book) throw new Error('Tags can be changed for songs saved on this device.');
    return { clean, file };
  };
  handle('tag-search', (track, query) => tagFinder.search(taggable(track).clean, query));
  handle('tag-details', id => tagFinder.details(String(id)));
  handle('tag-write', (track, values) => writeTags(taggable(track).file, values));
  handle('book-artwork',async track=>{const clean=cleanTrack(track),file=clean&&localFiles.get(clean.id);return file&&await artwork(file)?`musical://app/cover/${encodeURIComponent(clean.id)}`:'';});
  handle('artist-metadata',track=>musicSearch.artist(cleanTrack(track)));
  handle('search-artists', query => musicSearch.request('artists', query));
  handle('artist-page', ref => musicSearch.artistPage({ id: String(ref?.id || ''), name: String(ref?.name || '').slice(0, 300), track: cleanTrack(ref?.track) }));
  handle('artist-songs', id => musicSearch.artistSongs(String(id)));
  handle('album-page', id => musicSearch.albumPage(String(id)));
  const localSong = track => {
    const clean = cleanTrack(track), file = clean && localFiles.get(clean.id);
    if (!file) throw new Error('Choose a song saved on this device.');
    return { clean, file };
  };
  handle('task-cancel', () => { task?.controller.abort(); });
  handle('folders', () => folders.folders);
  handle('folder-remove', async folder => { await folders.remove(String(folder)); return folders.folders; });
  handle('folders-scan', quiet => quiet && task ? null : runTask('Checking music folders', rescan));
  handle('songs-forget', async ids => { await folders.ignore([...new Set((Array.isArray(ids) ? ids : []).map(id => localFiles.get(id)).filter(Boolean))]); });
  handle('song-trash', async track => {
    const { clean, file } = localSong(track);
    if ([...localFiles].some(([id, other]) => id !== clean.id && other === file)) throw new Error('This file belongs to an audiobook with several chapters.');
    await shell.trashItem(file).catch(() => { throw new Error('This file could not be moved to the trash.'); });
  });
  // One entry for each file: an audiobook's chapters share one.
  const libraryFiles = music => [...new Map(saved.library.filter(t => t.kind === 'local' && localFiles.has(t.id) && !(music && t.book)).map(t => [localFiles.get(t.id), { id: t.id, file: localFiles.get(t.id), duration: t.endTime ? 0 : t.duration }])).values()];
  handle('duplicates', () => runTask('Listening for duplicate songs', (signal, progress) => new Promise((resolve, reject) => {
    const worker = new Worker(path.join(__dirname, 'duplicates-worker.cjs'), { workerData: { files: libraryFiles(true) } }), stop = () => { void worker.terminate(); reject(new Error('Cancelled')); };
    signal.addEventListener('abort', stop, { once: true });
    worker.on('message', message => { if (message.groups) { resolve({ groups: message.groups, failed: message.failed }); void worker.terminate(); } else progress(message.done, message.total); });
    worker.on('error', reject); worker.on('exit', () => reject(new Error('The search for duplicates stopped unexpectedly.')));
  })));
  handle('check-files', () => runTask('Checking files for damage', async (signal, progress) => {
    const historyFile = path.join(app.getPath('userData'), 'file-checks.json'), files = libraryFiles(false);
    const history = await fsp.readFile(historyFile, 'utf8').then(JSON.parse).catch(() => ({})) || {};
    try { return { checked: files.length, problems: await checkFiles(files, history, { signal, progress }) }; }
    finally {
      const current = new Set(files.map(f => f.file));
      await fsp.writeFile(`${historyFile}.tmp`, JSON.stringify(Object.fromEntries(Object.entries(history).filter(([file]) => current.has(file)))), { mode: 0o600 }).then(() => fsp.rename(`${historyFile}.tmp`, historyFile)).catch(error => console.warn('Could not save the file checks:', error.message));
    }
  }));
  handle('repair', (track, kind, format) => {
    const { clean, file } = localSong(track); if (clean.book) throw new Error('Audiobooks cannot be repaired.');
    return runTask(`Repairing ${clean.title}`, async (signal, progress) => {
      const target = await repair(file, String(kind), String(format), { duration: clean.duration, signal, progress: part => progress(Math.round(part * 100), 100) });
      const title = `${clean.title} (${kind === 'enhance' ? 'Enhanced' : 'Restored'})`;
      await writeTags(target, { ...clean, title, artist: clean.artist === 'Unknown artist' ? '' : clean.artist }).catch(error => console.warn('Could not tag the repaired song:', error.message));
      return (await importPaths([target]))[0];
    });
  });
  handle('source-search', (provider, query) => sources.search(String(provider), query));
  handle('source-songs', id => sources.songs(String(id)));
  handle('source-save', async (provider, id, names) => {
    if (task) throw new Error(`Wait until this is done: ${task.label.toLowerCase()}.`);
    const choice = await dialog.showOpenDialog(win, { title: 'Choose where to save', buttonLabel: 'Save Here', defaultPath: app.getPath('music'), properties: ['openDirectory', 'createDirectory'] });
    if (choice.canceled || !choice.filePaths[0]) return null;
    return runTask('Saving music', async (signal, progress) => {
      const { folder, songs } = await sources.downloads(String(provider), String(id), names); signal.throwIfAborted();
      const directory = folder ? path.join(choice.filePaths[0], safeName(folder)) : choice.filePaths[0]; await fsp.mkdir(directory, { recursive: true });
      const tracks = [], failed = [];
      for (const [i, song] of songs.entries()) {
        if (signal.aborted) break;
        try {
          const number = song.trackNumber ? String(song.trackNumber).padStart(2, '0') + ' ' : '', file = await freeName(directory, safeName(number + song.title), song.entry.extension);
          await downloadTo((...args) => fetch(...args), song.entry, file, { signal, progress: ({ received, total }) => progress(Math.round((i + (total ? received / total : 0)) * 100), songs.length * 100) });
          // Tags already in the file are the uploader's own and are kept.
          const info = await metadata(file), missing = !info.title || !info.artist || !info.album;
          if (missing && canTag(file)) await writeTags(file, { title: info.title || song.title, artist: info.artist || song.artist, album: info.album || song.album, year: info.year || song.year, trackNumber: info.trackNumber || song.trackNumber }).catch(error => console.warn('Could not tag the saved song:', error.message));
          tracks.push(...await importPaths([file]));
        } catch (error) { if (signal.aborted) break; failed.push(song.title); console.warn('Could not save a song:', error.message); }
      }
      if (!tracks.length && failed.length) throw new Error(failed.length === 1 ? 'The song could not be downloaded. Try again in a moment.' : 'None of the songs could be downloaded. Try again in a moment.');
      return { tracks, failed };
    });
  });
  handle('discord-connect',id=>connections.connectDiscord(String(id)));
  handle('discord-disconnect',()=>connections.disconnectDiscord());
  handle('presence',data=>connections.update({track:cleanTrack(data?.track),playing:data?.playing===true,elapsed:Math.max(0,Number(data?.elapsed)||0),duration:Math.max(0,Number(data?.duration)||0),hideBooks:data?.hideBooks!==false}));
  handle('cancel-export',()=>{for(const controller of exportJobs.values())controller.abort();});
  handle('export-library',async (ids,format)=>{
    if(exportJobs.size)throw new Error('An export is already running.');
    const tracks=Array.isArray(ids)?ids.slice(0,10000).map(id=>saved.library.find(t=>t.id===id)).filter(Boolean):[];
    const result=await dialog.showSaveDialog(win,{title:'Export library',defaultPath:path.join(app.getPath('downloads'),'Timbre library.zip'),filters:[{name:'ZIP archive',extensions:['zip']}]});
    if(result.canceled)return null;
    const controller=new AbortController();exportJobs.set('library',controller);
    const done=exportZip({tracks,files:localFiles,destination:result.filePath,format,signal:controller.signal,progress:progress=>{if(!win.isDestroyed())win.webContents.send('export-progress',progress);}});
    controller.done=done.catch(()=>{});
    try{return await done;}catch(error){if(controller.signal.aborted)return null;throw error;}finally{exportJobs.delete('library');}
  });
  handle('save-audio',async(track,format)=>{
    const clean=cleanTrack(track);if(!clean)throw new Error('Invalid track');
    if(exportJobs.size)throw new Error('Wait for the current export to finish.');
    if(!['Original','MP3 320','Opus 128'].includes(format))throw new Error('Invalid format');
    const controller=new AbortController();exportJobs.set('audio',controller);
    let stage;
    const job=(async()=>{
      let source=localFiles.get(clean.id),entry;
      if(!source){entry=await backend.stream(clean.id);if(entry.live)throw new Error('Live streams cannot be saved.');}
      const ext=format==='Original'?(source?path.extname(source).slice(1):entry.extension):format==='Opus 128'?'opus':'mp3';
      const result=await dialog.showSaveDialog(win,{title:'Save audio',defaultPath:path.join(app.getPath('downloads'),safeName(clean.title)+'.'+ext),filters:[{name:'Audio',extensions:[ext]}]});
      if(result.canceled)return null;
      if(path.resolve(result.filePath)===source)throw new Error('Choose a new filename to preserve the original.');
      stage=await fsp.mkdtemp(path.join(path.dirname(result.filePath),'.timbre-audio-'));
      if(!source){source=path.join(stage,'source.'+entry.extension);await downloadTo(fetch,entry,source,{signal:controller.signal});}
      const output=path.join(stage,'output.'+ext);
      if(format==='Original')await fsp.copyFile(source,output);else await transcode(source,output,format,controller.signal,clean);
      await tagOnlineSong(output,clean);
      controller.signal.throwIfAborted();await fsp.rename(output,result.filePath);return result.filePath;
    })();controller.done=job.catch(()=>{});
    try{return await job;}catch(error){if(controller.signal.aborted)return null;throw error;}finally{if(stage)await fsp.rm(stage,{recursive:true,force:true});exportJobs.delete('audio');}
  });
  Menu.setApplicationMenu(null);
  win = new BrowserWindow({ width: 1320, height: 860, minWidth: 480, minHeight: 520,
    title: 'Timbre', backgroundColor: '#1e1e1e', icon: path.join(root, 'assets/icon.png'),
    show: !smoke, webPreferences: { offscreen: smoke, preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true, sandbox: true, nodeIntegration: false, backgroundThrottling: false } });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', event => event.preventDefault());
  win.webContents.on('will-attach-webview', event => event.preventDefault());
  const background = createBackgroundPlayer({ app, win, Tray, Menu,
    icon: path.join(root, 'assets/icon.png'), enabled: !smoke || process.argv.includes('--background-smoke'), trayEnabled: !smoke });
  let closing = false;
  win.on('close', event => {
    if (background.hideOnClose(event)) return;
    if (closing || smoke) return;
    event.preventDefault(); closing = true;
    // Flush the most recent UI change even if the 150 ms save debounce has not fired.
    const lastState = win.webContents.executeJavaScript('window.timbre?.ready ? window.timbre.snapshot() : null');
    Promise.race([lastState, new Promise(resolve => setTimeout(() => resolve(null), 1500))])
      .then(async state => { if (state) { saved = cleanState(state); await persist(); } })
      .catch(error => { console.error('Could not flush library:', error.message); })
      .finally(async () => {
        const pending = [...downloads.values(),...exportJobs.values(),...(task ? [task.controller] : [])];
        offlineCache?.close(); await connections?.close();
        for (const controller of pending) controller.abort();
        backend.close();
        // Let stream teardown remove partial files before the process exits.
        await Promise.all(pending.map(controller => controller.done));
        win.destroy();
      });
  });
  if(smoke)win.webContents.on('console-message',event=>console.log('Renderer:',event.message));
  await win.loadURL('musical://app/index.html');
  updates.start();
  if (smoke) {
    try { await require('../test/timbre-smoke.cjs')({ win, root: testRoot, localResponse, dialog }); app.exit(0); }
    catch (error) { console.error(error); app.exit(1); }
  }
}).catch(error => { console.error(error); app.exit(1); });
app.on('window-all-closed', () => { backend.close(); writeChain.finally(() => app.quit()); });
app.on('before-quit', () => { offlineCache?.close(); void connections?.close(); updates?.close(); musicSearch.cancel(); backend.close(); });
