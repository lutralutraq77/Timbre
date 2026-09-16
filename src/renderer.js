const $ = id => document.getElementById(id);
const api = window.musical;
const audio = $('audio');
let state = { library: [], favourites: [], playlists: [], settings: {} };
let view = 'search', results = [], shown = [], queryVersion = 0, ready = false, saveTimer, artId;
let searchTitle = 'Start listening', searchBusy = false;
let searchTimer, suggestTimer, composing = false, searchOptions = [], selectedOption = -1, optionsDismissed = false;
let lastResultsTitle = 'Start listening';
const activeDownloads = new Map();
const time = value => { const n = Math.max(0, Math.floor(Number(value) || 0)); return `${Math.floor(n / 60)}:${String(n % 60).padStart(2, '0')}`; };
function notice(message) { $('notice').textContent = message; $('notice').hidden = !message; }
function snapshot() { return { ...state, queue: player.queue, index: player.index, settings: {
  autoplay: player.autoplay, repeat: player.repeat, shuffle: player.shuffle, volume: audio.volume
} }; }
function save() {
  if (!ready) return;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => { api.save(snapshot()).catch(error => notice(`Could not save your library: ${error.message}`)); }, 150);
}
let renderPending = false;
const player = new MusicalPlayer({ audio, resolve: (track, refresh) => api.stream(track, refresh), related: track => api.related(track), warm: track => api.warm(track),
  changed: () => {
    if (!renderPending) { renderPending = true; requestAnimationFrame(() => { renderPending = false; renderPlayer(); renderQueue(); }); }
    save();
  }, report: notice });
let hoverTimer;
function prepareOnIntent(node, track) {
  const start = () => {
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => { if (!player.loading && !player.buffering) void api.warm(track).catch(() => {}); }, 250);
  };
  node.addEventListener('pointerenter', start); node.addEventListener('focus', start);
  node.addEventListener('pointerleave', () => clearTimeout(hoverTimer));
  node.addEventListener('blur', () => clearTimeout(hoverTimer));
}
function element(tag, className, text) {
  const node = document.createElement(tag); if (className) node.className = className;
  if (text !== undefined) node.textContent = text; return node;
}
function controlIcon(node, name) {
  const paths = {
    shuffle: ['M3 6h3c5 0 7 12 12 12h3', 'm18 15 3 3-3 3', 'M3 18h3c2 0 3-2 4-4m4-4c1-2 2-4 4-4h3', 'm18 3 3 3-3 3'],
    repeat: ['m17 2 4 4-4 4', 'M3 11V9a3 3 0 0 1 3-3h15', 'm7 22-4-4 4-4', 'M21 13v2a3 3 0 0 1-3 3H3']
  };
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  for (const [key, value] of Object.entries({ viewBox: '0 0 24 24', width: '18', height: '18', fill: 'none', stroke: 'currentColor', 'stroke-width': '1.7', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' })) svg.setAttribute(key, value);
  for (const d of paths[name]) { const p = document.createElementNS(svg.namespaceURI, 'path'); p.setAttribute('d', d); svg.append(p); }
  if (name === 'repeat' && player.repeat === 'one') { const text = document.createElementNS(svg.namespaceURI, 'text'); text.setAttribute('x', '9'); text.setAttribute('y', '15'); text.setAttribute('stroke', 'none'); text.setAttribute('fill', 'currentColor'); text.setAttribute('font-size', '9'); text.textContent = '1'; svg.append(text); }
  node.replaceChildren(svg);
}
function button(label, title, action, className = 'icon-button') {
  const node = element('button', className, label); node.title = title; node.setAttribute('aria-label', title);
  node.addEventListener('click', action); return node;
}
function artwork(track) {
  if (!track.artwork) return element('span', 'track-art', '♫');
  const img = element('img', 'track-art'); img.src = track.artwork; img.alt = ''; img.loading = 'lazy';
  img.addEventListener('error', () => img.replaceWith(element('span', 'track-art', '♫')), { once: true }); return img;
}
function trackCopy(track) {
  const copy = element('span', 'track-copy');
  copy.append(element('strong', '', track.title), element('span', '', track.artist)); return copy;
}
function isLiked(track) { return state.favourites.some(item => item.id === track.id); }
function like(track) {
  if (!track) return;
  if (isLiked(track)) state.favourites = state.favourites.filter(item => item.id !== track.id);
  else state.favourites.push(track);
  renderNavigation(); renderTracks(); renderPlayer(); save();
}
function renderNavigation() {
  $('library-count').textContent = state.library.length;
  $('favourites-count').textContent = state.favourites.length;
  document.querySelectorAll('[data-view]').forEach(node => node.classList.toggle('active', node.dataset.view === view));
  $('playlists').replaceChildren(...state.playlists.map(playlist => {
    const node = button(playlist.name, `Open ${playlist.name}`, () => setView(playlist.id), 'playlist-nav');
    node.classList.toggle('active', view === playlist.id); return node;
  }));
}
function setView(next) { view = next; if (next !== 'search') cancelSearchWork(); closeOptions(); renderNavigation(); renderTracks(); }
function renderTracks(keepRows = false) {
  const playlist = state.playlists.find(item => item.id === view);
  shown = view === 'search' ? results : view === 'library' ? state.library : view === 'favourites' ? state.favourites : playlist?.tracks || [];
  $('intro').hidden = view !== 'search' || Boolean(searchTitle !== 'Start listening');
  $('section-kicker').textContent = view === 'search' ? 'FIND YOUR SOUND' : view === 'library' ? 'FROM YOUR LAPTOP' : 'YOUR COLLECTION';
  $('section-title').textContent = view === 'search' ? searchTitle : view === 'library' ? 'Local music' : view === 'favourites' ? 'Favourites' : playlist?.name || 'Playlist';
  $('result-count').textContent = shown.length ? `${shown.length} tracks` : '';
  $('play-all').hidden = shown.length === 0;
  $('delete-playlist').hidden = !playlist;
  $('empty').hidden = shown.length > 0 || searchBusy;
  $('empty').querySelector('h3').textContent = view === 'search' ? (searchTitle === 'Start listening' ? 'Your next favourite is out there.' : 'No songs to show.') : view === 'library' ? 'Bring your own collection.' : 'A little empty. A lot of possibility.';
  $('empty').querySelector('p').textContent = view === 'library' ? 'Add files or a folder using the buttons on the left.' : view === 'favourites' ? 'Tap the heart beside a song to save it here.' : playlist ? 'Use the playlist menu beside a song to add it.' : 'Search above, or add music from your laptop.';
  $('empty').querySelector('.suggestions').hidden = view !== 'search';
  $('search-loading').hidden = !searchBusy || view !== 'search';
  $('tracks').setAttribute('aria-busy', String(searchBusy && view === 'search'));
  if (keepRows) return;
  const items = shown.map((track, index) => {
    const row = element('div', 'track'); row.classList.toggle('current', player.current?.id === track.id);
    row.dataset.trackId = track.id;
    const play = button('', `Play ${track.title}`, () => { notice(''); void player.playQueue(shown, index); }, 'track-main');
    prepareOnIntent(play, track);
    play.append(artwork(track), trackCopy(track));
    const actions = element('div', 'track-actions');
    const heart = button(isLiked(track) ? '♥' : '♡', `${isLiked(track) ? 'Unfavourite' : 'Favourite'} ${track.title}`, () => like(track));
    heart.setAttribute('aria-pressed', String(isLiked(track)));
    actions.append(heart, button('+', `Add ${track.title} to queue`, () => { player.enqueue(track); notice(`Added “${track.title}” to the queue.`); }));
    if (track.kind === 'youtube') actions.append(button('↓', `Download ${track.title}`, () => { void downloadTrack(track); }));
    if (state.playlists.length) {
      const select = element('select'); select.setAttribute('aria-label', `Add ${track.title} to playlist`);
      const empty = element('option', '', '≡'); empty.value = ''; select.append(empty);
      for (const p of state.playlists) { const option = element('option', '', p.name); option.value = p.id; select.append(option); }
      select.addEventListener('change', () => {
        const p = state.playlists.find(p => p.id === select.value); if (!p) return;
        if (!p.tracks.some(t => t.id === track.id)) p.tracks.push(track);
        notice(`Saved to “${p.name}”.`); select.value = ''; save(); if (view === p.id) renderTracks();
      }); actions.append(select);
    }
    if (playlist || view === 'library') actions.append(button('×', `Remove ${track.title} from ${playlist ? 'playlist' : 'library'}`, () => {
      if (playlist) playlist.tracks.splice(index, 1); else state.library.splice(index, 1);
      renderNavigation(); renderTracks(); save();
    }));
    row.append(element('span', 'track-number', String(index + 1).padStart(2, '0')), play,
      element('span', 'track-duration', track.duration ? time(track.duration) : '—'), actions); return row;
  });
  $('tracks').replaceChildren(...items);
}
function renderQueue() {
  $('queue-count').textContent = `${player.queue.length} tracks`;
  $('queue-empty').hidden = player.queue.length > 0;
  $('autoplay-status').textContent = player.filling ? 'Finding your next songs…' : player.waitingAtEnd ? 'Waiting for the next song…' : player.autoplay ? 'The next song, taken care of.' : 'Stops at the end of your queue.';
  const start = Math.max(0, player.index);
  $('queue').replaceChildren(...player.queue.slice(start).map((track, offset) => {
    const index = start + offset; const row = element('div', 'queue-item');
    row.classList.toggle('current', index === player.index);
    const play = button('', `Play queued ${track.title}`, () => { void player.playAt(index); }, 'track-main');
    prepareOnIntent(play, track);
    play.append(artwork(track), trackCopy(track)); row.append(play);
    if (index !== player.index) row.append(button('×', `Remove ${track.title} from queue`, () => player.remove(index)));
    return row;
  }));
}
function renderPlayer() {
  const current = player.current;
  $('now-title').textContent = current?.title || 'Nothing playing yet';
  $('now-artist').textContent = player.loading ? 'Loading audio…' : player.buffering && player.intent ? 'Buffering audio…' : current?.artist || 'Find something you love.';
  $('play').disabled = !current; $('previous').disabled = !current; $('next').disabled = !current; $('retry').disabled = !current;
  const playing = player.loading ? player.intent : !audio.paused;
  $('play').textContent = playing ? 'Ⅱ' : '▶'; $('play').setAttribute('aria-label', playing ? 'Pause' : 'Play');
  $('like-current').disabled = !current; $('like-current').textContent = current && isLiked(current) ? '♥' : '♡';
  $('like-current').setAttribute('aria-pressed', String(Boolean(current && isLiked(current))));
  $('shuffle').setAttribute('aria-pressed', String(player.shuffle));
  $('repeat').setAttribute('aria-pressed', String(player.repeat !== 'off'));
  controlIcon($('shuffle'), 'shuffle'); controlIcon($('repeat'), 'repeat');
  $('repeat').title = `Repeat: ${player.repeat}`; $('repeat').setAttribute('aria-label', `Repeat: ${player.repeat}`);
  if (artId !== current?.id) {
    artId = current?.id; $('now-art').replaceChildren(current ? artwork(current) : document.createTextNode('♫'));
    document.title = current ? `${current.title} — Musical` : 'Musical';
    if (current && 'mediaSession' in navigator) navigator.mediaSession.metadata = new MediaMetadata({
      title: current.title, artist: current.artist, album: 'Musical', artwork: current.artwork ? [{ src: current.artwork, sizes: '480x360', type: 'image/jpeg' }] : []
    });
    document.querySelectorAll('.track').forEach(row => row.classList.toggle('current', row.dataset.trackId === current?.id));
  }
  if ('mediaSession' in navigator) navigator.mediaSession.playbackState = playing ? 'playing' : current ? 'paused' : 'none';
}
function cancelSearchWork() {
  if (searchBusy) searchTitle = lastResultsTitle;
  ++queryVersion; clearTimeout(searchTimer); clearTimeout(suggestTimer); searchBusy = false;
  void api.cancelSearch().catch(() => {});
}
function closeOptions() {
  optionsDismissed = true;
  $('search-options').hidden = true; $('search').setAttribute('aria-expanded', 'false');
  $('search').removeAttribute('aria-activedescendant'); selectedOption = -1;
}
const suggestionCache = new Map();
const suggestionKey = query => query.trim().replace(/\s+/g, ' ').toLocaleLowerCase('en');
function cachedSuggestions(query) {
  const cached = suggestionCache.get(suggestionKey(query));
  return cached?.expires > Date.now() ? cached.value : undefined;
}
function requestSuggestions(query, version) {
  if (!query || /^https?:/i.test(query) || composing || cachedSuggestions(query)) return;
  clearTimeout(suggestTimer);
  suggestTimer = setTimeout(async () => {
    try {
      const response = await api.suggest(query);
      const key = suggestionKey(query);
      suggestionCache.delete(key);
      suggestionCache.set(key, { value: response, expires: Date.now() + 5 * 60 * 1000 });
      while (suggestionCache.size > 80) suggestionCache.delete(suggestionCache.keys().next().value);
      if (version === queryVersion && suggestionKey($('search').value) === key) showOptions(query, response);
    } catch { /* Local matches and recent searches remain available offline. */ }
  }, 200);
}
function showOptions(query, remote = cachedSuggestions(query) || { terms: [], songs: [] }) {
  if (document.activeElement !== $('search') || composing || optionsDismissed) return;
  const match = query.trim().toLocaleLowerCase();
  const recent = (state.searchHistory || []).filter(term => !match || term.toLocaleLowerCase().includes(match)).slice(0, 4);
  const local = match.length > 1 ? state.library.filter(song => `${song.title} ${song.artist}`.toLocaleLowerCase().includes(match)).slice(0, 3) : [];
  const selected = searchOptions[selectedOption];
  const seen = new Set(); searchOptions = [];
  for (const term of recent) { seen.add(term.toLocaleLowerCase()); searchOptions.push({ label: term, detail: 'Recent search', query: term }); }
  for (const term of remote.terms) if (!seen.has(term.toLocaleLowerCase())) { seen.add(term.toLocaleLowerCase()); searchOptions.push({ label: term, detail: 'Search music', query: term }); }
  const songs = [...new Map([...local, ...remote.songs].map(song => [song.id, song])).values()].slice(0, 3);
  searchOptions = searchOptions.slice(0, 10 - songs.length);
  for (const song of songs) searchOptions.push({ label: song.title, detail: song.kind === 'local' ? `${song.artist} · On this laptop` : song.artist, song });
  selectedOption = selected ? searchOptions.findIndex(option => selected.song ? option.song?.id === selected.song.id : option.query === selected.query) : -1;
  const nodes = searchOptions.map((option, index) => {
    const node = element('div', 'search-option'); node.id = `search-option-${index}`; node.setAttribute('role', 'option'); node.setAttribute('aria-selected', String(index === selectedOption));
    node.append(element('span', 'option-symbol', option.song ? '♫' : '⌕'));
    const copy = element('span', 'track-copy'); copy.append(element('strong', '', option.label), element('span', '', option.detail)); node.append(copy);
    node.addEventListener('pointerdown', event => event.preventDefault()); node.addEventListener('click', () => chooseOption(index));
    return node;
  });
  if (!match && recent.length) {
    const clear = button('Clear recent searches', 'Clear recent searches', () => { state.searchHistory = []; save(); closeOptions(); }, 'text-button'); nodes.push(clear);
  }
  $('search-options').replaceChildren(...nodes); $('search-options').hidden = !nodes.length;
  $('search').setAttribute('aria-expanded', String(Boolean(nodes.length)));
  if (selectedOption >= 0) $('search').setAttribute('aria-activedescendant', `search-option-${selectedOption}`);
  else $('search').removeAttribute('aria-activedescendant');
}
function chooseOption(index) {
  const option = searchOptions[index]; if (!option) return;
  closeOptions();
  if (option.song) { cancelSearchWork(); notice(''); void player.playQueue([option.song]); renderTracks(true); }
  else { $('search').value = option.query; void search(option.query); }
}
function rememberSearch(query) {
  state.searchHistory = [query, ...(state.searchHistory || []).filter(term => term.toLowerCase() !== query.toLowerCase())].slice(0, 20); save();
}
function inputSearch() {
  cancelSearchWork(); closeOptions();
  const query = $('search').value.trim(), version = queryVersion;
  if (composing) return;
  optionsDismissed = false;
  showOptions(query);
  if (!query) { results = []; searchTitle = lastResultsTitle = 'Start listening'; if (view === 'search') { notice(''); renderTracks(); } return; }
  requestSuggestions(query, version);
  if (query.length < 2 || /^https?:/i.test(query)) return;
  searchTimer = setTimeout(() => { void search(query, false, version); }, 500);
}
async function search(query, remember = true, scheduledVersion) {
  query = query.trim(); if (!query) { inputSearch(); return; }
  if (scheduledVersion !== undefined && scheduledVersion !== queryVersion) return;
  if (scheduledVersion === undefined) { cancelSearchWork(); closeOptions(); }
  const version = queryVersion, wasSearch = view === 'search'; view = 'search'; searchBusy = true;
  searchTitle = `Searching for “${query}”…`; notice(''); renderNavigation(); renderTracks(wasSearch);
  try { const found = await api.search(query); if (version !== queryVersion) return;
    results = found; searchTitle = lastResultsTitle = `Results for “${query}”`;
    if (remember) rememberSearch(query);
    if (found[0] && !player.loading && !player.buffering) void api.warm(found[0]).catch(() => {});
  } catch (error) { if (version === queryVersion) { searchTitle = 'Search unavailable'; notice(error.message); } }
  finally { if (version === queryVersion) { searchBusy = false; renderTracks(); } }
}
$('search-form').addEventListener('submit', event => { event.preventDefault(); if (composing) return; if (selectedOption >= 0 && !$('search-options').hidden) chooseOption(selectedOption); else void search($('search').value); });
$('search').addEventListener('input', inputSearch);
$('search').addEventListener('focus', () => { optionsDismissed = false; showOptions($('search').value); requestSuggestions($('search').value.trim(), queryVersion); });
$('search').addEventListener('compositionstart', () => { composing = true; cancelSearchWork(); closeOptions(); });
$('search').addEventListener('compositionend', () => { composing = false; inputSearch(); });
$('search').addEventListener('keydown', event => {
  if (composing) return;
  if (event.key === 'Escape') { closeOptions(); return; }
  if (['ArrowDown', 'ArrowUp'].includes(event.key) && !$('search-options').hidden && searchOptions.length) {
    event.preventDefault(); selectedOption = (selectedOption + (event.key === 'ArrowDown' ? 1 : -1) + searchOptions.length) % searchOptions.length;
    $('search-options').querySelectorAll('[role=option]').forEach((node, index) => node.setAttribute('aria-selected', String(index === selectedOption)));
    const active = $(`search-option-${selectedOption}`); $('search').setAttribute('aria-activedescendant', active.id); active.scrollIntoView({ block: 'nearest' });
  }
});
document.addEventListener('pointerdown', event => { if (!event.target.closest('.search-box')) closeOptions(); });
document.addEventListener('focusin', event => { if (!event.target.closest('.search-box')) closeOptions(); });
document.addEventListener('keydown', event => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') { event.preventDefault(); $('search').focus(); $('search').select(); } });
function renderDownloads() {
  $('downloads').replaceChildren(...[...activeDownloads.values()].map(item => {
    const row = element('div', 'download-item'); const text = element('span', 'download-copy');
    text.append(element('strong', '', item.track.title), element('span', '', item.status));
    const progress = element('progress'); progress.max = 100;
    if (item.percent !== undefined) progress.value = item.percent; else progress.removeAttribute('value');
    progress.setAttribute('aria-label', `Downloading ${item.track.title}`);
    row.append(text, progress, button('×', `Cancel download of ${item.track.title}`, () => { item.status = 'Cancelling…'; renderDownloads(); void api.cancelDownload(item.track.id); })); return row;
  }));
}
api.onDownloadProgress(details => {
  const item = activeDownloads.get(details.id); if (!item) return;
  item.percent = details.total ? Math.min(100, Math.round(details.received / details.total * 100)) : undefined;
  item.status = details.complete ? 'Adding to Local music…' : `${(details.received / 1048576).toFixed(1)} MB${item.percent === undefined ? '' : ` · ${item.percent}%`}`;
  renderDownloads();
});
async function downloadTrack(track) {
  if (activeDownloads.has(track.id)) return;
  activeDownloads.set(track.id, { track, status: 'Preparing download…' }); renderDownloads();
  try {
    const local = await api.download(track);
    if (local) {
      const index = state.library.findIndex(item => item.id === local.id);
      if (index < 0) state.library.push(local); else state.library[index] = local;
      save(); renderNavigation(); if (view === 'library') renderTracks();
      notice(`Downloaded “${local.title}”. Available in Local music.`);
    } else notice('Download cancelled.');
  } catch (error) { notice(error.message); }
  finally { activeDownloads.delete(track.id); renderDownloads(); }
}
document.querySelectorAll('[data-search]').forEach(node => node.addEventListener('click', () => { $('search').value = node.dataset.search; void search(node.dataset.search); }));
document.querySelectorAll('[data-view]').forEach(node => node.addEventListener('click', () => setView(node.dataset.view)));
$('play-all').addEventListener('click', () => { notice(''); void player.playQueue(shown); });
$('play').addEventListener('click', () => { void player.toggle(); });
$('previous').addEventListener('click', () => { void player.previous(); });
$('next').addEventListener('click', () => { void player.next(); });
$('retry').addEventListener('click', () => { notice(''); player.attempted.clear(); void player.playAt(player.index, true); });
$('like-current').addEventListener('click', () => like(player.current));
$('shuffle').addEventListener('click', () => { player.shuffle = !player.shuffle; player.planned = null; player.warmTarget = null; player.visited.clear(); if (player.current) player.visited.add(player.current.id); void player.warmNext(); renderPlayer(); save(); });
$('repeat').addEventListener('click', () => { player.repeat = ['off', 'all', 'one'][(['off', 'all', 'one'].indexOf(player.repeat) + 1) % 3]; void player.warmNext(); renderPlayer(); save(); });
$('autoplay').addEventListener('change', () => { player.autoplay = $('autoplay').checked; player.attempted.clear(); if (player.autoplay) void player.fill(); renderQueue(); save(); });
$('volume').addEventListener('input', () => { audio.volume = Number($('volume').value); save(); });
$('seek').addEventListener('input', () => { if (Number.isFinite(audio.duration)) audio.currentTime = Number($('seek').value); });
let lastWarmCheck = 0;
function updateTime() {
  const duration = Number.isFinite(audio.duration) ? audio.duration : player.current?.duration || 0;
  $('elapsed').textContent = time(audio.currentTime); $('duration').textContent = time(duration);
  $('seek').max = duration || 100; $('seek').value = audio.currentTime || 0; $('seek').disabled = !Number.isFinite(audio.duration);
  // Long mixes can outlive a signed URL. Refresh the next song near the end.
  if (duration > 0 && duration - audio.currentTime < 45 && !player.loading && performance.now() - lastWarmCheck > 10000) {
    lastWarmCheck = performance.now(); void player.warmNext();
  }
  if ('mediaSession' in navigator && duration > 0 && Number.isFinite(audio.duration)) {
    navigator.mediaSession.setPositionState({ duration, playbackRate: audio.playbackRate, position: Math.min(audio.currentTime, duration) });
  }
}
audio.addEventListener('timeupdate', updateTime); audio.addEventListener('loadedmetadata', updateTime); audio.addEventListener('emptied', updateTime);
async function importMusic(folder) {
  notice('Choose your music…');
  try {
    $('import-files').disabled = true; $('import-folder').disabled = true;
    const tracks = await api.import(folder); const seen = new Set(state.library.map(t => t.id)); let added = 0;
    for (const track of tracks) if (!seen.has(track.id)) { state.library.push(track); seen.add(track.id); added++; }
    notice(tracks.length ? `Added ${added} tracks to your library.` : ''); if (tracks.length) setView('library'); save();
  } catch (error) { notice(error.message); }
  finally { $('import-files').disabled = false; $('import-folder').disabled = false; }
}
$('import-files').addEventListener('click', () => { void importMusic(false); });
$('import-folder').addEventListener('click', () => { void importMusic(true); });
$('new-playlist').addEventListener('click', () => { $('playlist-name').value = ''; $('playlist-dialog').showModal(); $('playlist-name').focus(); });
$('cancel-playlist').addEventListener('click', () => $('playlist-dialog').close());
$('playlist-form').addEventListener('submit', event => {
  event.preventDefault(); const name = $('playlist-name').value.trim(); if (!name) return;
  const playlist = { id: crypto.randomUUID(), name, tracks: [] }; state.playlists.push(playlist);
  $('playlist-dialog').close(); setView(playlist.id); save();
});
$('delete-playlist').addEventListener('click', () => {
  const playlist = state.playlists.find(p => p.id === view);
  if (playlist && confirm(`Delete playlist “${playlist.name}”? Your music files will stay on disk.`)) {
    state.playlists = state.playlists.filter(p => p.id !== view); setView('favourites'); save();
  }
});
document.addEventListener('keydown', event => {
  if (['INPUT', 'SELECT', 'TEXTAREA', 'BUTTON'].includes(event.target.tagName) || $('playlist-dialog').open) return;
  if (event.code === 'Space') { event.preventDefault(); void player.toggle(); }
  if (event.ctrlKey && event.code === 'ArrowRight') { event.preventDefault(); void player.next(); }
  if (event.ctrlKey && event.code === 'ArrowLeft') { event.preventDefault(); void player.previous(); }
});
if ('mediaSession' in navigator) {
  const actions = { play: () => { if (audio.paused) void player.toggle(); }, pause: () => { if (!audio.paused || player.loading) void player.toggle(); },
    nexttrack: () => { void player.next(); }, previoustrack: () => { void player.previous(); },
    seekto: details => { if (Number.isFinite(audio.duration)) audio.currentTime = details.seekTime; },
    seekbackward: details => { audio.currentTime = Math.max(0, audio.currentTime - (details.seekOffset || 10)); },
    seekforward: details => { if (Number.isFinite(audio.duration)) audio.currentTime = Math.min(audio.duration, audio.currentTime + (details.seekOffset || 10)); } };
  for (const [action, handler] of Object.entries(actions)) { try { navigator.mediaSession.setActionHandler(action, handler); } catch { /* Not every platform exposes every media key. */ } }
}
window.addEventListener('beforeunload', () => { clearTimeout(saveTimer); if (ready) void api.save(snapshot()); });
async function init() {
  try {
    const loaded = await api.load(); state = loaded;
    player.queue = loaded.queue || []; player.index = Math.min(loaded.index ?? -1, player.queue.length - 1);
    player.autoplay = loaded.settings.autoplay; player.shuffle = loaded.settings.shuffle; player.repeat = loaded.settings.repeat;
    audio.volume = loaded.settings.volume; $('volume').value = audio.volume; $('autoplay').checked = player.autoplay;
    // A restored queue stays paused. Play resolves a fresh URL rather than an expired stream.
    if (player.current) {
      const originalToggle = player.toggle.bind(player);
      player.toggle = async () => { if (!audio.getAttribute('src') && !player.loading) await player.playAt(player.index); else await originalToggle(); };
    }
    ready = true; renderNavigation(); renderTracks(); renderPlayer(); renderQueue();
    // Resolve and buffer the restored selection without changing paused state.
    if (player.current) void player.warmCurrent();
    if (loaded.startupError) notice(loaded.startupError);
  } catch (error) { notice(`Could not open your library: ${error.message}`); }
}
void init();

function renderUpdateStatus(status) {
  $('update-status').textContent = status.message;
  $('check-updates').disabled = ['unavailable', 'checking', 'downloading', 'ready'].includes(status.status);
}
api.onUpdateStatus(renderUpdateStatus);
void api.updateStatus().then(renderUpdateStatus).catch(() => {});
$('check-updates').addEventListener('click', () => {
  $('check-updates').disabled = true;
  void api.checkUpdates().then(renderUpdateStatus).catch(() => {
    renderUpdateStatus({ status: 'error', message: 'Update check failed. Please retry.' });
  });
});
