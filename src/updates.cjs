// The updater is injected so lifecycle and error handling can be tested without
// downloading or replacing the installed application.
class Updates {
  constructor({ updater, enabled, unavailable, changed = () => {}, schedule = setTimeout, repeat = setInterval, cancel = clearTimeout }) {
    this.updater = updater; this.enabled = enabled; this.changed = changed;
    this.schedule = schedule; this.repeat = repeat; this.cancel = cancel;
    this.state = { status: enabled ? 'idle' : 'unavailable', message: enabled ? 'Automatic updates enabled' : unavailable };
    this.job = null; this.timers = [];
    if (!enabled) return;
    updater.autoDownload = true;
    updater.autoInstallOnAppQuit = true;
    updater.allowPrerelease = false;
    updater.allowDowngrade = false;
    // Never log authenticated request headers or raw server error bodies.
    updater.logger = null;
    updater.on('checking-for-update', () => this.set('checking', 'Checking for updates…'));
    updater.on('update-available', info => this.set('downloading', `Downloading Timbre ${info.version}…`));
    updater.on('download-progress', info => this.set('downloading', `Downloading update: ${Math.round(info.percent)}%`));
    updater.on('update-not-available', () => this.set('current', 'Timbre is up to date'));
    updater.on('update-downloaded', info => this.set('ready', `Timbre ${info.version} is ready. It will install when you choose Quit Timbre.`));
    updater.on('error', () => this.failed());
  }
  set(status, message) { this.state = { status, message }; this.changed(this.state); }
  failed() {
    if (this.state.status !== 'ready') this.set('error', 'Could not check or download updates. Check your connection and update access, then retry.');
  }
  check() {
    if (!this.enabled || ['ready', 'downloading'].includes(this.state.status)) return Promise.resolve(this.state);
    if (this.job) return this.job;
    this.job = (async () => {
      try {
        const result = await this.updater.checkForUpdates();
        if (result?.downloadPromise) await result.downloadPromise;
      } catch { this.failed(); }
      return this.state;
    })().finally(() => { this.job = null; });
    return this.job;
  }
  start() {
    if (!this.enabled || this.timers.length) return;
    this.timers = [this.schedule(() => { void this.check(); }, 15000), this.repeat(() => { void this.check(); }, 6 * 60 * 60 * 1000)];
    for (const timer of this.timers) timer?.unref?.();
  }
  close() { for (const timer of this.timers) this.cancel(timer); this.timers = []; }
}
module.exports = { Updates };
