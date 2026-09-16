// Desktop port of N-Zik's PoTokenGenerator, PoTokenWebView and JavaScriptUtil.
// Original GPL-3.0 code and provenance: vendor/n-zik-playback/README.md.
const { BrowserWindow, session } = require('electron');
const fs = require('node:fs/promises');
const path = require('node:path');
const { randomUUID } = require('node:crypto');
const REQUEST_KEY = 'O43z0dpjhgX20SCx4KAo';
const USER_AGENT = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.3';
function challengeData(raw) {
  const data = typeof raw[1] === 'string'
    ? JSON.parse(Buffer.from(Buffer.from(raw[1].replaceAll('.', '='), 'base64').map(byte => (byte + 97) & 255)).toString()) : raw[0];
  return { messageId: data[0], interpreterJavascript: {
    privateDoNotAccessOrElseSafeScriptWrappedValue: data[1]?.find(value => typeof value === 'string'),
    privateDoNotAccessOrElseTrustedResourceUrlWrappedValue: data[2]?.find(value => typeof value === 'string')
  }, interpreterHash: data[3], program: data[4], globalName: data[5], clientExperimentsStateBlob: data[7] };
}
class NzikTokens {
  constructor(root) { this.root = root; this.window = null; this.chain = Promise.resolve(); this.closed = false; this.expires = 0; this.visitor = null; this.streamingToken = null; this.generation = 0; }
  async service(endpoint, body, signal) {
    const response = await fetch(`https://www.youtube.com/api/jnn/v1/${endpoint}`, {
      method: 'POST', signal, headers: { 'User-Agent': USER_AGENT, Accept: 'application/json', 'Content-Type': 'application/json+protobuf',
        'x-goog-api-key': 'AIzaSyDyT5W0Jh49F30Pqqtyfdf7pDLFKLJoAnw', 'x-user-agent': 'grpc-web-javascript/0.1' }, body: JSON.stringify(body)
    });
    if (!response.ok) { await response.body?.cancel(); throw new Error('Token attestation unavailable.'); }
    const reader = response.body.getReader(); let length = 0; const chunks = [];
    try {
      while (true) { const { value, done } = await reader.read(); if (done) break; length += value.byteLength;
        if (length > 2 * 1024 * 1024) { await reader.cancel(); throw new Error('Attestation response too large.'); }
        chunks.push(Buffer.from(value)); }
    } finally { reader.releaseLock(); }
    return JSON.parse(Buffer.concat(chunks).toString());
  }
  async initialize(signal) {
    const html = await fs.readFile(path.join(this.root, 'vendor/n-zik-playback/po_token.html'), 'utf8');
    signal.throwIfAborted(); if (this.closed) throw new Error('Token provider closed.');
    const partition = session.fromPartition(`musical-attestation-${randomUUID()}`);
    partition.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));
    partition.setPermissionCheckHandler(() => false);
    // N-Zik disables WebView networking. Serve only its bundled HTML with the
    // same YouTube origin; the host handles the two bounded attestation calls.
    partition.protocol.handle('https', request => request.url === 'https://www.youtube.com/'
      ? new Response(html, { headers: { 'Content-Type': 'text/html', 'Content-Security-Policy': "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'" } })
      : new Response(null, { status: 403 }));
    partition.webRequest.onBeforeRequest((details, callback) => callback({ cancel: details.url !== 'https://www.youtube.com/' }));
    const window = new BrowserWindow({ show: false, webPreferences: { session: partition, sandbox: true, contextIsolation: true, nodeIntegration: false, backgroundThrottling: false } });
    this.window = window;
    window.webContents.setUserAgent(USER_AGENT);
    window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
    window.webContents.on('will-navigate', event => event.preventDefault());
    window.webContents.on('will-attach-webview', event => event.preventDefault());
    window.webContents.once('render-process-gone', () => this.invalidate());
    const abort = () => { if (!window.isDestroyed()) window.destroy(); };
    signal.addEventListener('abort', abort, { once: true });
    try {
      await window.loadURL('https://www.youtube.com/');
      const challenge = challengeData(await this.service('Create', [REQUEST_KEY], signal));
      const response = await window.webContents.executeJavaScript(`runBotGuard(${JSON.stringify(challenge)}).then(result => { globalThis.webPoSignalOutput = result.webPoSignalOutput; return result.botguardResponse; })`);
      const integrity = await this.service('GenerateIT', [REQUEST_KEY, response], signal);
      const bytes = Array.from(Buffer.from(integrity[0].replaceAll('.', '='), 'base64'));
      await window.webContents.executeJavaScript(`createPoTokenMinter(globalThis.webPoSignalOutput, new Uint8Array(${JSON.stringify(bytes)}))`);
      this.expires = Date.now() + Math.max(0, Number(integrity[1]) - 600) * 1000;
    } finally { signal.removeEventListener('abort', abort); }
  }
  async mint(identifier) {
    const bytes = await this.window.webContents.executeJavaScript(`obtainPoToken(new TextEncoder().encode(${JSON.stringify(identifier)})).then(value => Array.from(value))`);
    return Buffer.from(bytes).toString('base64').replaceAll('+', '-').replaceAll('/', '_');
  }
  get(videoId, visitorData) {
    if (!/^[a-zA-Z0-9_-]{11}$/.test(videoId) || typeof visitorData !== 'string' || visitorData.length > 8192) return Promise.resolve(null);
    const job = this.chain.catch(() => {}).then(async () => {
      if (this.closed) return null;
      const controller = new AbortController();
      let timer;
      const timeout = new Promise((_, reject) => { timer = setTimeout(() => { controller.abort(); this.invalidate(); reject(new Error('Token generation timed out.')); }, 7500); });
      try {
        return await Promise.race([timeout, (async () => {
          if (!this.window || this.window.isDestroyed() || this.expires <= Date.now() || this.visitor !== visitorData) {
            this.invalidate(); await this.initialize(controller.signal);
            controller.signal.throwIfAborted(); this.visitor = visitorData;
            this.streamingToken = await this.mint(visitorData);
          }
          const streamingDataToken = await this.mint(videoId);
          controller.signal.throwIfAborted();
          return { playerRequestToken: this.streamingToken, streamingDataToken, visitorData };
        })()]);
      } catch { this.invalidate(); return null; }
      finally { clearTimeout(timer); }
    });
    this.chain = job; return job;
  }
  invalidate() { this.generation++; this.expires = 0; this.visitor = null; this.streamingToken = null; const window = this.window; this.window = null; if (window && !window.isDestroyed()) window.destroy(); }
  close() { this.closed = true; this.invalidate(); }
}
module.exports = { NzikTokens, challengeData };
