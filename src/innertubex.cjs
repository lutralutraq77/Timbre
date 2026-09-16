const { spawn } = require('node:child_process');
const path = require('node:path');
function playbackMessage(error) {
  const reason = /\(([A-Z_]+)\)\.$/.exec(error)?.[1];
  if (reason === 'AGE_RESTRICTED') return 'This song requires age verification. Choose another song.';
  if (reason === 'NETWORK' || reason === 'TIMEOUT') return 'The music service could not be reached. Check your connection and press Retry.';
  if (reason) return 'YouTube could not provide a playable stream for this song. Press Retry or choose another song.';
  return error;
}
class InnerTubeEngine {
  constructor(root, { tokens = null, spawnProcess = spawn } = {}) {
    this.root = root; this.tokens = tokens; this.spawnProcess = spawnProcess;
    this.child = null; this.ready = null; this.preparation = null; this.pending = new Map(); this.sequence = 0; this.closed = false;
  }
  start() {
    if (this.closed) return Promise.reject(new Error('Music backend is closed.'));
    if (this.ready) return this.ready;
    this.ready = new Promise((resolve, reject) => {
      const child = this.spawnProcess(path.join(this.root, '.runtime/java/bin/java'),
        ['-Xmx512m', '-cp', path.join(this.root, 'engine/build/install/lib/*'), 'MainKt'], { stdio: ['pipe', 'pipe', 'pipe'] });
      this.child = child; let buffer = '', settled = false;
      const fail = () => {
        clearTimeout(timer);
        const error = new Error('N-Zik playback engine stopped. Retry, or run scripts/setup.sh if it cannot start.');
        if (this.child !== child) return;
        this.child = null; this.ready = null; this.preparation = null;
        if (!settled) { settled = true; reject(error); }
        for (const request of this.pending.values()) { clearTimeout(request.timer); request.reject(error); }
        this.pending.clear();
      };
      const timer = setTimeout(() => { child.kill(); fail(); }, 20000);
      child.once('error', fail); child.once('exit', fail);
      child.stdin.on('error', () => {});
      child.stderr.on('data', () => {}); // Never surface remote URLs, headers or tokens from runtime diagnostics.
      child.stdout.on('data', chunk => {
        buffer += chunk.toString();
        if (buffer.length > 4 * 1024 * 1024) { child.kill(); fail(); return; }
        let newline;
        while ((newline = buffer.indexOf('\n')) >= 0) {
          const line = buffer.slice(0, newline); buffer = buffer.slice(newline + 1);
          let message; try { message = JSON.parse(line); } catch { continue; }
          if (message.type === 'ready' && message.engine === 'InnerTubeX' && !settled) {
            settled = true; clearTimeout(timer); resolve();
          } else if (message.type === 'token') {
            void Promise.resolve().then(() => this.tokens?.get(message.videoId, message.visitorData)).catch(() => null).then(value => {
              if (this.child === child && !this.closed) this.send({ type: 'tokenResult', id: message.id, value: value || null });
            });
          } else if (message.type === 'invalidateTokens') { this.tokens?.invalidate(); }
          else if (message.type === 'result') {
            const request = this.pending.get(message.id);
            if (!request) continue;
            this.pending.delete(message.id); clearTimeout(request.timer);
            if (message.error) request.reject(new Error(playbackMessage(message.error))); else request.resolve(message.value);
          }
        }
      });
    });
    return this.ready;
  }
  send(message) { this.child?.stdin.write(`${JSON.stringify(message)}\n`); }
  prepare() {
    if (this.closed) return Promise.reject(new Error('Music backend is closed.'));
    if (this.preparation) return this.preparation;
    const job = this.request({ type: 'prepare' }, 35000).catch(error => {
      if (this.preparation === job) this.preparation = null;
      throw error;
    });
    this.preparation = job; return job;
  }
  extract(videoId, refresh = false, excludedClients = []) {
    if (!/^[a-zA-Z0-9_-]{11}$/.test(videoId)) return Promise.reject(new Error('Invalid song.'));
    return this.request({ type: 'extract', videoId, refresh, excludedClients }, 125000);
  }
  async request(message, timeout) {
    await this.start();
    if (this.closed) throw new Error('Music backend is closed.');
    // Background preparation must not consume a foreground extraction slot.
    if (message.type === 'extract' && [...this.pending.values()].filter(job => job.type === 'extract').length >= 6) throw new Error('Several music requests are still loading. Try again in a moment.');
    const id = String(++this.sequence);
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id); this.send({ type: 'cancel', id });
        reject(new Error('The playback engine took too long. Please retry.'));
      }, timeout);
      this.pending.set(id, { resolve, reject, timer, type: message.type });
      this.send({ ...message, id });
    });
  }
  close() {
    this.closed = true; this.tokens?.close(); this.child?.kill();
    for (const request of this.pending.values()) { clearTimeout(request.timer); request.reject(new Error('Music backend is closed.')); }
    this.pending.clear();
  }
}
module.exports = { InnerTubeEngine };
