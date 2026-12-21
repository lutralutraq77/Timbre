const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const { Audical, normalizeUrl, trackFrom } = require('../src/audical.cjs');

const row = (id, extra = {}) => ({ id, title: `Song ${id}`, artist: 'Artist', album: 'Album', duration: 10, format: 'FLAC', added: 1000 + id, has_art: false, ...extra });
// Follows /api/sync/changes in Audical: a paged full copy, then a journal.
async function fixture(t, { rows = [row(1), row(2), row(3)], accessKey = '', pageSize = 2 } = {}) {
  const server = { rows: new Map(rows.map(r => [r.id, r])), log: [], snapshot: 'one', head: 5, token: 'device-token', requests: [], audio: Buffer.from('0123456789'), oldest: 1, onRequest: null };
  const http1 = http.createServer(async (request, response) => {
    const url = new URL(request.url, 'http://x'); let body = ''; for await (const chunk of request) body += chunk;
    server.requests.push({ url, headers: request.headers, method: request.method, body });
    server.onRequest?.(url);
    const send = (status, data) => { response.writeHead(status, { 'Content-Type': 'application/json' }); response.end(JSON.stringify(data)); };
    if (server.redirect) { response.writeHead(302, { Location: server.redirect }); return response.end(); }
    if (accessKey && request.headers['x-muscal-key'] !== accessKey) return send(401, { error: 'unauthorized' });
    if (url.pathname === '/api/pair') return JSON.parse(body).code === 'GOOD' ? send(200, { token: server.token, device: { id: 1 } }) : send(403, { error: 'that pairing code is not valid' });
    if (url.pathname.startsWith('/api/artwork/')) { response.writeHead(200, { 'Content-Type': 'image/png' }); return response.end('png'); }
    if (request.headers.authorization !== `Bearer ${server.token}`) return send(401, { error: 'device not paired', reason: 'not_paired' });
    if (url.pathname === '/api/sync/changes') {
      const since = +url.searchParams.get('since'), after = +url.searchParams.get('after'), started = +url.searchParams.get('started');
      if (!since) {
        const list = [...server.rows.values()].filter(r => r.id > after).slice(0, pageSize), done = list.length < pageSize, head = started >= 0 ? started : server.head;
        return send(200, { full: true, reset: false, snapshot_id: server.snapshot, changes: list.map(track => ({ kind: 'upsert', track })), next_after: list.at(-1)?.id ?? after, done, next_seq: done ? head : 0, head });
      }
      if (since + 1 < server.oldest) return send(200, { reset: true, snapshot_id: server.snapshot, changes: [], next_seq: server.head, head: server.head });
      const log = server.log.filter(c => c.seq > since).slice(0, pageSize);
      return send(200, { reset: false, snapshot_id: server.snapshot, next_seq: log.at(-1)?.seq ?? since, head: server.head,
        changes: log.map(c => server.rows.has(c.id) ? { kind: 'upsert', track: server.rows.get(c.id) } : { kind: 'delete', id: c.id }) });
    }
    if (url.pathname === '/api/stream/1') {
      const match = /^bytes=(\d+)-(\d*)$/.exec(request.headers.range || '');
      const start = match ? +match[1] : 0, end = match?.[2] ? +match[2] : server.audio.length - 1, part = server.audio.subarray(start, end + 1);
      response.writeHead(match ? 206 : 200, { 'Content-Type': 'audio/flac', 'Content-Length': part.length, 'Accept-Ranges': 'bytes', ...(match ? { 'Content-Range': `bytes ${start}-${end}/${server.audio.length}` } : {}) });
      return response.end(part);
    }
    return send(404, { error: 'file is missing from disk' });
  });
  await new Promise(resolve => http1.listen(0, '127.0.0.1', resolve));
  server.url = `http://127.0.0.1:${http1.address().port}`;
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), 'timbre-audical-'));
  t.after(async () => { http1.closeAllConnections(); http1.close(); await fs.rm(directory, { recursive: true, force: true }); });
  server.change = (id, value) => { if (value) server.rows.set(id, value); else server.rows.delete(id); server.log.push({ seq: ++server.head, id }); };
  return { server, directory, client: options => new Audical(directory, options) };
}
const titles = client => client.library().map(t => t.title).sort();

test('server addresses are completed and unsafe ones refused', () => {
  assert.equal(normalizeUrl(' 192.168.1.20 '), 'http://192.168.1.20:8765');
  assert.equal(normalizeUrl('music.local:9000/'), 'http://music.local:9000');
  assert.equal(normalizeUrl('https://music.example.com/audical/'), 'https://music.example.com/audical');
  for (const bad of ['', 'ftp://host', 'http://me:secret@host', 'http://']) assert.throws(() => normalizeUrl(bad));
});
test('pairing sends the code once, copies every page and keeps credentials private', async t => {
  const { server, directory, client } = await fixture(t, { accessKey: 'house' }), audical = client();
  await assert.rejects(audical.connect(server.url, 'GOOD', ''), /access key/);
  await assert.rejects(audical.connect(server.url, 'BAD', 'house'), /pairing code is not valid/);
  assert.equal(audical.state().connected, false);
  await audical.connect(server.url, 'GOOD', 'house', 'Timbre on desk');
  const state = await audical.sync();
  assert.equal(state.error, ''); assert.deepEqual(titles(audical), ['Song 1', 'Song 2', 'Song 3']);
  assert.equal(JSON.stringify(state).includes('device-token'), false); assert.equal(JSON.stringify(state).includes('house'), false);
  assert.equal((await fs.stat(path.join(directory, 'audical.json'))).mode & 0o777, 0o600);
  const again = client(); await again.init();
  assert.equal(again.state().tracks, 3);
  assert.equal(server.requests.filter(r => r.method !== 'GET' && r.url.pathname !== '/api/pair').length, 0);
});
test('later syncs apply additions, edits and deletions only', async t => {
  const { server, client } = await fixture(t), audical = client();
  await audical.connect(server.url, 'GOOD'); await audical.sync();
  server.change(4, row(4)); server.change(1, row(1, { title: 'Renamed' })); server.change(2, null);
  server.requests.length = 0; await audical.sync();
  assert.deepEqual(titles(audical), ['Renamed', 'Song 3', 'Song 4']);
  assert.ok(server.requests.every(r => +r.url.searchParams.get('since') > 0));
});
test('a rotated snapshot, a lost journal or a mid-copy change starts a fresh copy', async t => {
  const { server, client } = await fixture(t), audical = client();
  await audical.connect(server.url, 'GOOD'); await audical.sync();
  server.rows.delete(2); server.snapshot = 'two'; await audical.sync();
  assert.deepEqual(titles(audical), ['Song 1', 'Song 3']);
  server.rows.delete(1); server.head = 90; server.oldest = 80; await audical.sync();
  assert.deepEqual(titles(audical), ['Song 3']);
  server.rows = new Map([5, 6, 7, 8].map(id => [id, row(id)])); server.snapshot = 'three'; let calls = 0;
  server.onRequest = url => { if (url.searchParams.get('since') === '0' && ++calls === 2) server.snapshot = 'four'; };
  await audical.sync();
  assert.deepEqual(titles(audical), ['Song 5', 'Song 6', 'Song 7', 'Song 8']);
});
test('an unreachable server or a revoked device keeps the last library and explains why', async t => {
  const { server, client } = await fixture(t), audical = client();
  await audical.connect(server.url, 'GOOD'); await audical.sync();
  server.token = 'other'; assert.match((await audical.sync()).error, /no longer recognises/);
  assert.equal(audical.state().tracks, 3);
  const offline = client({ fetch: async () => { throw new Error('ECONNREFUSED'); } }); await offline.init();
  assert.match((await offline.sync()).error, /Cannot reach Audical/); assert.equal(offline.state().tracks, 3);
});
test('credentials never follow a redirect', async t => {
  const { server, client } = await fixture(t), other = await fixture(t), audical = client();
  await audical.connect(server.url, 'GOOD', 'house');
  server.redirect = `${other.server.url}/api/sync/changes`;
  assert.match((await audical.sync()).error, /redirects/); assert.equal(other.server.requests.length, 0);
});
test('songs stream by range with the token kept out of the address', async t => {
  const { server, client } = await fixture(t, { rows: [row(1, { has_art: true }), row(2)] }), audical = client();
  await audical.connect(server.url, 'GOOD'); await audical.sync();
  const [first, second] = audical.library();
  const response = await audical.respond(new Request('http://x', { headers: { Range: 'bytes=2-5' } }), first.id);
  assert.equal(response.status, 206); assert.equal(response.headers.get('content-range'), 'bytes 2-5/10'); assert.equal(await response.text(), '2345');
  assert.equal(await audical.prepare(first.id), true);
  await assert.rejects(audical.prepare(second.id), /missing from disk/);
  assert.ok(server.requests.every(r => !r.url.href.includes('device-token')));
  assert.equal((await audical.cover(first.id)).type, 'image/png'); const before = server.requests.length; await audical.cover(first.id); assert.equal(server.requests.length, before);
  assert.deepEqual(audical.related(first.id).map(t => t.id), [second.id]);
});
test('songs from another server or after disconnecting are refused, and local copies removed', async t => {
  const { server, directory, client } = await fixture(t), audical = client();
  await audical.connect(server.url, 'GOOD'); await audical.sync(); const id = audical.library()[0].id;
  await assert.rejects(audical.prepare('audical:000000000000:1'), /different Audical server/);
  await audical.disconnect(); await assert.rejects(audical.prepare(id), /Connect to your Audical server/);
  assert.deepEqual(await fs.readdir(directory), []); assert.equal(audical.state().tracks, 0);
});
test('disconnecting during a sync does not bring the library back', async t => {
  const { server, directory, client } = await fixture(t), audical = client();
  await audical.connect(server.url, 'GOOD'); const job = audical.sync(); await audical.disconnect(); await job;
  assert.equal(audical.state().tracks, 0); assert.deepEqual(await fs.readdir(directory), []);
});
test('unusable server rows are skipped', () => {
  assert.equal(trackFrom('a'.repeat(12), { id: 'x' }), null);
  assert.equal(trackFrom('a'.repeat(12), row(7, { title: null, name: 'file.flac' })).title, 'file.flac');
});
