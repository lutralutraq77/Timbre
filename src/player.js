/* Musical playback state machine. GPL-3.0-only. */
(function (root) {
  // How long autoplay tries to get sound from a song before it moves on, and how long when the song
  // after it is already here.
  const PATIENCE = 40000, PATIENCE_WITH_NEXT = 10000;
  // Waits before another try when the next song, or recommendations for it, could not be fetched.
  const AHEAD_WAITS = [5000, 10000, 20000, 40000, 60000];
  class Player {
    constructor({ audio, resolve, related, warm = null, changed = () => {}, report = () => {}, delay = ms => new Promise(resolve => setTimeout(resolve, ms)) }) {
      Object.assign(this, { audio, resolve, related, warm, changed, report, delay });
      this.changed = () => { this.syncHold(); this.syncNativeQueue(); changed(); };
      this.continued = false; this.skips = 0; this.silentSince = null; this.retryingAhead = null;
      this.recoveryAttempts = 0; this.restorePosition = null; this.unrestored = null; this.stopAtEnd = false; this.continueQueue = true; this.positions = {}; this.chapterEnding = -1;
      this.queue = []; this.index = -1; this.generation = 0; this.loadVersion = 0;
      this.autoplay = true; this.repeat = 'off'; this.shuffle = false;
      this.loading = false; this.filling = null; this.attempted = new Set();
      this.visited = new Set(); this.intent = false; this.waitingAtEnd = false;
      this.planned = null; this.warmTarget = null; this.warmTask = null; this.buffering = false;
      audio.addEventListener('nativequeuechange', () => this.adoptNativeTrack());
      audio.addEventListener('ended', () => { if(this.intent&&!this.loading)void this.next(true); });
      audio.addEventListener('timeupdate', () => {
        // Leaving the end (repeat one, previous, seeking) arms the chapter boundary again.
        if (this.current?.endTime > 0 && audio.currentTime < this.current.endTime - 0.25) this.chapterEnding = -1;
        if (this.current?.endTime > 0 && audio.currentTime >= this.current.endTime && !this.loading && this.intent && this.chapterEnding !== this.loadVersion) { this.chapterEnding = this.loadVersion; this.audio.setHold?.(true); audio.pause(); void this.next(true); }
      });
      audio.addEventListener('loadedmetadata', () => this.changed());
      audio.addEventListener('durationchange', () => this.changed());
      audio.addEventListener('play', () => {
        // Resumed after a pause in the middle of a silence, which starts counting again.
        if (this.silentSince !== null && !this.loading) this.silentSince = Date.now();
        this.changed();
      });
      audio.addEventListener('pause', () => this.changed());
      audio.addEventListener('waiting', () => { this.buffering = true; this.silentSince = this.silentSince ?? Date.now(); this.changed(); });
      audio.addEventListener('playing', () => { this.buffering = false; this.continued = true; this.skips = 0; this.silentSince = null; this.changed(); });
      audio.addEventListener('error', () => {
        if (!this.loading && audio.error) this.playbackFailed();
      });
    }
    get current() { return this.queue[this.index] || null; }
    // Between two songs nothing is playing, and Android may stop an app that looks idle.
    // The hold tells it that playback is about to continue.
    syncHold() { this.audio.setHold?.(this.intent && (this.loading || this.waitingAtEnd)); }
    // Another try helps after a lost connection or an expired address, and works for sure when a copy of
    // the song was fetched meanwhile. It does not help when YouTube refuses the song, and with another
    // song to go on with, one that stays silent should not keep the listener waiting for minutes.
    get canRecover() {
      const { refused, fetched } = this.audio.error || {};
      if (this.current?.kind !== 'youtube' || this.recoveryAttempts >= 3 || (refused && !fetched)) return false;
      if (!this.canSkip || this.silentSince === null || fetched) return true;
      return Date.now() - this.silentSince < (this.nextIsHere() ? PATIENCE_WITH_NEXT : PATIENCE);
    }
    playbackFailed() {
      const message = 'This track could not play. Try Retry, or choose another song.';
      if (!this.intent) this.giveUp(message);
      else if (this.canRecover) void this.recover();
      else void this.skipUnplayable(message);
    }
    // The pause matters on Android: its lock screen only starts a player that is not already meant to play.
    giveUp(message) { this.intent = false; this.loading = false; this.waitingAtEnd = false; this.audio.pause(); this.report(message); this.changed(); }
    // Autoplay moves past a song that cannot play. A song the listener just chose stops with an
    // explanation instead, and so does a run of failures, which means the connection is at fault.
    get canSkip() {
      if (!this.current || !this.continued || this.skips >= 3 || this.repeat === 'one' || this.current.book || this.stopAtEnd || !this.continueQueue) return false;
      if (this.following() >= 0) return true;
      // Nothing is chosen yet, but a shuffled queue can start over, or recommendations can still come.
      if (this.repeat === 'all') return this.shuffle && this.queue.length > 1;
      return this.autoplay && (!!this.filling || !this.attempted.has(this.current.id));
    }
    async skipUnplayable(message) {
      if (!this.canSkip) { this.giveUp(message); return; }
      this.skips++;
      this.report(`Skipped ${this.current.title || 'a song'}: it could not play.`);
      await this.next(true);
    }
    // Android owns prepared music transitions, including while the WebView is suspended.
    // Other audio implementations keep the existing HTMLAudio/JavaScript queue behavior.
    syncNativeQueue() {
      if (!this.audio.setQueuePlan || !this.current || this.loading || !this.audio.src) return;
      const canContinue = !this.stopAtEnd && this.continueQueue && !this.current.book;
      let indices = [];
      if (canContinue && this.repeat !== 'one') {
        if (this.shuffle) {
          const next = this.nextIndex();
          indices = this.queue.map((_, i) => i).filter(i => i !== this.index && !this.visited.has(this.queue[i].id));
          if (!indices.length && this.repeat === 'all') indices = this.queue.map((_, i) => i).filter(i => i !== this.index);
          // Keep the same next choice as the UI/manual skip, then shuffle the remainder once.
          const rest = indices.filter(i => i !== next);
          const key = `${this.generation}:${this.index}:${next}:${rest.join(',')}`;
          if (this.nativeShuffleKey !== key) {
            for (let i = rest.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [rest[i], rest[j]] = [rest[j], rest[i]]; }
            this.nativeShuffleKey = key; this.nativeShuffleOrder = rest;
          }
          indices = [...(next >= 0 ? [next] : []), ...this.nativeShuffleOrder];
        } else {
          indices = this.queue.map((_, i) => i).slice(this.index + 1);
          if (this.repeat === 'all') indices.push(...this.queue.map((_, i) => i).slice(0, this.index));
        }
      }
      // Chapter bounds remain controlled by the existing audiobook path.
      const book = indices.findIndex(i => this.queue[i].book);
      if (book >= 0) indices = indices.slice(0, book);
      this.audio.setQueuePlan({
        currentIndex: this.index,
        tracks: indices.map(index => ({ index, track: this.queue[index] })),
        repeat: canContinue && book < 0 ? this.repeat : 'off',
      });
    }
    adoptNativeTrack() {
      const transition = this.audio.nativeTransition;
      if (!transition) return;
      // A preceding row may have been removed while the native event was in flight.
      const index = this.queue[transition.index]?.id === transition.id
        ? transition.index : this.queue.findIndex(track => track.id === transition.id);
      if (index < 0) return;
      this.loadVersion++; this.index = index; this.recoveryAttempts = 0; this.continued = true;
      this.silentSince = this.buffering ? Date.now() : null;
      this.loading = false; this.waitingAtEnd = false; this.buffering = false;
      this.intent = !this.audio.paused; this.visited.add(this.current.id);
      this.planned = this.queue[transition.nextIndex]
        ? { from: this.current, track: this.queue[transition.nextIndex], explicit: true } : null;
      this.changed();
      if (this.intent) { void this.fill(); void this.warmNext(); }
    }
    get duration() {
      const track = this.current;
      if (!track) return 0;
      // A chapter's bounds stay relative to the chapter, not the whole audio file.
      if (track.endTime > (track.startTime || 0)) return track.endTime - (track.startTime || 0);
      const native = this.audio.duration;
      const duration = this.audio.src && Number.isFinite(native) && native > 0 ? native : Number(track.duration) || 0;
      // An expired estimate must not leave a still-playing stream pinned at 100%.
      return this.audio.currentTime > duration + 0.5 ? 0 : Math.max(0, duration);
    }
    async playQueue(tracks, index = 0) {
      this.generation++; this.filling = null; this.attempted.clear(); this.visited.clear();
      this.planned = null; this.warmTarget = null;
      this.waitingAtEnd = false; this.queue = [...tracks];
      if (!tracks.length) { this.stop(); return; }
      await this.playAt(Math.max(0, Math.min(index, tracks.length - 1)));
    }
    async playAt(index, refresh = false, recoveryPosition = null, continued = false) {
      if (!this.queue[index]) return;
      const version = ++this.loadVersion;
      if (recoveryPosition === null) { this.recoveryAttempts = 0; this.silentSince = Date.now(); this.continued = continued; if (!continued) this.skips = 0; }
      if (this.restorePosition) this.audio.removeEventListener('loadedmetadata', this.restorePosition);
      this.restorePosition = null;
      let recoverAfterLoad = false, failure = null;
      this.index = index; this.intent = true; this.loading = true; this.waitingAtEnd = false; this.buffering = false;
      // Hold first: a pause without one lets Android take the app out of the foreground.
      this.syncHold();
      this.audio.pause(); this.audio.removeAttribute('src'); this.audio.load();
      this.visited.add(this.current.id); this.changed();
      try {
        const source = await this.resolve(this.current, refresh);
        if (version !== this.loadVersion) return;
        const position = recoveryPosition ?? (this.current.book ? this.positions[this.current.id] : 0) ?? 0;
        const initialPosition = this.current.endTime && position >= this.current.endTime - 0.5 ? (this.current.startTime || 0) : Math.max(this.current.startTime || 0, position);
        if (initialPosition > 0) {
          const restore = () => {
            if (version !== this.loadVersion) return;
            const duration = this.audio.duration;
            // A live stream cannot seek; asking it to would wait forever.
            if (duration !== Infinity) this.audio.currentTime = Number.isFinite(duration) ? Math.min(initialPosition, Math.max(0, duration - 0.05)) : initialPosition;
            this.restorePosition = null; this.unrestored = null;
          };
          this.unrestored = { version, position: initialPosition };
          this.restorePosition = restore; this.audio.addEventListener('loadedmetadata', restore, { once: true });
        }
        this.audio.src = source;
        if (this.intent) await this.audio.play();
        if (version !== this.loadVersion) return;
        if (recoveryPosition !== null && this.intent) this.report('');
      } catch (error) {
        if (version === this.loadVersion) {
          recoverAfterLoad = this.intent && this.audio.error && this.canRecover;
          if (!recoverAfterLoad) { if (this.intent && this.continued) failure = error; else { this.intent = false; this.report(error.message); } }
        }
      } finally {
        if (version === this.loadVersion) { this.loading = false; this.changed(); }
      }
      if (version === this.loadVersion && recoverAfterLoad) { await this.recover(recoveryPosition); return; }
      if (version === this.loadVersion && failure) { await this.skipUnplayable(failure.message); return; }
      // A failure this quick was reported while the song still counted as loading.
      if (version === this.loadVersion && this.intent && this.audio.error) { this.playbackFailed(); return; }
      if (version === this.loadVersion && this.intent) { void this.fill(); void this.warmNext(); }
    }
    async recover(position = null) {
      if (this.loading || !this.intent || this.current?.kind !== 'youtube' || this.recoveryAttempts >= 3) return;
      const version = this.loadVersion;
      // When the last try failed before the song had loaded, the player is at the start, not where the song
      // stopped. Unless the listener has moved it since.
      const stopped = this.unrestored?.version === version ? this.unrestored.position : 0;
      position = position ?? ((Number.isFinite(this.audio.currentTime) && this.audio.currentTime) || stopped);
      this.recoveryAttempts++; this.loading = true; this.syncHold(); this.audio.pause(); this.changed();
      this.report('Refreshing the audio stream…');
      // The wait itself fails when the connection stays away. Then a song that is already here can play instead.
      const detour = this.canSkip && this.nextIsHere(), started = Date.now();
      try { await this.delay(1000, detour ? PATIENCE_WITH_NEXT : undefined); }
      catch (error) {
        if (version !== this.loadVersion) return;
        if (detour && this.intent) await this.skipUnplayable(error.message); else this.giveUp(error.message);
        return;
      }
      if (version !== this.loadVersion) return;
      // Time without a connection does not count against the song.
      this.silentSince = (this.silentSince ?? started) + Date.now() - started;
      if (!this.intent) { this.loading = false; this.changed(); return; }
      await this.playAt(this.index, true, position);
    }
    playNext(track) {
      const queued = { ...track };
      this.queue.splice(this.current ? this.index + 1 : 0, 0, queued);
      this.planned = { from: this.current, track: queued, explicit: true };
      this.warmTarget = null; this.changed(); void this.warmNext();
    }
    enqueue(track) { this.queue.push(track); this.changed(); void this.warmNext(); }
    remove(index) {
      if (index === this.index) return;
      this.queue.splice(index, 1); if (index < this.index) this.index--;
      this.changed(); void this.warmNext();
    }
    async toggle() {
      if (!this.current) return;
      if (this.loading || (this.waitingAtEnd && this.audio.paused)) { this.intent = !this.intent; this.changed(); return; }
      if (!this.audio.paused) { this.intent = false; this.audio.pause(); }
      else {
        if (this.audio.error) { await this.playAt(this.index, true); return; }
        // A chapter paused at its end (sleep timer) continues with the next chapter, not the rest of the file.
        if (this.current.endTime > 0 && this.audio.currentTime >= this.current.endTime - 0.05) { delete this.positions[this.current.id]; this.intent = true; await this.next(); return; }
        this.intent = true;
        try { await this.audio.play(); void this.fill(); void this.warmNext(); }
        catch (error) { this.intent = false; this.report(error.message); }
      }
      this.changed();
    }
    stop() {
      this.generation++; this.loadVersion++; this.filling = null;
      if (this.restorePosition) this.audio.removeEventListener('loadedmetadata', this.restorePosition);
      this.restorePosition = null;
      this.intent = false; this.loading = false; this.waitingAtEnd = false;
      this.planned = null; this.warmTarget = null; this.buffering = false;
      this.audio.pause(); this.audio.removeAttribute('src'); this.audio.load(); this.changed();
    }
    nextIndex() {
      if (this.planned?.explicit && this.planned.from === this.current) {
        const index = this.queue.indexOf(this.planned.track);
        if (index >= 0) return index;
      }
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
    // The next song, also when repeat takes the queue back to its start.
    following() {
      const next = this.nextIndex();
      return next < 0 && this.repeat === 'all' && !this.shuffle && this.index > 0 ? 0 : next;
    }
    // Whether the next song can play without a connection.
    nextIsHere() {
      const next = this.queue[this.following()];
      return !!next && (next.kind === 'local' || (this.warmTarget?.track === next && !!this.warmTarget.fetched));
    }
    // Checks that the next song is here, and looks for new ones. False when either failed.
    async lookAhead() {
      if (this.warmTarget && !this.warmTarget.refused) this.warmTarget.expires = 0;
      const filled = this.fill(true);
      if (this.following() < 0) await filled;
      const here = await this.warmNext();
      return await filled !== false && here;
    }
    // That can fail while a phone sleeps, and there is time to try again until the current song ends.
    async retryAhead() {
      const version = this.loadVersion;
      if (this.retryingAhead === version) return;
      this.retryingAhead = version;
      try {
        for (const wait of AHEAD_WAITS) {
          await this.delay(wait);
          if (version !== this.loadVersion || !this.intent || await this.lookAhead()) return;
        }
      } catch {
        // No connection for minutes. The interface looks again shortly before the song ends.
      } finally { if (this.retryingAhead === version) this.retryingAhead = null; }
    }
    warmCurrent() {
      const track = this.current;
      if (!this.warm || !track) return Promise.resolve(false);
      return Promise.resolve().then(() => this.warm(track)).catch(() => false);
    }
    warmNext() {
      if (!this.warm || !this.current || this.repeat === 'one') return Promise.resolve(false);
      const track = this.queue[this.following()];
      if (!track || track.id === this.current.id) return Promise.resolve(false);
      const known = this.warmTarget?.track === track ? this.warmTarget : null;
      if (known?.expires > Date.now()) return this.warmTask;
      const target = { track, expires: Date.now() + 5 * 60 * 1000, fetched: !!known?.fetched };
      this.warmTarget = target;
      this.warmTask = Promise.resolve().then(() => this.warm(track)).catch(() => false).then(ok => {
        // Null means that YouTube refuses the song. It would give the same answer in a minute.
        target.fetched = !!ok; target.refused = ok === null;
        if (!ok && !target.refused && this.warmTarget === target) { this.warmTarget = null; void this.retryAhead(); }
        return !!ok || target.refused;
      });
      return this.warmTask;
    }
    async next(natural = false) {
      if (!this.current || (natural && this.waitingAtEnd)) return;
      if (natural && (this.stopAtEnd || !this.continueQueue)) { this.stopAtEnd = false; this.intent = false; this.audio.pause(); this.changed(); return; }
      if (natural && this.current.book) delete this.positions[this.current.id];
      if (natural && this.repeat === 'one' && this.audio.duration !== Infinity) {
        this.audio.currentTime = this.current.startTime || 0;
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
        for (let attempt = 0; ; attempt++) {
          await this.fill();
          if (generation !== this.generation || version !== this.loadVersion) return;
          // fill() forgets a seed only when its request failed, which is worth another try.
          if (!this.intent || !this.autoplay || attempt >= 2 || this.nextIndex() >= 0 || this.attempted.has(this.current.id)) break;
          try { await this.delay(2000); }
          catch (error) { if (generation === this.generation && version === this.loadVersion) this.giveUp(error.message); return; }
          if (generation !== this.generation || version !== this.loadVersion) return;
        }
        this.waitingAtEnd = false;
        if (!this.intent || !this.autoplay) { this.changed(); return; }
        next = this.nextIndex();
      }
      if (next >= 0) await this.playAt(next, false, null, natural);
      else { this.intent = false; if (natural) this.audio.pause(); this.changed(); }
    }
    async previous() {
      if (this.audio.duration !== Infinity && this.audio.currentTime - (this.current?.startTime || 0) > 3) { this.audio.currentTime = this.current?.startTime || 0; return; }
      if (this.index > 0) await this.playAt(this.index - 1);
    }
    async fill(quiet = false) {
      if (!this.autoplay || this.repeat !== 'off' || !this.current || this.current.book) return;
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
          const identity=track=>track.sourceId||track.id;
          const seen = new Set(this.queue.map(identity));
          let added = 0;
          for (const track of tracks) {
            if (!track.book && !seen.has(identity(track))) { this.queue.push(track); seen.add(identity(track)); added++; }
          }
          if (!added) {
            this.report('No more related songs found. Add songs to the queue or try again.');
          }
        } catch (error) {
          if (generation === this.generation) {
            this.attempted.delete(seed.id);
            if (!quiet) this.report(`Autoplay: ${error.message}`);
            void this.retryAhead();
          }
          return false;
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
