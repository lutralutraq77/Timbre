const fs = require('node:fs/promises');
const path = require('node:path');
const assert = require('node:assert/strict');
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
module.exports = async ({ win, root, localResponse, dialog }) => {
  const run = code => win.webContents.executeJavaScript(code, true);
  const waitFor = async (code, timeout = 15000) => {
    const deadline = Date.now() + timeout;
    while (Date.now() < deadline) { if (await run(code)) return; await sleep(75); }
    console.log('UI state:', await run(`JSON.stringify({ notice: $('notice').textContent, title: searchTitle, focus: document.activeElement?.id, options: searchOptions.map(o=>o.label), hidden: $('search-options').hidden, dismissed: optionsDismissed })`));
    throw new Error(`Timed out: ${code}`);
  };
  const failures = [];
  win.webContents.on('console-message', (_event, details) => { if (details.level === 'error') failures.push(details.message); });
  await waitFor('ready');
  assert.equal(await run('typeof require'), 'undefined');
  assert.equal(await run('typeof window.musical.stream'), 'function');
  assert.equal(await run('state.library.length'), 2);
  assert.equal((await run('api.updateStatus()')).status, 'unavailable');
  assert.equal(await run(`$('check-updates').disabled`), true);
  await run("audio.muted = true; setView('library'); document.querySelector('.track-main').click()");
  await waitFor('!audio.paused && audio.currentTime > 0 && player.index === 0');
  console.log('PASS: local audio decodes and advances in Electron');
  await run('audio.currentTime = audio.duration - 0.12');
  await waitFor('player.index === 1 && !audio.paused && audio.currentTime > 0');
  console.log('PASS: natural end advances to the next song');
  await run("document.getElementById('play').click()");
  await waitFor('audio.paused');
  await run("document.getElementById('play').click()");
  await waitFor('!audio.paused');
  await run("audio.pause(); document.getElementById('like-current').click()");
  await waitFor('state.favourites.length === 1');
  await run("document.getElementById('new-playlist').click(); document.getElementById('playlist-name').value = 'Smoke playlist'; document.getElementById('playlist-form').requestSubmit()");
  assert.equal(await run('state.playlists[0].name'), 'Smoke playlist');
  await run("setView('library'); const select = document.querySelector('.track select'); select.value = state.playlists[0].id; select.dispatchEvent(new Event('change'))");
  assert.equal(await run('state.playlists[0].tracks.length'), 1);
  await run('window.musical.save(snapshot())');
  await win.webContents.reload();
  await waitFor('typeof ready !== "undefined" && ready && state.favourites.length === 1');
  assert.equal(await run('state.playlists[0].tracks.length'), 1);
  assert.equal(await run('audio.paused'), true);
  await run("audio.muted = true; document.getElementById('play').click()");
  await waitFor('!audio.paused && audio.currentTime > 0');
  await run('audio.pause()');
  console.log('PASS: pause/resume, favourites, playlist membership, and paused queue restore');
  const file = path.join(root, 'test-output/first.wav');
  const response = await localResponse(new Request('musical://media/test', { headers: { Range: 'bytes=100-199' } }), file);
  assert.equal(response.status, 206); assert.equal((await response.arrayBuffer()).byteLength, 100);
  const invalid = await localResponse(new Request('musical://media/test', { headers: { Range: 'bytes=999999999-' } }), file);
  assert.equal(invalid.status, 416);
  assert.equal(await run("fetch('musical://app/main.cjs').then(r => r.status)"), 404);
  console.log('PASS: seek range handling and private-source isolation');
  await run("setView('library')"); await sleep(250);
  const image = await win.webContents.capturePage(); await fs.writeFile(path.join(root, 'test-output/musical-library.png'), image.toPNG());
  await run("setView('search')"); await sleep(150);
  await fs.writeFile(path.join(root, 'test-output/musical-home.png'), (await win.webContents.capturePage()).toPNG());
  if (process.argv.includes('--search-download-smoke') || process.argv.includes('--search-smoke')) {
    const searchStart = Date.now();
    await run(`$('search').focus(); $('search').value = 'khru'; $('search').dispatchEvent(new Event('input'));`);
    await waitFor(`searchOptions.some(option => option.query === 'khruangbin') && !$('search-options').hidden`, 20000);
    console.log(`PERFORMANCE: first live suggestions ${Date.now() - searchStart} ms including 200 ms debounce`);
    await run(`$('search').value = 'khr'; $('search').dispatchEvent(new Event('input')); $('search').value = 'khru'; const started = performance.now(); $('search').dispatchEvent(new Event('input')); globalThis.cachedSuggestionTime = performance.now() - started;`);
    assert.ok(await run(`searchOptions.some(option => option.query === 'khruangbin') && !$('search-options').hidden`));
    console.log(`PERFORMANCE: cached suggestions rendered synchronously in ${await run('cachedSuggestionTime')} ms`);
    win.focus();
    await run(`$('play').focus(); $('search').focus()`);
    assert.ok(await run(`searchOptions.some(option => option.query === 'khruangbin') && !$('search-options').hidden`));
    await fs.writeFile(path.join(root, 'test-output/musical-suggestions.png'), (await win.webContents.capturePage()).toPNG());
    await run(`$('search').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true })); $('search-form').requestSubmit();`);
    await waitFor(`!searchBusy && results.length > 0 && searchTitle.includes('khruangbin')`, 15000);
    assert.ok(await run(`state.searchHistory.includes('khruangbin')`));
    console.log(`PASS: live suggestions, arrow-key selection, and song search (${Date.now() - searchStart} ms including typing debounce)`);
    const start = Date.now(); await run(`search('khruangbin')`);
    console.log(`PERFORMANCE: repeated search including rendering ${Date.now() - start} ms`);
    await run(`$('search').value = 'Nina Sim'; $('search').dispatchEvent(new Event('input')); $('search').value = 'Nina Simone'; $('search').dispatchEvent(new Event('input'));`);
    await waitFor(`!searchBusy && results.length > 0 && searchTitle === 'Results for “Nina Simone”'`, 15000);
    await run(`$('search').value = 'new unfinished query'; $('search').dispatchEvent(new Event('input')); $('search').value = ''; $('search').dispatchEvent(new Event('input'));`);
    await sleep(800); assert.equal(await run('results.length'), 0); assert.equal(await run('searchBusy'), false);
    await run(`$('search').dispatchEvent(new CompositionEvent('compositionstart')); $('search').value = 'composing'; $('search').dispatchEvent(new Event('input'));`);
    await sleep(600); assert.equal(await run('searchBusy'), false); assert.equal(await run('results.length'), 0);
    await run(`$('search').dispatchEvent(new CompositionEvent('compositionend')); $('search').value = 'khru'; $('search').dispatchEvent(new Event('input')); $('search').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));`);
    await sleep(1200); assert.equal(await run(`$('search-options').hidden`), true);
    await run(`search('Nina Simone')`);
    console.log('PASS: rapid typing, clear, IME composition, Escape, and cached results');
    if (process.argv.includes('--search-download-smoke')) {
    const nativeSaveDialog = dialog.showSaveDialog; let destination;
    try {
      dialog.showSaveDialog = async () => ({ canceled: true });
      await run('downloadTrack(results[0])'); assert.equal(await run('state.library.length'), 2);
      dialog.showSaveDialog = async (_window, options) => {
        destination = path.join(root, 'test-output', `downloaded-song${path.extname(options.defaultPath)}`);
        return { canceled: false, filePath: destination };
      };
      await run(`globalThis.cancelledTransfer = false;
        globalThis.removeCancelListener = api.onDownloadProgress(details => {
          if (!details.complete && !cancelledTransfer) {
            cancelledTransfer = true;
            document.querySelector('[aria-label^="Cancel download of "]').click();
          }
        });
        void downloadTrack(results[0]);`);
      await waitFor('cancelledTransfer && activeDownloads.size === 0', 75000);
      await run('void removeCancelListener()');
      assert.equal(await run('state.library.length'), 2);
      assert.ok(!(await fs.readdir(path.join(root, 'test-output'))).some(name => name.endsWith('.part')));
      console.log('PASS: cancelling an active transfer removes partial files without importing it');
      await run(`document.querySelector('[aria-label^="Download "]').click()`);
      await waitFor('activeDownloads.size === 0 && state.library.length === 3', 75000);
      assert.ok((await fs.stat(destination)).size > 10000);
      win.webContents.session.enableNetworkEmulation({ offline: true });
      await run(`player.autoplay = false; audio.muted = true; void player.playQueue([state.library.at(-1)]);`);
      await waitFor(`!player.loading && !audio.paused && audio.currentTime > 0 && player.current.kind === 'local'`, 15000);
      await run('audio.pause(); window.musical.save(snapshot())');
      win.webContents.session.disableNetworkEmulation();
      console.log('PASS: native save-dialog cancellation, real download button, local-library import, and downloaded-file playback');
      await sleep(200);
      await fs.writeFile(path.join(root, 'test-output/musical-download.png'), (await win.webContents.capturePage()).toPNG());
    } finally { dialog.showSaveDialog = nativeSaveDialog; win.webContents.session.disableNetworkEmulation(); }
    }
  }
  if (process.argv.includes('--online-smoke')) {
    console.log('Testing live YouTube search and playback…');
    await run("document.getElementById('search').value = 'Khruangbin songs'; document.getElementById('search-form').requestSubmit()");
    await waitFor('!searchBusy', 60000);
    assert.ok(await run('results.length > 0'), 'Live search returns music');
    console.log('PASS: live music search');
    const coldStart = Date.now();
    await run("notice(''); player.autoplay = false; audio.muted = true; void player.playQueue([{id:'dQw4w9WgXcQ', title:'Never Gonna Give You Up', artist:'Rick Astley', kind:'youtube', artwork:'https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg'}])");
    await waitFor('!player.loading && !audio.paused && audio.currentTime > 0', 75000);
    await run('audio.pause()');
    console.log(`PASS: real YouTube audio decodes and plays (muted); cold start ${Date.now() - coldStart} ms`);
    const related = await run('window.musical.related(player.current)');
    assert.ok(related.some(track => track.id !== 'dQw4w9WgXcQ'), 'Live related songs include new music');
    console.log(`PASS: related-song provider returned ${related.length} tracks`);
    await run('player.autoplay = true; player.attempted.clear(); void player.fill()');
    await waitFor('player.queue.length > 1 && !player.filling', 60000);
    assert.equal(await run('player.warmNext()'), true, `Next online track ${await run('player.queue[player.nextIndex()]?.id')} has a real audio start buffer`);
    await run(`globalThis.transitionStarted = 0; globalThis.transitionMs = null;
      audio.addEventListener('ended', () => { transitionStarted = performance.now(); }, { once: true });
      audio.addEventListener('playing', function measureTransition() {
        if (transitionStarted) { transitionMs = performance.now() - transitionStarted; audio.removeEventListener('playing', measureTransition); }
      });
      audio.currentTime = audio.duration - 0.15; void audio.play()`);
    await waitFor('player.index === 1 && !player.loading && !audio.paused && audio.currentTime > 0', 75000);
    await run('audio.pause()');
    console.log('PASS: one online song automatically fills the queue and plays a related song at its end');
    const transitionMs = await run('transitionMs');
    assert.ok(Number.isFinite(transitionMs), 'Measured the actual end-to-playing transition');
    console.log(`PERFORMANCE: prebuffered online transition ${Math.round(transitionMs)} ms`);
    await fs.writeFile(path.join(root, 'test-output/performance.json'), JSON.stringify({ transitionMs, measuredAt: new Date().toISOString() }, null, 2));
    await run('audio.currentTime = Math.min(80, audio.duration - 2); void audio.play()');
    await waitFor('!audio.paused && !player.buffering && audio.currentTime >= 79', 15000);
    await run('audio.pause()');
    console.log('PASS: seeking beyond the preloaded start continues playing');
    if (process.argv.includes('--recovery-smoke')) {
      const song = await run('player.current.id');
      await run('void player.recover()');
      await waitFor('!player.loading && !audio.paused && audio.currentTime >= 78', 150000);
      assert.equal(await run('player.current.id'), song);
      assert.equal(await run('player.recoveryAttempts'), 1);
      await run('audio.pause()');
      console.log('PASS: rejected-stream recovery re-resolves through InnerTubeX and resumes the same song and position');
    }
    await sleep(150);
    await fs.writeFile(path.join(root, 'test-output/musical-search.png'), (await win.webContents.capturePage()).toPNG());
  }
  if (process.argv.includes('--loading-smoke')) {
    await run(`player.stop(); player.queue = [{id:'5Y0da_fSK8I', title:'Loading test', artist:'Test', kind:'youtube'}]; player.index = 0; player.autoplay = false; window.musical.save(snapshot())`);
    win.webContents.reload(); await sleep(200); await waitFor('ready');
    assert.equal(await run('audio.paused && !audio.getAttribute("src") && !player.intent'), true, 'restoring a prepared song must stay paused');
    assert.equal(await run('player.warmCurrent()'), true, 'restored online selection is buffered');
    const start = Date.now();
    await run('audio.muted = true; document.getElementById("play").click()');
    await waitFor('!player.loading && !audio.paused && audio.currentTime > 0', 15000);
    const restoredStartMs = Date.now() - start;
    await run('audio.pause()');
    console.log(`PASS: prepared restored song starts playing in ${restoredStartMs} ms without autoplaying on restore`);
    await fs.writeFile(path.join(root, 'test-output/loading-restored.json'), JSON.stringify({ restoredStartMs }, null, 2));
  }
  // The deliberate private-source 404 above is the only expected console error.
  assert.deepEqual(failures.filter(message => !/404|ERR_FILE_NOT_FOUND/.test(message)), []);
  console.log('Musical Electron integration checks passed.');
};
