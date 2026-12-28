const { test } = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { Updates } = require('../src/updates.cjs');
function fixture(check = async () => null) {
  const updater = new EventEmitter(); updater.checkForUpdates = check;
  const states = []; const timers = []; const cancelled = [];
  const updates = new Updates({ updater, enabled: true, changed: state => states.push(state),
    schedule: (fn, delay) => { timers.push({ fn, delay }); return timers.length; },
    repeat: (fn, delay) => { timers.push({ fn, delay }); return timers.length; }, cancel: id => cancelled.push(id) });
  return { updater, updates, states, timers, cancelled };
}
test('updates download automatically without forcing a playback restart', () => {
  const { updater, updates } = fixture();
  assert.equal(updater.autoDownload, true); assert.equal(updater.autoInstallOnAppQuit, true);
  assert.equal(updater.allowPrerelease, false); assert.equal(updater.allowDowngrade, false);
  updater.emit('update-available', { version: '1.2.0' });
  assert.equal(updates.state.status, 'downloading');
  updater.emit('download-progress', { percent: 51.6 });
  assert.match(updates.state.message, /52%/);
  updater.emit('update-downloaded', { version: '1.2.0' });
  assert.equal(updates.state.status, 'ready'); assert.match(updates.state.message, /choose Quit Timbre/);
});
test('startup delay, six-hour checks and shutdown cleanup', () => {
  const { updates, timers, cancelled } = fixture(); updates.start(); updates.start();
  assert.deepEqual(timers.map(t => t.delay), [15000, 21600000]);
  updates.close(); assert.deepEqual(cancelled, [1, 2]);
});
test('concurrent manual and background checks share one job', async () => {
  let calls = 0, finish;
  const { updates } = fixture(() => { calls++; return new Promise(resolve => { finish = resolve; }); });
  const a = updates.check(), b = updates.check(); assert.equal(a, b);
  finish(null); await a; assert.equal(calls, 1);
});
test('network and download failures are handled, hide secrets and permit retry', async () => {
  let calls = 0;
  const { updates, updater } = fixture(async () => {
    if (++calls === 1) throw new Error('secret token');
    return { downloadPromise: Promise.reject(new Error('secret header')) };
  });
  await updates.check(); assert.equal(updates.state.status, 'error');
  assert.doesNotMatch(updates.state.message, /secret/);
  await updates.check(); assert.equal(calls, 2);
  updater.emit('update-not-available'); assert.equal(updates.state.status, 'current');
});
test('ready download survives later errors and cannot be downloaded again', async () => {
  let calls = 0; const { updates, updater } = fixture(async () => { calls++; });
  updater.emit('update-downloaded', { version: '1.2.0' }); updater.emit('error', new Error('offline'));
  await updates.check(); assert.equal(calls, 0); assert.equal(updates.state.status, 'ready');
});
test('development, smoke tests and missing update access cannot install updates', async () => {
  const updates = new Updates({ enabled: false, unavailable: 'Connect GitHub' });
  updates.start(); await updates.check(); assert.equal(updates.state.status, 'unavailable');
  assert.equal(updates.timers.length, 0);
});
test('the installed app may update without a GitHub token', () => {
  // main.cjs leaves updates off for a private feed until a token is saved.
  assert.equal(require('../update-feed.json').private, false);
});
