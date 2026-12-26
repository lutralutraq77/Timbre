const { test } = require('node:test');
const assert = require('node:assert/strict');
const { Player } = require('../src/player.js');
class Audio extends EventTarget {
  constructor() { super(); this.paused = true; this.currentTime = 0; this.src = ''; this.error = null; }
  async play() { this.dispatchEvent(new Event('loadedmetadata')); this.paused = false; this.dispatchEvent(new Event('play')); }
  pause() { this.paused = true; this.dispatchEvent(new Event('pause')); }
  removeAttribute() { this.src = ''; }
  load() { this.error = null; this.currentTime = 0; }
}
const track = id => ({ id, title: id, kind: 'youtube' });
const tick = () => new Promise(resolve => setImmediate(resolve));
const deferred = () => { let resolve, reject; const promise = new Promise((yes, no) => { resolve = yes; reject = no; }); return { promise, resolve, reject }; };
function setup(options = {}) {
  const errors = [], audio = new Audio();
  const player = new Player({ audio, delay: async () => {}, resolve: async song => `audio:${song.id}`, related: async () => [], report: message => errors.push(message), ...options });
  return { player, audio, errors };
}
test('single-song queue automatically fills and continues when audio ends', async () => {
  const { player, audio } = setup({ related: async () => [track('a'), track('b'), track('b'), track('c')] });
  await player.playQueue([track('a')]); await tick();
  assert.deepEqual(player.queue.map(t => t.id), ['a', 'b', 'c']);
  audio.dispatchEvent(new Event('ended')); await tick();
  assert.equal(player.current.id, 'b'); assert.equal(audio.paused, false);
});
test('end of track waits for a single in-flight recommendation request', async () => {
  const pending = deferred(); let calls = 0;
  const { player, audio } = setup({ related: () => { calls++; return pending.promise; } });
  await player.playQueue([track('a')]);
  const next = player.next(true); assert.equal(calls, 1);
  pending.resolve([track('b')]); await next;
  assert.equal(player.current.id, 'b'); assert.equal(audio.paused, false);
});
test('failed autoplay releases loading state and can be retried', async () => {
  let calls = 0;
  const { player, errors } = setup({ related: async () => { if (++calls === 1) throw new Error('offline'); return [track('b')]; } });
  await player.playQueue([track('a')]); await tick();
  assert.equal(player.filling, null); assert.match(errors[0], /offline/);
  await player.fill(); assert.equal(player.queue.length, 2);
});
test('switching queues ignores stale autoplay results', async () => {
  const pending = deferred();
  const { player } = setup({ related: song => song.id === 'a' ? pending.promise : Promise.resolve([]) });
  await player.playQueue([track('a')]); await player.playQueue([track('x')]);
  pending.resolve([track('b')]); await tick();
  assert.deepEqual(player.queue.map(t => t.id), ['x']);
});
test('a slow stream never replaces a newer song', async () => {
  const pending = deferred();
  const { player, audio } = setup({ resolve: song => song.id === 'a' ? pending.promise : Promise.resolve('audio:b') });
  player.autoplay = false;
  const first = player.playQueue([track('a')]); await player.playQueue([track('b')]);
  pending.resolve('audio:a'); await first;
  assert.equal(audio.src, 'audio:b'); assert.equal(player.current.id, 'b');
});
test('pause during stream resolution does not unexpectedly start audio', async () => {
  const pending = deferred(); const { player, audio } = setup({ resolve: () => pending.promise });
  const first = player.playQueue([track('a')]); await player.toggle();
  pending.resolve('audio:a'); await first; assert.equal(audio.paused, true);
});
test('autoplay off stops at the end without any network requests', async () => {
  let calls = 0; const { player } = setup({ related: async () => { calls++; return []; } });
  player.autoplay = false; await player.playQueue([track('a')]); await player.next(true);
  assert.equal(calls, 0); assert.equal(player.intent, false);
});
test('disabling autoplay discards an in-flight result', async () => {
  const pending = deferred(); const { player } = setup({ related: () => pending.promise });
  await player.playQueue([track('a')]); player.autoplay = false;
  pending.resolve([track('b')]); await tick(); assert.equal(player.queue.length, 1);
});
test('repeat one replays on natural end; next still moves forward', async () => {
  const { player, audio } = setup(); player.repeat = 'one';
  await player.playQueue([track('a'), track('b')]); audio.currentTime = 30;
  await player.next(true); assert.equal(player.current.id, 'a'); assert.equal(audio.currentTime, 0);
  await player.next(false); assert.equal(player.current.id, 'b');
});
test('repeat all wraps the queue', async () => {
  const { player } = setup(); player.repeat = 'all';
  await player.playQueue([track('a'), track('b')], 1); await player.next(true);
  assert.equal(player.current.id, 'a');
});
test('shuffle plays each queued track once before stopping', async () => {
  const { player } = setup(); player.autoplay = false; player.shuffle = true;
  await player.playQueue(['a', 'b', 'c', 'd'].map(track)); const played = [player.current.id];
  for (let n = 0; n < 3; n++) { await player.next(); played.push(player.current.id); }
  assert.equal(new Set(played).size, 4); await player.next(true); assert.equal(player.intent, false);
});
test('removing a queue entry before the current song preserves that song', async () => {
  const { player } = setup(); player.autoplay = false;
  await player.playQueue(['a', 'b', 'c'].map(track), 1); player.remove(0);
  assert.equal(player.current.id, 'b'); assert.equal(player.index, 0);
});
test('stopping invalidates an outstanding stream', async () => {
  const pending = deferred(); const { player, audio } = setup({ resolve: () => pending.promise });
  const start = player.playQueue([track('a')]); player.stop(); pending.resolve('audio:a'); await start;
  assert.equal(audio.src, ''); assert.equal(audio.paused, true);
});
test('the next song is warmed while the current song is playing', async () => {
  const warmed = []; const { player, audio } = setup({ warm: async song => { warmed.push(song.id); return true; } });
  player.autoplay = false; await player.playQueue(['a', 'b', 'c'].map(track)); await player.warmNext();
  assert.deepEqual(warmed, ['b']); assert.equal(audio.src, 'audio:a');
  await player.next(); await player.warmNext(); assert.deepEqual(warmed, ['b', 'c']);
});
test('shuffle actually plays its preloaded choice and replaces removed choices', async () => {
  const warmed = []; const { player } = setup({ warm: async song => { warmed.push(song.id); return true; } });
  player.autoplay = false; player.shuffle = true;
  await player.playQueue(['a', 'b', 'c', 'd'].map(track)); await player.warmNext();
  const planned = player.nextIndex(); assert.equal(player.queue[planned].id, warmed.at(-1));
  player.remove(planned); await player.warmNext(); const expected = warmed.at(-1);
  await player.next(); assert.equal(player.current.id, expected);
});
test('new autoplay recommendations are warmed before the original song ends', async () => {
  const warmed = []; const { player } = setup({ warm: async song => { warmed.push(song.id); return true; }, related: async () => [track('b'), track('c')] });
  await player.playQueue([track('a')]); await tick(); await player.warmNext();
  assert.deepEqual(warmed, ['b']); assert.equal(player.current.id, 'a');
});
test('prefetch failure never interrupts current playback', async () => {
  const { player, audio, errors } = setup({ warm: async () => { throw new Error('offline'); } });
  player.autoplay = false; await player.playQueue(['a', 'b'].map(track)); await player.warmNext();
  assert.equal(audio.paused, false); assert.deepEqual(errors, []);
});
test('long-playing tracks can refresh an aged next-song preload', async () => {
  let calls = 0; const { player } = setup({ warm: async () => { calls++; return true; } });
  player.autoplay = false; await player.playQueue(['a', 'b'].map(track)); await player.warmNext();
  assert.equal(calls, 1); player.warmTarget.expires = 0; await player.warmNext();
  assert.equal(calls, 2); assert.equal(player.current.id, 'a');
});
test('stream rejection refreshes the engine and resumes at the same position', async () => {
  const calls = [], { player, audio } = setup({ resolve: async (song, refresh) => { calls.push(refresh); return `audio:${song.id}`; } });
  player.autoplay = false; await player.playQueue([track('a')]); audio.currentTime = 42;
  audio.error = { code: 2 }; audio.dispatchEvent(new Event('error')); await tick();
  assert.deepEqual(calls, [false, true]); assert.equal(audio.currentTime, 42); assert.equal(audio.paused, false);
});
test('pause while a recovery is delayed prevents an unwanted restart', async () => {
  const pending = deferred(); let calls = 0;
  const { player, audio } = setup({ delay: () => pending.promise, resolve: async () => { calls++; return 'audio:a'; } });
  player.autoplay = false; await player.playQueue([track('a')]);
  audio.error = { code: 2 }; audio.dispatchEvent(new Event('error')); await player.toggle();
  pending.resolve(); await tick();
  assert.equal(calls, 1); assert.equal(audio.paused, true); assert.equal(player.loading, false);
});
test('switching songs invalidates a delayed recovery', async () => {
  const pending = deferred(); const { player, audio } = setup({ delay: () => pending.promise });
  player.autoplay = false; await player.playQueue([track('a')]);
  audio.error = { code: 2 }; audio.dispatchEvent(new Event('error'));
  await player.playQueue([track('b')]); pending.resolve(); await tick();
  assert.equal(player.current.id, 'b'); assert.equal(audio.src, 'audio:b');
});
test('repeated stream failures stop after N-Zik’s three recovery attempts', async () => {
  let calls = 0; const { player, audio } = setup({ resolve: async () => { calls++; return 'audio:a'; } });
  player.autoplay = false; await player.playQueue([track('a')]);
  for (let n = 0; n < 4; n++) { audio.error = { code: 2 }; audio.dispatchEvent(new Event('error')); await tick(); }
  assert.equal(calls, 4); assert.equal(player.intent, false);
});
test('preparing a restored song leaves it paused and does not resolve playback twice', async () => {
  const warmed = [], { player, audio } = setup({ warm: async song => { warmed.push(song.id); return true; }, resolve: async () => assert.fail('background warm must not start playback') });
  player.queue = [track('a')]; player.index = 0;
  assert.equal(await player.warmCurrent(), true);
  assert.deepEqual(warmed, ['a']); assert.equal(audio.paused, true); assert.equal(audio.src, ''); assert.equal(player.intent, false);
});
test('restored-song preload failures do not report errors or change playback intent', async () => {
  const { player, audio, errors } = setup({ warm: async () => { throw new Error('offline'); } });
  player.queue = [track('a')]; player.index = 0;
  assert.equal(await player.warmCurrent(), false);
  assert.deepEqual(errors, []); assert.equal(audio.paused, true); assert.equal(player.intent, false);
});
test('audiobook resumes inside its chapter and stops at the chapter boundary', async () => {
 const {player,audio}=setup();player.autoplay=false;audio.duration=20;
 const chapters=[{id:'book1',kind:'local',book:true,startTime:5,endTime:10,duration:5},{id:'book2',kind:'local',book:true,startTime:10,endTime:15,duration:5}];
 player.positions.book1=7;await player.playQueue(chapters);assert.equal(audio.currentTime,7);
 audio.currentTime=10;audio.dispatchEvent(new Event('timeupdate'));await tick();assert.equal(player.index,1);assert.equal(audio.currentTime,10);
 player.stopAtEnd=true;audio.currentTime=15;audio.dispatchEvent(new Event('timeupdate'));await tick();assert.equal(player.index,1);assert.equal(player.intent,false);assert.equal(audio.paused,true);
});
test('chapter repeat and previous restart at the chapter start', async()=>{
 const {player,audio}=setup();player.autoplay=false;audio.duration=20;await player.playQueue([{id:'chapter',kind:'local',book:true,startTime:5,endTime:10}]);
 audio.currentTime=9;await player.previous();assert.equal(audio.currentTime,5);player.repeat='one';audio.currentTime=10;await player.next(true);assert.equal(audio.currentTime,5);
});
test('live streams are never seeked: Previous changes track and recovery restarts at the live edge', async()=>{
 const {player,audio}=setup();player.autoplay=false;audio.duration=Infinity;await player.playQueue([track('a'),track('live')],1);
 audio.currentTime=40;await player.recover();assert.equal(audio.currentTime,0);assert.equal(player.current.id,'live');
 audio.currentTime=40;await player.previous();assert.equal(player.current.id,'a');
});
test('Play next inserts without interrupting playback, Enqueue appends',async()=>{
 const {player,audio}=setup();player.autoplay=false;await player.playQueue([track('a'),track('b')]);audio.currentTime=12;
 player.enqueue(track('c'));player.playNext(track('d'));
 assert.deepEqual(player.queue.map(t=>t.id),['a','d','b','c']);assert.equal(player.current.id,'a');assert.equal(audio.currentTime,12);assert.equal(audio.paused,false);
 await player.next();assert.equal(player.current.id,'d');
});
test('Play next overrides shuffled preloading, including an already visited song',async()=>{
 const warmed=[];const {player}=setup({warm:async t=>{warmed.push(t.id);return true;}});player.autoplay=false;
 await player.playQueue([track('a'),track('b'),track('c')]);player.shuffle=true;player.nextIndex();player.visited.add('b');player.playNext(track('b'));await tick();
 assert.equal(player.nextIndex(),1);assert.equal(warmed.at(-1),'b');await player.next();assert.equal(player.index,1);
});
test('Play next in an empty queue stays paused and removing it clears its priority',()=>{
 const {player,audio}=setup();player.playNext(track('a'));assert.equal(player.queue[0].id,'a');assert.equal(audio.paused,true);
 player.queue=[track('a'),track('b')];player.index=0;player.playNext(track('c'));player.remove(1);assert.equal(player.nextIndex(),1);assert.equal(player.queue[1].id,'b');
});

test('playback duration overrides bad song metadata and respects chapter bounds',async()=>{
 const {player,audio}=setup();player.autoplay=false;
 await player.playQueue([{...track('duration'),duration:2}]);
 audio.duration=180;audio.currentTime=30;assert.equal(player.duration,180);
 audio.duration=NaN;assert.equal(player.duration,0);
 audio.duration=200;assert.equal(player.duration,200);
 player.queue=[{...track('chapter'),book:true,startTime:30,endTime:90,duration:60}];
 assert.equal(player.duration,60);
});

test('downloaded and online versions of one song are not duplicated by autoplay',async()=>{
 const {player}=setup({related:async()=>[track('a'),track('b')]});
 await player.playQueue([{...track('local:a'),kind:'local',sourceId:'a',downloaded:true}]);await tick();
 assert.deepEqual(player.queue.map(t=>t.id),['local:a','b']);
});
test('duplicate ended events during discovery advance only once',async()=>{
 const pending=deferred();const {player,audio}=setup({related:()=>pending.promise});
 await player.playQueue([track('a')]);audio.dispatchEvent(new Event('ended'));audio.dispatchEvent(new Event('ended'));
 pending.resolve([track('b'),track('c')]);await tick();await tick();assert.equal(player.current.id,'b');
});
test('late ended events after pause do not restart playback',async()=>{
 const {player,audio}=setup();player.autoplay=false;await player.playQueue([track('a'),track('b')]);
 await player.toggle();audio.dispatchEvent(new Event('ended'));await tick();assert.equal(player.current.id,'a');assert.equal(audio.paused,true);
});

test('Android receives the prepared queue and adopts native transitions without reopening audio',async()=>{
 const plans=[];const {player,audio}=setup();audio.setQueuePlan=plan=>plans.push(plan);player.autoplay=false;
 await player.playQueue(['a','b','c'].map(track));
 assert.deepEqual(plans.at(-1).tracks.map(entry=>entry.track.id),['b','c']);
 assert.deepEqual(plans.at(-1).tracks.map(entry=>entry.index),[1,2]);
 let plays=0;audio.play=async()=>{plays++;};audio.src='audio:b';audio.currentTime=0;audio.paused=false;
 audio.nativeTransition={id:'b',index:1,nextIndex:2};audio.dispatchEvent(new Event('nativequeuechange'));
 assert.equal(player.current.id,'b');assert.equal(player.intent,true);assert.equal(plays,0);
 assert.deepEqual(plans.at(-1).tracks.map(entry=>entry.track.id),['c']);
});
test('native queue respects repeat, queue editing, sleep-at-end and audiobook boundaries',async()=>{
 const plans=[];const {player,audio}=setup();audio.setQueuePlan=plan=>plans.push(plan);player.autoplay=false;
 await player.playQueue(['a','b','c'].map(track));player.remove(1);
 assert.deepEqual(plans.at(-1).tracks.map(entry=>entry.track.id),['c']);
 player.repeat='one';player.syncNativeQueue();assert.equal(plans.at(-1).repeat,'one');assert.equal(plans.at(-1).tracks.length,0);
 player.stopAtEnd=true;player.syncNativeQueue();assert.equal(plans.at(-1).repeat,'off');assert.equal(plans.at(-1).tracks.length,0);
 player.stopAtEnd=false;player.repeat='all';await player.playAt(1);
 assert.deepEqual(plans.at(-1).tracks.map(entry=>entry.track.id),['a']);assert.equal(plans.at(-1).repeat,'all');
 await player.playQueue([track('a'),{id:'book',kind:'local',book:true,startTime:5,endTime:10},track('b')]);
 assert.equal(plans.at(-1).tracks.length,0);assert.equal(plans.at(-1).repeat,'off');
});
test('native shuffle plan starts with the same song as manual skip and contains no duplicates',async()=>{
 const plans=[];const {player,audio}=setup();audio.setQueuePlan=plan=>plans.push(plan);player.autoplay=false;player.shuffle=true;
 await player.playQueue(['a','b','c','d'].map(track));const plan=plans.at(-1);
 assert.equal(plan.tracks[0].index,player.nextIndex());assert.equal(new Set(plan.tracks.map(e=>e.index)).size,3);
 player.syncNativeQueue();assert.deepEqual(plans.at(-1),plan);
});
test('native transition survives removal of an earlier queue row and resets stream recovery',async()=>{
 const {player,audio}=setup();audio.setQueuePlan=()=>{};player.autoplay=false;
 await player.playQueue(['a','b','c'].map(track),1);player.remove(0);player.recoveryAttempts=3;
 audio.src='audio:c';audio.paused=false;audio.nativeTransition={id:'c',index:2,nextIndex:-1};
 audio.dispatchEvent(new Event('nativequeuechange'));
 assert.equal(player.current.id,'c');assert.equal(player.index,1);assert.equal(player.recoveryAttempts,0);
});
test('chapter end triggers again on every repeat-one pass',async()=>{
 const {player,audio}=setup();player.autoplay=false;player.repeat='one';audio.duration=20;
 await player.playQueue([{id:'chapter',kind:'local',book:true,startTime:5,endTime:10},{id:'next',kind:'local',book:true,startTime:10,endTime:15}]);
 for(let pass=0;pass<3;pass++){audio.currentTime=7;audio.dispatchEvent(new Event('timeupdate'));audio.currentTime=10.1;audio.dispatchEvent(new Event('timeupdate'));await tick();assert.equal(player.index,0);assert.equal(audio.currentTime,5);}
});
test('Play after the sleep timer stopped at a chapter end starts the next chapter',async()=>{
 const {player,audio}=setup();player.autoplay=false;audio.duration=20;
 await player.playQueue([{id:'one',kind:'local',book:true,startTime:5,endTime:10},{id:'two',kind:'local',book:true,startTime:10,endTime:15}]);
 player.stopAtEnd=true;audio.currentTime=10;audio.dispatchEvent(new Event('timeupdate'));await tick();assert.equal(audio.paused,true);assert.equal(player.index,0);
 await player.toggle();assert.equal(player.index,1);assert.equal(audio.paused,false);
});

test('a hold covers every gap between songs and ends when playback resumes or stops',async()=>{
 const log=[];const {player,audio}=setup();audio.setHold=value=>{if(value!==log.at(-1))log.push(value);};
 const pause=audio.pause.bind(audio);audio.pause=()=>{if(player.index>=0&&player.intent)assert.equal(log.at(-1),true,'held before the player is paused');pause();};
 player.autoplay=false;await player.playQueue([track('a'),track('b')]);assert.deepEqual(log,[true,false]);
 audio.dispatchEvent(new Event('ended'));await tick();assert.equal(player.current.id,'b');assert.deepEqual(log,[true,false,true,false]);
 audio.error={};audio.dispatchEvent(new Event('error'));assert.equal(log.at(-1),true);await tick();await tick();
 assert.equal(player.current.id,'b');assert.equal(audio.paused,false);assert.equal(log.at(-1),false);
 audio.dispatchEvent(new Event('ended'));await tick();assert.equal(player.intent,false);assert.equal(audio.paused,true);assert.equal(log.at(-1),false);
});
test('autoplay skips a song that never plays but a chosen song stops with its error',async()=>{
 const broken=new Set(['b']);const make=()=>setup({resolve:async song=>{if(broken.has(song.id))throw Error('Unavailable');return `audio:${song.id}`;}});
 const auto=make();auto.player.autoplay=false;await auto.player.playQueue([track('a'),track('b'),track('c')]);
 auto.audio.dispatchEvent(new Event('ended'));await tick();await tick();assert.equal(auto.player.current.id,'c');assert.equal(auto.audio.paused,false);assert.match(auto.errors.at(-1),/Skipped b/);
 const chosen=make();chosen.player.autoplay=false;await chosen.player.playQueue([track('b'),track('c')]);
 assert.equal(chosen.player.current.id,'b');assert.equal(chosen.player.intent,false);assert.equal(chosen.errors.at(-1),'Unavailable');
});
test('a song reached by the native queue is retried three times and then skipped',async()=>{
 const {player,audio}=setup();audio.setQueuePlan=()=>{};player.autoplay=false;
 await player.playQueue([track('a'),track('b'),track('c')]);
 audio.src='audio:b';audio.nativeTransition={id:'b',index:1,nextIndex:2};audio.dispatchEvent(new Event('nativequeuechange'));
 for(let i=0;i<4;i++){assert.equal(player.current.id,'b');audio.error={};audio.dispatchEvent(new Event('error'));await tick();await tick();}
 assert.equal(player.current.id,'c');assert.equal(audio.paused,false);
});
test('repeated failures stop instead of running through the whole queue',async()=>{
 let tries=0;const {player,audio}=setup({resolve:async song=>{if(song.id==='0')return 'audio:0';tries++;throw Error('Offline');}});
 player.autoplay=false;await player.playQueue([...Array(20).keys()].map(i=>track(String(i))));
 audio.dispatchEvent(new Event('ended'));for(let i=0;i<20;i++)await tick();
 assert.equal(tries,4);assert.equal(player.intent,false);
});
test('a failed recommendation request at the end of the queue is tried again',async()=>{
 let calls=0;const {player,audio}=setup({related:async()=>{if(++calls<3)throw Error('Offline');return [track('b')];}});
 await player.playQueue([track('a')]);await tick();
 audio.dispatchEvent(new Event('ended'));for(let i=0;i<5;i++)await tick();
 assert.equal(player.current.id,'b');assert.equal(audio.paused,false);
});
test('playback stops cleanly when the connection does not return',async()=>{
 const {player,audio,errors}=setup({delay:async()=>{throw Error('No internet connection');}});
 player.autoplay=false;await player.playQueue([track('a'),track('b')]);
 audio.error={};audio.dispatchEvent(new Event('error'));await tick();
 assert.equal(player.intent,false);assert.equal(player.loading,false);assert.equal(player.current.id,'a');assert.equal(errors.at(-1),'No internet connection');
});
// Moves to the second song the way Android does, with its sound still to come.
const adopt=(audio,id,index)=>{audio.src=`audio:${id}`;audio.paused=false;audio.error=null;audio.nativeTransition={id,index,nextIndex:index+1};audio.dispatchEvent(new Event('waiting'));audio.dispatchEvent(new Event('nativequeuechange'));};
const fail=async(audio,error={})=>{audio.error=error;audio.dispatchEvent(new Event('error'));await tick();await tick();};
test('autoplay leaves a silent song after one more try instead of three',async t=>{
 let now=0,calls=[];t.mock.method(Date,'now',()=>now);
 const {player,audio,errors}=setup({resolve:async(song,refresh)=>{calls.push([song.id,refresh]);return `audio:${song.id}`;}});audio.setQueuePlan=()=>{};player.autoplay=false;
 await player.playQueue(['a','b','c','d'].map(track));audio.dispatchEvent(new Event('playing'));
 now=240000;adopt(audio,'b',1);
 // The next song gets just as long, although the silence is older by then.
 for(const [id,next] of [['b','c'],['c','d']]){
  audio.dispatchEvent(new Event('waiting'));now+=30000;await fail(audio);assert.equal(player.current.id,id);assert.deepEqual(calls.at(-1),[id,true]);
  audio.dispatchEvent(new Event('waiting'));now+=30000;await fail(audio);assert.equal(player.current.id,next);assert.equal(audio.paused,false);
  assert.equal(errors.at(-1),`Skipped ${id}: it could not play.`);
 }
 assert.deepEqual(calls.map(c=>c[0]),['a','b','c','c','d']);
});
test('autoplay leaves a silent song after one try when the next one is already here',async t=>{
 let now=0,arrived=true;t.mock.method(Date,'now',()=>now);const make=async()=>{const s=setup({warm:async()=>arrived});s.audio.setQueuePlan=()=>{};s.player.autoplay=false;await s.player.playQueue(['a','b','c'].map(track));adopt(s.audio,'b',1);await tick();return s;};
 const silent=await make();now+=30000;await fail(silent.audio);assert.equal(silent.player.current.id,'c');assert.equal(silent.audio.paused,false);
 // An address that is refused fails within seconds, and a new one usually works.
 const expired=await make();now+=5000;await fail(expired.audio);assert.equal(expired.player.current.id,'b');assert.equal(expired.audio.paused,false);
 // So does the copy of the silent song itself, if that has arrived in the meantime.
 const copied=await make();now+=30000;await fail(copied.audio,{fetched:true});assert.equal(copied.player.current.id,'b');assert.equal(copied.audio.paused,false);
 arrived=false;const alone=await make();now+=30000;await fail(alone.audio);assert.equal(alone.player.current.id,'b');assert.equal(alone.audio.paused,false);
});
test('a song that Android moved to gets its time from its own first silence',async t=>{
 let now=0;t.mock.method(Date,'now',()=>now);const {player,audio}=setup();audio.setQueuePlan=()=>{};player.autoplay=false;
 await player.playQueue(['a','b','c','d'].map(track));audio.dispatchEvent(new Event('playing'));
 // Skipped from the lock screen while the first song was silent.
 audio.dispatchEvent(new Event('waiting'));now+=60000;adopt(audio,'b',1);now+=30000;await fail(audio);assert.equal(player.current.id,'b');
 // Ready the moment the song before it ended, and silent much later.
 audio.dispatchEvent(new Event('playing'));audio.paused=false;audio.nativeTransition={id:'c',index:2,nextIndex:3};audio.dispatchEvent(new Event('nativequeuechange'));
 now+=120000;audio.dispatchEvent(new Event('waiting'));now+=30000;await fail(audio);assert.equal(player.current.id,'c');assert.equal(audio.paused,false);
});
test('a song that stalls halfway gets its time from the moment the sound stopped',async t=>{
 let now=0;t.mock.method(Date,'now',()=>now);const {player,audio}=setup();player.autoplay=false;
 await player.playQueue(['a','b'].map(track));audio.dispatchEvent(new Event('playing'));audio.pause();await audio.play();
 now=180000;audio.dispatchEvent(new Event('waiting'));now+=30000;await fail(audio);assert.equal(player.current.id,'a');
 audio.dispatchEvent(new Event('playing'));now+=60000;audio.dispatchEvent(new Event('waiting'));
 // A pause in the middle of the silence does not use up that time.
 audio.pause();now+=3600000;await audio.play();now+=30000;await fail(audio);assert.equal(player.current.id,'a');
 now+=30000;await fail(audio);assert.equal(player.current.id,'b');
});
test('a song the listener chose keeps its three tries, however long they take',async t=>{
 let now=0,calls=0;t.mock.method(Date,'now',()=>now);const {player,audio}=setup({resolve:async()=>{calls++;return 'audio:a';}});
 player.autoplay=false;await player.playQueue(['a','b'].map(track));
 for(let i=0;i<4;i++){now+=30000;await fail(audio);}
 assert.equal(calls,4);assert.equal(player.current.id,'a');assert.equal(player.intent,false);
});
test('a silent last song gives way to new recommendations, or to the first song when the queue repeats',async t=>{
 let now=0;t.mock.method(Date,'now',()=>now);
 const stall=async({player,audio},meanwhile=()=>{})=>{audio.dispatchEvent(new Event('playing'));audio.dispatchEvent(new Event('waiting'));for(let i=0;i<2;i++){now+=30000;await fail(audio);}meanwhile();await tick();assert.equal(audio.paused,false);return player.current.id;};
 const more=setup({related:async()=>[track('b')]});await more.player.playQueue([track('a')]);more.player.queue.length=1;more.player.attempted.clear();assert.equal(await stall(more),'b');
 const pending=deferred(),late=setup({related:()=>pending.promise});await late.player.playQueue([track('a')]);assert.equal(await stall(late,()=>pending.resolve([track('b')])),'b');
 const wrap=setup();wrap.player.autoplay=false;wrap.player.repeat='all';await wrap.player.playQueue(['a','b'].map(track),1);assert.equal(await stall(wrap),'a');
 const round=setup();round.player.autoplay=false;round.player.repeat='all';round.player.shuffle=true;await round.player.playQueue(['a','b'].map(track),1);round.player.visited.add('a');assert.equal(await stall(round),'a');
});
test('a stalled song keeps its three tries when there is nothing to go on with',async t=>{
 let now=0;t.mock.method(Date,'now',()=>now);
 const stall=async(tracks,change)=>{let calls=0;const {player,audio,errors}=setup({resolve:async()=>{calls++;return 'audio:a';}});player.autoplay=false;change(player);
  await player.playQueue(tracks);audio.dispatchEvent(new Event('playing'));audio.dispatchEvent(new Event('waiting'));
  for(let i=0;i<4;i++){now+=30000;await fail(audio);}
  assert.equal(calls,4);assert.equal(player.current.id,tracks[0].id);assert.equal(player.intent,false);assert.equal(audio.paused,true);assert.match(errors.at(-1),/could not play/);};
 const pair=['a','b'].map(track);
 await stall([track('a')],()=>{});await stall(pair,player=>{player.repeat='one';});await stall(pair,player=>{player.stopAtEnd=true;});
 // Repeating a single song is not going on with another one, and neither are recommendations that brought nothing new.
 await stall([track('a')],player=>{player.repeat='all';});await stall([track('a')],player=>{player.repeat='all';player.shuffle=true;});await stall([track('a')],player=>{player.autoplay=true;});
 await stall(pair,player=>{player.continueQueue=false;});await stall([{...track('a'),book:true},track('b')],()=>{});
 // The fourth silent song in a row, because the connection is probably at fault.
 const {player,audio}=setup();audio.setQueuePlan=()=>{};player.autoplay=false;await player.playQueue(['a','b','c','d','e','f'].map(track));adopt(audio,'b',1);
 for(const id of ['b','c','d'])for(let i=0;i<2;i++){assert.equal(player.current.id,id);audio.dispatchEvent(new Event('waiting'));now+=30000;await fail(audio);}
 for(let i=0;i<4;i++){assert.equal(player.current.id,'e');assert.equal(player.intent,true);audio.dispatchEvent(new Event('waiting'));now+=30000;await fail(audio);}
 assert.equal(player.current.id,'e');assert.equal(player.intent,false);
});
test('a song whose address keeps failing is left after the same time',async t=>{
 let now=0,tries=0;t.mock.method(Date,'now',()=>now);const {player,audio}=setup({resolve:async song=>{if(song.id==='b'){tries++;now+=25000;}return `audio:${song.id}`;}});
 const play=audio.play.bind(audio);audio.play=async()=>{if(audio.src==='audio:b'){audio.error={code:4};throw Error('Not supported');}return play();};
 player.autoplay=false;await player.playQueue(['a','b','c'].map(track));audio.dispatchEvent(new Event('ended'));for(let i=0;i<10;i++)await tick();
 assert.equal(tries,2);assert.equal(player.current.id,'c');assert.equal(audio.paused,false);
});
test('waiting for a lost connection does not count against the song',async t=>{
 let now=0;t.mock.method(Date,'now',()=>now);const {player,audio}=setup({delay:async()=>{now+=300000;}});audio.setQueuePlan=()=>{};player.autoplay=false;
 await player.playQueue(['a','b','c'].map(track));adopt(audio,'b',1);
 now+=5000;await fail(audio);now+=5000;await fail(audio);assert.equal(player.current.id,'b');assert.equal(audio.paused,false);
});
test('a song that YouTube refuses is not asked for again',async()=>{
 let calls=[];const make=()=>setup({resolve:async song=>{calls.push(song.id);return `audio:${song.id}`;}});
 const auto=make();auto.audio.setQueuePlan=()=>{};auto.player.autoplay=false;await auto.player.playQueue(['a','b','c'].map(track));
 adopt(auto.audio,'b',1);await fail(auto.audio,{message:'Source error',refused:true});
 assert.deepEqual(calls,['a','c']);assert.equal(auto.player.current.id,'c');assert.equal(auto.audio.paused,false);
 calls=[];const chosen=make();chosen.player.autoplay=false;await chosen.player.playQueue(['b','c'].map(track));await fail(chosen.audio,{refused:true});
 assert.deepEqual(calls,['b']);assert.equal(chosen.player.current.id,'b');assert.equal(chosen.player.intent,false);assert.match(chosen.errors.at(-1),/could not play/);
 calls=[];const alone=make();alone.player.autoplay=false;alone.player.repeat='all';await alone.player.playQueue([track('b')]);alone.audio.dispatchEvent(new Event('playing'));await fail(alone.audio,{refused:true});
 assert.deepEqual(calls,['b']);assert.equal(alone.player.intent,false);
 // Unless a copy of it has arrived, which plays without asking.
 calls=[];const copied=make();copied.audio.setQueuePlan=()=>{};copied.player.autoplay=false;await copied.player.playQueue(['a','b','c'].map(track));
 adopt(copied.audio,'b',1);await fail(copied.audio,{refused:true,fetched:true});
 assert.equal(copied.player.current.id,'b');assert.equal(copied.audio.paused,false);
});
test('a next song that could not be fetched is tried again while the current one plays',async()=>{
 const waits=[],warmed=[];const {player,audio,errors}=setup({delay:async ms=>{waits.push(ms);},warm:async song=>{warmed.push(song.id);return warmed.length>=3;}});
 player.autoplay=false;await player.playQueue(['a','b','c'].map(track));for(let i=0;i<20;i++)await tick();
 assert.deepEqual(warmed,['b','b','b']);assert.deepEqual(waits,[5000,10000]);
 assert.equal(player.current.id,'a');assert.equal(audio.paused,false);assert.deepEqual(errors,[]);
});
test('fetching ahead gives up after a while, and at once when the song changes or is paused',async()=>{
 let warmed=[],release;const make=()=>setup({delay:()=>new Promise(resolve=>{release=resolve;}),warm:async song=>{warmed.push(song.id);return false;}});
 const settle=async()=>{for(let i=0;i<5;i++)await tick();};
 const long=make();long.player.autoplay=false;await long.player.playQueue(['a','b'].map(track));
 for(let i=0;i<20;i++){await settle();release();}assert.equal(warmed.length,6);
 // Shortly before the song ends the interface asks once more, which gets the same patience.
 await long.player.lookAhead();for(let i=0;i<20;i++){await settle();release();}assert.equal(warmed.length,12);
 const paused=make();warmed=[];paused.player.autoplay=false;await paused.player.playQueue(['a','b'].map(track));await settle();
 await paused.player.toggle();release();await settle();assert.deepEqual(warmed,['b']);
 const moved=make();warmed=[];moved.player.autoplay=false;await moved.player.playQueue(['a','b','c'].map(track));await settle();
 const old=release;await moved.player.next();await settle();assert.deepEqual(warmed,['b','c']);old();await settle();assert.deepEqual(warmed,['b','c']);
});
test('losing the connection for good while fetching ahead does not disturb the song that plays',async()=>{
 const {player,audio,errors}=setup({delay:async()=>{throw Error('No internet connection');},warm:async()=>false});
 player.autoplay=false;await player.playQueue(['a','b'].map(track));for(let i=0;i<5;i++)await tick();
 assert.equal(player.current.id,'a');assert.equal(player.intent,true);assert.equal(audio.paused,false);assert.deepEqual(errors,[]);
});
test('failed recommendations are asked for again while the song plays, and complained about once',async()=>{
 let calls=0;const warmed=[];const {player,errors}=setup({warm:async song=>{warmed.push(song.id);return true;},related:async()=>{if(++calls<4)throw Error('Offline');return [track('b')];}});
 await player.playQueue([track('a')]);for(let i=0;i<20;i++)await tick();
 assert.equal(calls,4);assert.deepEqual(player.queue.map(t=>t.id),['a','b']);assert.deepEqual(warmed,['b']);assert.deepEqual(errors,['Autoplay: Offline']);
 // Not for ever, also when there is still a song in the queue.
 calls=0;const last=setup({warm:async()=>true,related:async()=>{calls++;throw Error('Offline');}});
 await last.player.playQueue(['a','b'].map(track));for(let i=0;i<60;i++)await tick();assert.equal(calls,6);
});
test('a next song that YouTube refuses is asked for once',async()=>{
 const waits=[],warmed=[];const {player,audio}=setup({delay:async ms=>{waits.push(ms);},warm:async song=>{warmed.push(song.id);return null;}});
 await player.playQueue(['a','b'].map(track));for(let i=0;i<20;i++)await tick();
 assert.equal(await player.lookAhead(),true);assert.deepEqual(warmed,['b']);assert.deepEqual(waits,[]);
 // It is not here either, so losing the current song still allows that one its full time.
 audio.dispatchEvent(new Event('playing'));assert.equal(player.nextIsHere(),false);
});
test('looking ahead neither waits for recommendations nor forgets that the next song is here',async t=>{
 let now=0,answer=async()=>true;t.mock.method(Date,'now',()=>now);const warmed=[],never=()=>new Promise(()=>{});
 const {player,audio}=setup({warm:song=>{warmed.push(song.id);return answer();},related:never});
 await player.playQueue(['a','b'].map(track));audio.dispatchEvent(new Event('playing'));await tick();assert.deepEqual(warmed,['b']);
 answer=never;void player.lookAhead();await tick();assert.deepEqual(warmed,['b','b']);
 audio.dispatchEvent(new Event('waiting'));now+=30000;await fail(audio);assert.equal(player.current.id,'b');assert.equal(audio.paused,false);
});
test('a repeating queue goes on with its first song if that one is already here',async t=>{
 let now=0;t.mock.method(Date,'now',()=>now);const patience=[],queue=[{...track('a'),kind:'local'},track('b')];
 const make=async()=>{const s=setup({delay:async(ms,limit)=>{patience.push(limit);throw Error('No internet connection');}});s.player.autoplay=false;s.player.repeat='all';await s.player.playQueue(queue,1);s.audio.dispatchEvent(new Event('playing'));s.audio.dispatchEvent(new Event('waiting'));return s;};
 const offline=await make();await fail(offline.audio);assert.deepEqual(patience.splice(0),[10000]);assert.equal(offline.player.current.id,'a');assert.equal(offline.audio.paused,false);
 const silent=await make();now+=30000;await fail(silent.audio);assert.deepEqual(patience,[]);assert.equal(silent.player.current.id,'a');assert.equal(silent.audio.paused,false);
 // An online one is fetched ahead, like any other next song.
 const warmed=[],online=setup({warm:async song=>{warmed.push(song.id);return true;}});online.player.autoplay=false;online.player.repeat='all';
 await online.player.playQueue(['a','b'].map(track),1);await tick();assert.deepEqual(warmed,['a']);
});
test('without a connection autoplay moves on to a song that is already here',async()=>{
 const patience=[];const start=async(next,arrives,{chosen=false,during=()=>{}}={})=>{
  const s=setup({delay:async(ms,limit)=>{if(ms!==1000)return new Promise(()=>{});patience.push(limit);await during(s.player);throw Error('No internet connection');},warm:async song=>song.id==='c'?arrives:false});
  s.audio.setQueuePlan=()=>{};s.player.autoplay=false;
  if(chosen)await s.player.playQueue([track('b'),next]);else{await s.player.playQueue([track('a'),track('b'),next]);adopt(s.audio,'b',1);}
  await tick();await fail(s.audio);await tick();return s;
 };
 const saved={...track('c'),kind:'local'},never=new Promise(()=>{});
 for(const [next,arrives]of [[saved,false],[track('c'),true]]){const {player,audio}=await start(next,arrives);assert.equal(player.current.id,'c');assert.equal(audio.paused,false);}
 // It waits only seconds when there is something else to play, and the usual minutes when there is not.
 assert.deepEqual(patience.splice(0),[10000,10000]);
 for(const arrives of [false,never]){const {player,errors}=await start(track('c'),arrives);assert.equal(player.current.id,'b');assert.equal(player.intent,false);assert.equal(errors.at(-1),'No internet connection');}
 const chosen=await start(saved,false,{chosen:true});assert.equal(chosen.player.current.id,'b');assert.equal(chosen.player.intent,false);
 assert.deepEqual(patience.splice(0),[undefined,undefined,undefined]);
 // The listener paused, or picked another song, in the meantime.
 const paused=await start(saved,false,{during:player=>player.toggle()});assert.equal(paused.player.current.id,'b');assert.equal(paused.audio.paused,true);assert.equal(paused.player.intent,false);
 const moved=await start(saved,false,{during:player=>player.playAt(0)});assert.equal(moved.player.current.id,'a');assert.equal(moved.player.intent,true);assert.equal(moved.audio.paused,false);
});
test('a song that was given up can be started again, also from the lock screen',async()=>{
 // Android only passes Play on when its player is paused.
 const calls=[];const {player,audio}=setup({resolve:async(song,refresh)=>{calls.push(refresh);return `audio:${song.id}`;}});player.autoplay=false;
 await player.playQueue([track('a')]);await fail(audio,{refused:true});assert.equal(player.intent,false);assert.equal(audio.paused,true);
 await player.toggle();assert.deepEqual(calls,[false,true]);assert.equal(player.intent,true);assert.equal(audio.paused,false);
});
test('a song that fails again before it has loaded still goes on where it stopped',async()=>{
 const {player,audio}=setup();audio.setQueuePlan=()=>{};player.autoplay=false;await player.playQueue(['a','b'].map(track));audio.currentTime=42;
 // Android reports a song that does not load later, when play has long returned.
 audio.play=async()=>{audio.paused=false;};
 for(const tries of [1,2]){await fail(audio);assert.equal(player.recoveryAttempts,tries);assert.equal(audio.currentTime,0);}
 audio.dispatchEvent(new Event('loadedmetadata'));assert.equal(audio.currentTime,42);
 // Back to the beginning, and it fails once more.
 audio.currentTime=0;await fail(audio);audio.dispatchEvent(new Event('loadedmetadata'));assert.equal(audio.currentTime,0);
 // Moved while it was not loading.
 await player.playAt(0);audio.currentTime=42;await fail(audio);audio.currentTime=100;await fail(audio);audio.dispatchEvent(new Event('loadedmetadata'));assert.equal(audio.currentTime,100);
 // The next song starts at its own beginning, also if this one had not loaded yet.
 await player.playAt(0);audio.currentTime=42;await fail(audio);adopt(audio,'b',1);audio.currentTime=0;await fail(audio);
 assert.equal(player.current.id,'b');audio.dispatchEvent(new Event('loadedmetadata'));assert.equal(audio.currentTime,0);
});
