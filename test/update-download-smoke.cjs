// Real electron-updater download and checksum checks against an isolated local
// feed. Installation targets a disposable copy, never the user's installed app.
const { app } = require('electron');
const fs = require('node:fs/promises');
const path = require('node:path');
const http = require('node:http');
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { AppImageUpdater } = require('electron-updater');
const { Updates } = require('../src/updates.cjs');
const root = path.resolve(__dirname, '..');
app.setPath('userData', path.join(root, 'test-output/update-profile'));
app.whenReady().then(async () => {
  let server;
  try {
    const directory = await fs.mkdtemp(path.join(root, 'test-output/updater-'));
    const artifact = path.join(root, 'dist', `Timbre-${require('../package.json').version}-x86_64.AppImage`);
    const binary = await fs.readFile(artifact);
    const digest = createHash('sha512').update(binary).digest('base64');
    let bad = true;
    server = http.createServer((request, response) => {
      if (request.url.startsWith('/latest-linux.yml')) {
        response.end(`version: 1.1.0\nfiles:\n  - url: Musical-1.1.0-x86_64.AppImage\n    sha512: ${bad ? Buffer.alloc(64).toString('base64') : digest}\n    size: ${binary.length}\n`);
      } else if (request.url.startsWith('/Musical-')) {
        response.setHeader('Content-Length', binary.length); response.end(binary);
      } else { response.statusCode = 404; response.end(); }
    });
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    const current = path.join(directory, 'Musical.AppImage');
    await fs.copyFile(artifact, current); await fs.chmod(current, 0o755);
    process.env.APPIMAGE = current;
    // AppImage post-install invocation must not open a second real player.
    process.env.APPIMAGE_EXTRACT_AND_RUN = '1';
    const config = path.join(directory, 'app-update.yml');
    await fs.writeFile(config, 'updaterCacheDirName: cache\n');
    let quitHandler;
    const adapter = { version: '1.0.0', name: 'Musical-test', isPackaged: true,
      appUpdateConfigPath: config, userDataPath: directory, baseCachePath: directory,
      whenReady: async () => {}, onQuit: fn => { quitHandler = fn; }, quit: () => {}, relaunch: () => {} };
    const updater = new AppImageUpdater(null, adapter);
    const { ElectronHttpExecutor } = require('electron-updater/out/electronHttpExecutor');
    updater.httpExecutor = new ElectronHttpExecutor();
    updater.setFeedURL({ provider: 'generic', url: `http://127.0.0.1:${server.address().port}` });
    updater.disableDifferentialDownload = true;
    let lastError;
    updater.on('error', error => { lastError = error; console.log('Test updater error:', error.message); });
    const updates = new Updates({ updater, enabled: true });
    await updates.check(); assert.equal(updates.state.status, 'error');
    assert.match(lastError.message, /checksum mismatch/i);
    assert.equal(quitHandler, undefined);
    console.log('PASS: corrupt update checksum rejected without installing');
    bad = false;
    await updates.check(); assert.equal(updates.state.status, 'ready');
    assert.equal(typeof quitHandler, 'function');
    assert.equal(createHash('sha512').update(await fs.readFile(updater.installerPath)).digest('base64'), digest);
    console.log('PASS: newer release downloaded and verified by actual electron-updater');
    const previousInode = (await fs.stat(current)).ino;
    const downloadedFile = updater.installerPath;
    quitHandler(0);
    assert.notEqual((await fs.stat(current)).ino, previousInode);
    await assert.rejects(fs.stat(downloadedFile), { code: 'ENOENT' });
    assert.equal(createHash('sha512').update(await fs.readFile(current)).digest('base64'), digest);
    assert.equal(updates.state.status, 'ready');
    console.log('PASS: on-quit installation replaces only the disposable AppImage');
    updates.close();
    await fs.rm(directory, { recursive: true, force: true });
    server.close(); app.exit(0);
  } catch (error) { console.error(error); server?.close(); app.exit(1); }
});
