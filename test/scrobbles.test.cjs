const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { Scrobbles } = require('../src/scrobbles.cjs');
const { Connections } = require('../src/connections.cjs');
const directory = async t => { const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'timbre-fm-')); t.after(() => fs.rm(dir, { recursive: true, force: true })); return dir; };
const START = 1_800_000_000_000, play = (track, ago = 0, user = 'me') => ({ user, artist: 'A', track, album: '', timestamp: START / 1000 - ago });

test('plays survive an outage and a restart, then go out oldest first', async t => {
  const file = path.join(await directory(t), 's.json'); let now = START, online = false; const sent = [];
  const make = () => new Scrobbles(file, async p => { if (!online) throw new Error('offline'); sent.push(p.track); }, { now: () => now });
  const first = make(); await first.init();
  assert.equal(await first.add(play('one', 20)), 'temporary'); assert.equal(await first.add(play('two', 10)), 'temporary');
  assert.equal((await fs.stat(file)).mode & 0o777, 0o600);
  const second = make(); await second.init(); assert.equal(second.waiting('me'), 2); online = true;
  assert.equal(await second.flush('me'), null); assert.deepEqual(sent, ['one', 'two']);
  assert.deepEqual(JSON.parse(await fs.readFile(file, 'utf8')), []);
});
test('retries wait longer each time', async t => {
  let now = START, calls = 0; const s = new Scrobbles(path.join(await directory(t), 's.json'), async () => { calls++; throw new Error('offline'); }, { now: () => now });
  await s.add(play('x')); await s.flush('me'); assert.equal(calls, 1);
  now += 60_000; await s.flush('me'); assert.equal(calls, 2);
  now += 60_000; await s.flush('me'); assert.equal(calls, 2); now += 240_000; await s.flush('me'); assert.equal(calls, 3);
});
test('a rejected sign-in keeps the plays, a rejected play is dropped, old and other accounts stay out', async t => {
  let code = 9; const sent = [], s = new Scrobbles(path.join(await directory(t), 's.json'), async p => { if (code) throw Object.assign(new Error('no'), { code }); sent.push(p.track); }, { now: () => START });
  assert.equal(await s.add(play('x')), 'credentials'); assert.equal(await s.flush('me', true), 'credentials'); assert.equal(s.waiting('me'), 1);
  s.retry(); code = 0; s.items.push(play('old', 15 * 86400), play('theirs', 5, 'other')); await s.flush('me');
  assert.deepEqual(sent, ['x']); assert.equal(s.waiting('other'), 1);
  code = 6; assert.equal(await s.add(play('bad')), null); assert.equal(s.waiting('me'), 0);
});
test('a failed scrobble is shown as waiting and is sent when Last.fm answers again', async t => {
  const real = global.fetch, realNow = Date.now; t.after(() => { global.fetch = real; Date.now = realNow; });
  const requests = []; let answer = () => new Response('<html>', { status: 503 }), now = realNow(); Date.now = () => now;
  global.fetch = async (_url, { body }) => { requests.push(Object.fromEntries(body)); return answer(); };
  const c = new Connections(path.join(await directory(t), 'connections.json'), () => {}); await c.init(); c.config = { apiKey: 'k', apiSecret: 's', session: 'x', username: 'me' };
  const tick = () => c.update({ track: { id: '1', title: 'T', artist: 'A' }, playing: true, elapsed: 0, duration: 60 });
  for (let i = 0; i < 32; i++) { await tick(); now += 1000; }
  assert.equal(c.state().lastfmWaiting, 1); assert.equal(requests.filter(r => r.method === 'track.scrobble').length, 1);
  answer = () => new Response('{"scrobbles":{}}'); now += 61_000; await tick(); await c.scrobbles.running;
  assert.equal(c.state().lastfmWaiting, 0); assert.equal(requests.filter(r => r.method === 'track.scrobble').length, 2);
});
