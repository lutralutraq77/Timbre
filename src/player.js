/* Musical playback state machine. GPL-3.0-only. */
(function (root) {
  class Player {
    constructor({ audio, resolve, related, warm = null, changed = () => {}, report = () => {} }) {
      Object.assign(this, { audio, resolve, related, warm, changed, report });
      this.queue = []; this.index = -1; this.generation = 0; this.loadVersion = 0;
      this.autoplay = true; this.repeat = 'off'; this.shuffle = false;
      this.loading = false; this.filling = null; this.attempted = new Set();
      this.visited = new Set(); this.intent = false; this.waitingAtEnd = false;
      this.planned = null; this.warmTarget = null; this.warmTask = null; this.buffering = false;
      audio.addEventListener('ended', () => { void this.next(true); });
      audio.addEventListener('play', () => this.changed());
      audio.addEventListener('pause', () => this.changed());
      audio.addEventListener('waiting', () => { this.buffering = true; this.changed(); });
      audio.addEventListener('playing', () => { this.buffering = false; this.changed(); });
      audio.addEventListener('error', () => {
        if (!this.loading && audio.error) {
          this.intent = false; this.changed();
          this.report('This track could not play. Try Retry, or choose another song.');
        }
      });
    }
    get current() { return this.queue[this.index] || null; }
    async playQueue(tracks, index = 0) {
      this.generation++; this.filling = null; this.attempted.clear(); this.visited.clear();
      this.planned = null; this.warmTarget = null;
      this.waitingAtEnd = false; this.queue = [...tracks];
      if (!tracks.length) { this.stop(); return; }
      await this.playAt(Math.max(0, Math.min(index, tracks.length - 1)));
    }
    async playAt(index, refresh = false) {
      if (!this.queue[index]) return;
      const version = ++this.loadVersion;
      this.audio.pause(); this.audio.removeAttribute('src'); this.audio.load();
      this.index = index; this.intent = true; this.loading = true; this.waitingAtEnd = false; this.buffering = false;
      this.visited.add(this.current.id); this.changed();
      try {
        const source = await this.resolve(this.current, refresh);
        if (version !== this.loadVersion) return;
        this.audio.src = source;
        if (this.intent) await this.audio.play();
        if (version !== this.loadVersion) return;
      } catch (error) {
        if (version === this.loadVersion) { this.intent = false; this.report(error.message); }
      } finally {
        if (version === this.loadVersion) { this.loading = false; this.changed(); }
      }
      if (version === this.loadVersion && this.intent) { void this.fill(); void this.warmNext(); }
    }
    enqueue(track) { this.queue.push(track); this.changed(); void this.warmNext(); }
    remove(index) {
      if (index === this.index) return;
      this.queue.splice(index, 1); if (index < this.index) this.index--;
      this.changed(); void this.warmNext();
    }
    async toggle() {
      if (!this.current) return;
      if (this.loading) { this.intent = !this.intent; this.changed(); return; }
      if (!this.audio.paused) { this.intent = false; this.audio.pause(); }
      else {
        this.intent = true;
        try { await this.audio.play(); void this.fill(); void this.warmNext(); }
        catch (error) { this.intent = false; this.report(error.message); }
      }
      this.changed();
    }
    stop() {
      this.generation++; this.loadVersion++; this.filling = null;
      this.intent = false; this.loading = false; this.waitingAtEnd = false;
      this.planned = null; this.warmTarget = null; this.buffering = false;
      this.audio.pause(); this.audio.removeAttribute('src'); this.audio.load(); this.changed();
    }
    nextIndex() {
      if (!this.shuffle) return this.index + 1 < this.queue.length ? this.index + 1 : -1;
      const choices = this.queue.map((track, index) => ({ track, index }))
        .filter(({ track, index }) => index !== this.index && !this.visited.has(track.id));
      if (this.planned?.from === this.current) {
        const reserved = choices.find(({ track }) => track === this.planned.track);
        if (reserved) return reserved.index;
      }
      const chosen = choices[Math.floor(Math.random() * choices.length)];
      this.planned = chosen ? { from: this.current, track: chosen.track } : null;
      return chosen?.index ?? -1;
    }
    warmNext() {
      if (!this.warm || !this.current || this.repeat === 'one') return Promise.resolve(false);
      let index = this.nextIndex();
      if (index < 0 && this.repeat === 'all' && !this.shuffle) index = 0;
      const track = this.queue[index];
      if (!track || track.id === this.current.id) return Promise.resolve(false);
      if (this.warmTarget?.track === track && this.warmTarget.expires > Date.now()) return this.warmTask;
      const target = { track, expires: Date.now() + 5 * 60 * 1000 };
      this.warmTarget = target;
      this.warmTask = Promise.resolve().then(() => this.warm(track)).catch(() => false).then(ok => {
        if (!ok && this.warmTarget === target) this.warmTarget = null;
        return ok;
      });
      return this.warmTask;
    }
    async next(natural = false) {
      if (!this.current) return;
      if (natural && this.repeat === 'one') {
        this.audio.currentTime = 0;
        if (this.intent) { try { await this.audio.play(); } catch (e) { this.report(e.message); } }
        return;
      }
      let next = this.nextIndex();
      if (next < 0 && this.repeat === 'all') {
        this.visited.clear(); next = this.shuffle ? this.nextIndex() : 0;
        if (next < 0) next = this.index;
      }
      if (next < 0 && this.autoplay && this.repeat === 'off') {
        this.waitingAtEnd = true;
        const generation = this.generation, version = this.loadVersion;
        await this.fill();
        if (generation !== this.generation || version !== this.loadVersion) return;
        this.waitingAtEnd = false;
        if (!this.intent) return;
        next = this.nextIndex();
      }
      if (next >= 0) await this.playAt(next);
      else { this.intent = false; this.changed(); }
    }
    async previous() {
      if (this.audio.currentTime > 3) { this.audio.currentTime = 0; return; }
      if (this.index > 0) await this.playAt(this.index - 1);
    }
    async fill() {
      if (!this.autoplay || this.repeat !== 'off' || !this.current) return;
      if (this.filling) return this.filling;
      const remaining = this.shuffle
        ? this.queue.filter(track => !this.visited.has(track.id)).length
        : this.queue.length - this.index - 1;
      if (remaining > 2 || this.attempted.has(this.current.id)) return;
      const seed = this.current, generation = this.generation;
      this.attempted.add(seed.id);
      const job = (async () => {
        try {
          const tracks = await this.related(seed);
          if (generation !== this.generation || !this.autoplay || this.repeat !== 'off') return;
          const seen = new Set(this.queue.map(track => track.id));
          let added = 0;
          for (const track of tracks) {
            if (!seen.has(track.id)) { this.queue.push(track); seen.add(track.id); added++; }
          }
          if (!added) {
            this.report('No more related songs found. Add songs to the queue or try again.');
          }
        } catch (error) {
          if (generation === this.generation) {
            this.attempted.delete(seed.id);
            this.report(`Autoplay: ${error.message}`);
          }
        } finally {
          if (generation === this.generation) { this.filling = null; this.changed(); void this.warmNext(); }
        }
      })();
      this.filling = job; this.changed(); return job;
    }
  }
  if (typeof module !== 'undefined') module.exports = { Player };
  else root.MusicalPlayer = Player;
})(globalThis);
