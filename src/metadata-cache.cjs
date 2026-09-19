const { stat } = require('node:fs/promises');

// Cache only successful reads, keyed by file identity and modification metadata.
// Keep process concurrency bounded across simultaneous imports and downloads.
class MetadataCache {
  constructor(read, { inspect = stat, limit = 256, concurrency = 2 } = {}) {
    Object.assign(this, { read, inspect, limit, concurrency });
    this.cache = new Map(); this.pending = new Map(); this.active = 0; this.waiters = [];
  }
  async run(file) {
    if (this.active >= this.concurrency) await new Promise(resolve => this.waiters.push(resolve));
    else this.active++;
    try { return await this.read(file); }
    finally { const next = this.waiters.shift(); if (next) next(); else this.active--; }
  }
  async get(file) {
    const info = await this.inspect(file);
    const signature = [info.dev, info.ino, info.size, info.mtimeMs, info.ctimeMs].join(':');
    const cached = this.cache.get(file);
    if (cached?.signature === signature) {
      this.cache.delete(file); this.cache.set(file, cached);
      return structuredClone(cached.value);
    }
    const key = JSON.stringify([file, signature]);
    if (!this.pending.has(key)) {
      const job = this.run(file).then(value => {
        this.cache.delete(file); this.cache.set(file, { signature, value });
        while (this.cache.size > this.limit) this.cache.delete(this.cache.keys().next().value);
        return value;
      }).finally(() => this.pending.delete(key));
      this.pending.set(key, job);
    }
    return structuredClone(await this.pending.get(key));
  }
}
module.exports = { MetadataCache };
