/* Keeps plays that Last.fm has not accepted yet. Rules follow Audical's core/lastfm.py. GPL-3.0-only. */
const fs = require('node:fs/promises');
const BACKOFF = [60, 300, 900, 3600, 21600].map(s => s * 1000);
// Last.fm refuses plays that are more than two weeks old.
const MAX_AGE = 14 * 86400, LIMIT = 5000;
// Only signing in again can fix these, so the plays wait instead of being dropped.
const CREDENTIAL = new Set([4, 9, 10, 13, 14, 15, 26]);
const TEMPORARY = new Set([8, 11, 16, 29]);
const kindOf = error => CREDENTIAL.has(error?.code) ? 'credentials' : error?.code === undefined || TEMPORARY.has(error.code) ? 'temporary' : 'refused';

class Scrobbles {
  constructor(file, send, { now = Date.now } = {}) { Object.assign(this, { file, send, now }); this.items = []; this.tries = 0; this.next = 0; this.blocked = false; this.writes = Promise.resolve(); }
  async init() {
    try { const items = JSON.parse(await fs.readFile(this.file, 'utf8')); if (Array.isArray(items)) this.items = items.filter(i => i && typeof i.artist === 'string' && typeof i.track === 'string' && Number.isFinite(i.timestamp) && typeof i.user === 'string').slice(-LIMIT); } catch {}
  }
  save() {
    const data = JSON.stringify(this.items);
    this.writes = this.writes.catch(() => {}).then(async () => { await fs.writeFile(this.file + '.tmp', data, { mode: 0o600 }); await fs.rename(this.file + '.tmp', this.file); });
    return this.writes;
  }
  waiting(user) { return this.items.filter(i => i.user === user).length; }
  // Saved before it is sent, so quitting or losing the connection cannot lose the play.
  async add(play) { this.items.push(play); if (this.items.length > LIMIT) this.items.shift(); await this.save().catch(() => {}); return this.flush(play.user, true); }
  retry() { this.tries = 0; this.next = 0; this.blocked = false; }
  // Returns null when everything was sent, or the kind of problem that stopped it.
  flush(user, immediate = false) {
    if (this.running) return this.running;
    if (!user || this.blocked || (!immediate && this.now() < this.next) || !this.waiting(user)) return Promise.resolve(this.blocked ? 'credentials' : null);
    return this.running = this.drain(user).finally(() => { this.running = null; });
  }
  async drain(user) {
    for (;;) {
      const oldest = this.now() / 1000 - MAX_AGE; this.items = this.items.filter(i => i.timestamp > oldest);
      const play = this.items.find(i => i.user === user); if (!play) { this.tries = 0; await this.save().catch(() => {}); return null; }
      try { await this.send(play); this.tries = 0; }
      catch (error) {
        const kind = kindOf(error);
        if (kind !== 'refused') {
          if (kind === 'credentials') this.blocked = true;
          else this.next = this.now() + BACKOFF[Math.min(this.tries++, BACKOFF.length - 1)];
          await this.save().catch(() => {}); return kind;
        }
      }
      this.items = this.items.filter(i => i !== play); await this.save().catch(() => {});
    }
  }
}
module.exports = { Scrobbles, kindOf };
