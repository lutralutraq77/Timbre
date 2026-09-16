const { test } = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { PassThrough } = require('node:stream');
const { InnerTubeEngine } = require('../src/innertubex.cjs');
const tick = () => new Promise(resolve => setImmediate(resolve));
function fixture(tokens = null) {
  const children = [], messages = [];
  const engine = new InnerTubeEngine('/tmp', { tokens, spawnProcess: () => {
    const child = new EventEmitter(); child.stdin = new PassThrough(); child.stdout = new PassThrough(); child.stderr = new PassThrough();
    child.kill = () => child.emit('exit', 0);
    child.stdin.on('data', data => messages.push(JSON.parse(data.toString())));
    children.push(child); process.nextTick(() => child.stdout.write('{"type":"ready","engine":"InnerTubeX","version":"v0.6.0"}\n'));
    return child;
  } });
  const reply = value => children.at(-1).stdout.write(`${JSON.stringify(value)}\n`);
  return { engine, children, messages, reply };
}
test('JVM bridge shares startup and routes concurrent extraction results independently', async () => {
  const { engine, children, messages, reply } = fixture();
  const a = engine.extract('dQw4w9WgXcQ'), b = engine.extract('pk9qhimEE-w'); await tick();
  assert.equal(children.length, 1);
  reply({ type: 'result', id: messages[1].id, value: { client: 'b' } });
  reply({ type: 'result', id: messages[0].id, value: { client: 'a' } });
  assert.equal((await a).client, 'a'); assert.equal((await b).client, 'b'); engine.close();
});
test('engine exit rejects pending work and the next request starts a fresh process', async () => {
  const { engine, children, messages, reply } = fixture();
  const first = engine.extract('dQw4w9WgXcQ'); const failure = assert.rejects(first, /stopped/);
  await tick(); children[0].emit('exit', 1); await failure;
  const next = engine.extract('pk9qhimEE-w'); await tick(); assert.equal(children.length, 2);
  reply({ type: 'result', id: messages.at(-1).id, value: {} }); await next; engine.close();
});
test('token requests use the Electron adapter and failures return null without exposing errors', async () => {
  const { engine, messages, reply } = fixture({ get: async () => { throw new Error('private runtime detail'); }, close() {}, invalidate() {} });
  await engine.start(); reply({ type: 'token', id: 'token-1', videoId: 'dQw4w9WgXcQ', visitorData: 'session' }); await tick();
  assert.deepEqual(messages.at(-1), { type: 'tokenResult', id: 'token-1', value: null }); engine.close();
});
test('closing the engine rejects pending requests and prevents further startup', async () => {
  const { engine } = fixture(); const request = engine.extract('dQw4w9WgXcQ');
  const rejection = assert.rejects(request, /closed|stopped/); await tick(); engine.close(); await rejection;
  await assert.rejects(engine.extract('pk9qhimEE-w'), /closed/);
});
test('background preparation is shared and never holds up foreground extraction', async () => {
  const { engine, messages, reply } = fixture();
  const preparation = engine.prepare(); assert.equal(engine.prepare(), preparation);
  const track = engine.extract('dQw4w9WgXcQ'); await tick();
  assert.equal(messages.filter(message => message.type === 'prepare').length, 1);
  const extraction = messages.find(message => message.type === 'extract'); assert.ok(extraction);
  reply({ type: 'result', id: extraction.id, value: { client: 'VISIONOS' } });
  assert.equal((await track).client, 'VISIONOS');
  reply({ type: 'result', id: messages.find(message => message.type === 'prepare').id, value: true });
  await preparation; assert.equal(engine.prepare(), preparation); engine.close();
});
test('failed preparation can retry and a restarted JVM is prepared again', async () => {
  const { engine, messages, children, reply } = fixture();
  const first = engine.prepare(); const failed = assert.rejects(first, /preparation/); await tick();
  reply({ type: 'result', id: messages.at(-1).id, error: 'Background preparation failed.' }); await failed;
  const second = engine.prepare(); await tick(); reply({ type: 'result', id: messages.at(-1).id, value: true }); await second;
  children[0].emit('exit', 0);
  const third = engine.prepare(); await tick(); assert.equal(children.length, 2);
  reply({ type: 'result', id: messages.at(-1).id, value: true }); await third; engine.close();
});
