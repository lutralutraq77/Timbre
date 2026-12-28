const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const path=require('node:path');
const {execFileSync}=require('node:child_process');
const root=path.resolve(__dirname,'..');
execFileSync(process.execPath,['scripts/build-android-ui.cjs'],{cwd:root});
const directory=path.join(root,'android/ComposeN-Zik/src/androidMain/assets/timbre');
function bridge(){
 const calls=[],window={TimbreAndroid:{request:raw=>calls.push(JSON.parse(raw))}};
 vm.runInNewContext(fs.readFileSync(path.join(directory,'preload.js'),'utf8'),{window,EventTarget,Event,Response,AbortController,AbortSignal,setTimeout,clearTimeout,console});
 return {window,calls,reply:(call,value)=>window.timbreNativeReply(call.id,{ok:true,value})};
}
test('Android bundles the actual desktop interface, stylesheet and queue state machine',()=>{
 for(const name of ['timbre.js','timbre.css','player.js'])assert.deepEqual(fs.readFileSync(path.join(directory,name)),fs.readFileSync(path.join(root,'src',name)));
 assert.match(fs.readFileSync(path.join(directory,'index.html'),'utf8'),/preload.js.*player.js.*timbre.js/);
});
test('native audio waits for its source, emits playback events and seeks chapter positions',async()=>{
 const {window,calls,reply}=bridge(),audio=window.musicalAudio;
 audio.src='timbre:12345678901';const play=audio.play();
 assert.equal(calls.length,1);assert.equal(calls[0].method,'audio-source');reply(calls[0],null);await new Promise(r=>setImmediate(r));
 assert.equal(calls[1].method,'audio-play');reply(calls[1],null);await play;
 let ended=0;audio.addEventListener('ended',()=>ended++);
 audio.addEventListener('loadedmetadata',()=>{audio.currentTime=45},{once:true});
 window.timbreNativeEvent('audio',{type:'loadedmetadata',state:{duration:120,paused:false,currentTime:0}});
 assert.equal(calls.at(-1).method,'audio-seek');assert.equal(calls.at(-1).args[0],45);
 assert.equal(audio.getAttribute('src'),'timbre:12345678901');
 window.timbreNativeEvent('audio',{type:'ended',state:{duration:120,paused:true,currentTime:120}});
 assert.equal(ended,1);assert.equal(audio.paused,true);
});
test('bridge downloads and cancellation retain IDs and errors reach the interface',async()=>{
 const {window,calls,reply}=bridge();const track={id:'12345678901',kind:'youtube',title:'Track'};
 const job=window.musical.download(track);assert.equal(calls[0].method,'download');assert.equal(calls[0].args[0].id,track.id);
 const cancel=window.musical.cancelDownload(track.id);reply(calls[1],null);await cancel;
 window.timbreNativeReply(calls[0].id,{ok:false,error:'Cancelled'});await assert.rejects(job,/Cancelled/);
 let events=0;const unsubscribe=window.musical.onDownloadProgress(()=>events++);window.timbreNativeEvent('download-progress',{id:track.id,received:1});unsubscribe();window.timbreNativeEvent('download-progress',{id:track.id,received:2});assert.equal(events,1);
});
test('Android sleep timer arms native countdown and receives expiry independent of renderer ticks',async()=>{
 const {window,calls,reply}=bridge();const arm=window.musical.sleepTimer({seconds:900,atEnd:false});assert.equal(calls[0].method,'sleep-timer');assert.equal(calls[0].args[0].seconds,900);reply(calls[0],null);await arm;
 let expired=false;const off=window.musical.onSleepTimer(value=>{expired=value.expired;});window.timbreNativeEvent('sleep-timer',{seconds:0,atEnd:false,expired:true});assert.equal(expired,true);off();
});
test('Android exposes no Discord connection controls',()=>{
 const {window}=bridge();assert.equal(window.musical.discordConnect,undefined);assert.equal(window.musical.discordDisconnect,undefined);assert.equal(typeof window.musical.bookArtwork,'function');
});

test('saved song storage requests native file measurements and returns usage',async()=>{
 const {window,calls,reply}=bridge();const job=window.musical.savedStorage([{id:'local:a',kind:'local'}]);
 assert.equal(calls[0].method,'saved-storage');assert.equal(calls[0].args[0][0].id,'local:a');
 reply(calls[0],{bytes:2048,tracks:1,totalBytes:10000,freeBytes:5000});
 assert.equal((await job).bytes,2048);
});

test('Android prewarms and shares its search client bootstrap',async()=>{
 const {window,calls,reply}=bridge();const first=window.musical.prepareSearch(),second=window.musical.prepareSearch();
 assert.equal(calls.length,1);assert.equal(calls[0].method,'http');
 reply(calls[0],{status:200,body:'"INNERTUBE_CLIENT_VERSION":"test"'});await Promise.all([first,second]);
 await window.musical.prepareSearch();assert.equal(calls.length,1);
});

test('cancelling Android search aborts its native HTTP call without cancelling the next query',async()=>{
 const {window,calls,reply}=bridge();const bootstrap=window.musical.prepareSearch();
 reply(calls[0],{status:200,body:'"INNERTUBE_CLIENT_VERSION":"test"'});await bootstrap;
 const old=window.musical.search('old query');const rejected=assert.rejects(old);await new Promise(r=>setImmediate(r));
 const oldCall=calls.at(-1);assert.equal(oldCall.method,'http');assert.equal(typeof oldCall.args[2],'string');
 window.musical.cancelSearch();const cancellation=calls.at(-1);assert.equal(cancellation.method,'http-cancel');assert.equal(cancellation.args[0],oldCall.args[2]);
 reply(cancellation,null);await rejected;
 const fresh=window.musical.search('new query');await new Promise(r=>setImmediate(r));const newCall=calls.at(-1);
 assert.equal(newCall.method,'http');assert.notEqual(newCall.args[2],oldCall.args[2]);
 window.timbreNativeReply(oldCall.id,{ok:false,error:'Cancelled'});
 reply(newCall,{status:200,body:'{}'});assert.equal((await fresh).length,0);
});

test('native duration updates reset between tracks and ignore old-source audio events',()=>{
 const {window}=bridge(),audio=window.musicalAudio;let changes=0;
 audio.addEventListener('durationchange',()=>changes++);audio.src='timbre:first';
 window.timbreNativeEvent('audio',{src:'timbre:first',type:'timeupdate',state:{duration:2,currentTime:1,paused:false}});
 assert.equal(audio.duration,2);
 audio.src='timbre:second';assert.ok(Number.isNaN(audio.duration));assert.equal(audio.currentTime,0);
 window.timbreNativeEvent('audio',{src:'timbre:first',type:'timeupdate',state:{duration:2,currentTime:2,paused:false}});
 assert.ok(Number.isNaN(audio.duration));
 window.timbreNativeEvent('audio',{src:'timbre:second',type:'timeupdate',state:{duration:180,currentTime:30,paused:false}});
 assert.equal(audio.duration,180);assert.equal(changes,2);
 audio.removeAttribute('src');assert.ok(Number.isNaN(audio.duration));assert.equal(audio.currentTime,0);
});

test('delete download forwards the selected track and propagates native errors',async()=>{
 const {window,calls,reply}=bridge();const track={id:'local:one',downloaded:true};
 const deleted=window.musical.deleteDownload(track);assert.equal(calls[0].method,'delete-download');assert.equal(calls[0].args[0].id,track.id);reply(calls[0],track.id);assert.equal(await deleted,track.id);
 const denied=window.musical.deleteDownload({id:'local:import'});window.timbreNativeReply(calls[1].id,{ok:false,error:'Only songs downloaded by Timbre can be deleted.'});await assert.rejects(denied,/Only songs downloaded/);
});

test('native queue transitions update source without issuing audio-source and ignore old playback epochs',()=>{
 const {window,calls}=bridge(),audio=window.musicalAudio;let transitions=0;
 audio.addEventListener('nativequeuechange',()=>transitions++);audio.src='timbre:first';
 const epoch=calls.at(-1).args[1];audio.setQueuePlan({currentIndex:0,tracks:[{index:1,track:{id:'second'}}],repeat:'off'});
 assert.equal(calls.at(-1).method,'audio-queue');assert.equal(calls.at(-1).args[0].epoch,epoch);
 const count=calls.length;
 window.timbreNativeEvent('audio',{type:'queue-transition',epoch,src:'timbre:second',id:'second',index:1,nextIndex:2,state:{paused:false,duration:30,currentTime:0}});
 assert.equal(audio.src,'timbre:second');assert.equal(audio.nativeTransition.index,1);assert.equal(transitions,1);assert.equal(calls.length,count);
 audio.src='timbre:manual';
 window.timbreNativeEvent('audio',{type:'queue-transition',epoch,src:'timbre:stale',id:'stale',index:2,state:{paused:false,duration:30,currentTime:0}});
 assert.equal(audio.src,'timbre:manual');assert.equal(transitions,1);
});

test('Android is told once when playback is held between songs, and waits natively before a retry',async()=>{
 const {window,calls,reply}=bridge(),audio=window.musicalAudio;
 audio.setHold(false);assert.equal(calls.length,0);
 audio.setHold(true);audio.setHold(true);audio.setHold(false);
 assert.deepEqual(calls.map(c=>[c.method,c.args[0]]),[['audio-hold',true],['audio-hold',false]]);
 const wait=window.musical.recoveryDelay(1000);assert.equal(calls.at(-1).method,'recovery-delay');reply(calls.at(-1),null);await wait;
 const brief=window.musical.recoveryDelay(1000,10000);assert.deepEqual([...calls.at(-1).args],[1000,10000]);reply(calls.at(-1),null);await brief;
});

test('player events do not depend on EventTarget, which a frozen background page skips',()=>{
 const {window}=bridge(),audio=window.musicalAudio;assert.equal(audio instanceof EventTarget,false);
 const seen=[];const removed=()=>seen.push('removed');
 audio.addEventListener('ended',()=>{seen.push('once');},{once:true});audio.addEventListener('ended',()=>{throw Error('listener failure');});
 audio.addEventListener('ended',removed);audio.removeEventListener('ended',removed);audio.addEventListener('ended',()=>seen.push('always'));
 const errors=console.error;console.error=()=>{};
 try{for(let i=0;i<2;i++)window.timbreNativeEvent('audio',{type:'ended',state:{paused:true}});}finally{console.error=errors;}
 assert.deepEqual(seen,['once','always','always']);
});
test('Android pages and typed search replace a refused client version together',async()=>{
 const {window,calls,reply}=bridge();const settle=()=>new Promise(r=>setImmediate(r));
 const first=window.musical.prepareSearch();reply(calls[0],{status:200,body:'"INNERTUBE_CLIENT_VERSION":"old"'});await first;
 const page=window.musical.albumPage('MPREb_first01').catch(error=>error);await settle();
 assert.match(calls.at(-1).args[1].body,/"old"/);reply(calls.at(-1),{status:400,body:''});await settle();
 reply(calls.at(-1),{status:200,body:'"INNERTUBE_CLIENT_VERSION":"new"'});await settle();
 assert.match(calls.at(-1).args[1].body,/"new"/);reply(calls.at(-1),{status:200,body:'{}'});await page;
});

test('a copy of the library is asked for natively, and only Android offers it',async()=>{
 const {window,calls,reply}=bridge();const job=window.musical.copyLibrary();
 assert.equal(calls[0].method,'copy-library');reply(calls[0],'content://copy');assert.equal(await job,'content://copy');
 assert.doesNotMatch(fs.readFileSync(path.join(root,'src/preload.cjs'),'utf8'),/copyLibrary/);
});
