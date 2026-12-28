/* Timbre's Electron API implemented by the local Android host. GPL-3.0-only. */
const {MusicSearch,parseSongs}=require('../../src/search.cjs');
const pending=new Map(),listeners=new Map();let sequence=0;
function call(method,...args){return new Promise((resolve,reject)=>{const id=++sequence;pending.set(id,{resolve,reject});window.TimbreAndroid.request(JSON.stringify({id,method,args}));});}
window.timbreNativeReply=(id,result)=>{const p=pending.get(id);if(!p)return;pending.delete(id);result.ok?p.resolve(result.value):p.reject(new Error(result.error));};
window.timbreNativeEvent=(name,value)=>{for(const fn of listeners.get(name)||[])fn(value);};
const subscribe=name=>fn=>{if(!listeners.has(name))listeners.set(name,new Set());listeners.get(name).add(fn);return()=>listeners.get(name)?.delete(fn);};
const httpSession=Date.now().toString(36)+'-'+Math.random().toString(36).slice(2);let httpSequence=0;
const nativeFetch=async(url,options={})=>{
 const signal=options.signal;signal?.throwIfAborted();const token=httpSession+'-'+(++httpSequence);
 const data=await new Promise((resolve,reject)=>{
  const abort=()=>{void call('http-cancel',token).catch(()=>{});reject(signal.reason||new Error('Request cancelled'));};
  signal?.addEventListener('abort',abort,{once:true});
  call('http',url,{method:options.method||'GET',headers:options.headers||{},body:options.body||''},token).then(resolve,reject).finally(()=>signal?.removeEventListener('abort',abort));
  if(signal?.aborted)abort();
 });
 signal?.throwIfAborted();return new Response(data.body,{status:data.status});
};
const search=new MusicSearch(nativeFetch),discovery=new MusicSearch(nativeFetch),autoplaySearch=new MusicSearch(nativeFetch);
// Discovery and typed search share one client bootstrap, but retain separate cancellation.
for(const other of [discovery,autoplaySearch]){other.session=()=>search.session();other.forgetSession=()=>search.forgetSession();}
const api={platform:'android',prepareSearch:()=>search.client(),savedStorage:tracks=>call('saved-storage',tracks),sleepTimer:options=>call('sleep-timer',options),onSleepTimer:subscribe('sleep-timer')};
for(const [name,method]of Object.entries({quit:'quit',updateStatus:'update-status',checkUpdates:'check-updates',cacheStatus:'cache-status',cacheLimit:'cache-limit',cacheClear:'cache-clear',cacheTrack:'cache-track',details:'file-details',reveal:'reveal-file',localTree:'local-tree',connections:'connections-state',lastfmConnect:'lastfm-connect',lastfmFinish:'lastfm-finish',lastfmDisconnect:'lastfm-disconnect',presence:'presence',exportLibrary:'export-library',copyLibrary:'copy-library',cancelExport:'cancel-export',saveAudio:'save-audio',load:'load',save:'save',download:'download',deleteDownload:'delete-download',cancelDownload:'cancel-download',stream:'stream',warm:'warm',import:'import'}))api[name]=(...args)=>call(method,...args);
api.search=q=>{let id;try{const u=new URL(q);if(['youtube.com','www.youtube.com','music.youtube.com','m.youtube.com'].includes(u.hostname))id=u.searchParams.get('v');else if(u.hostname==='youtu.be')id=u.pathname.slice(1);}catch{}return /^[\w-]{11}$/.test(id||'')?call('video-info',id).then(t=>[t]):search.request('search',q);};api.suggest=q=>search.request('suggest',q);api.discover=q=>discovery.request('search',q);api.cancelSearch=()=>search.cancel();
api.bookArtwork=track=>call('book-artwork',track);
api.artistMetadata=track=>discovery.artist(track);
api.searchCollections=async q=>search.collections(q);api.artistPage=ref=>discovery.artistPage(ref);api.artistSongs=id=>discovery.artistSongs(id);api.albumPage=id=>discovery.albumPage(id);
api.devices=()=>call('audio-devices');
// Waits on the Android side, where a hidden page's timers cannot stall it, and for a lost connection to return.
// That second wait lasts minutes unless the caller sets its own limit.
api.recoveryDelay=(ms,patience)=>call('recovery-delay',ms,patience);
const {relatedSongs}=require('./related.cjs');
api.related=track=>relatedSongs(track,{client:()=>search.session(),fetch:nativeFetch,search:q=>autoplaySearch.request('search',q),library:async()=>(await api.load()).library});

for(const [name,event]of Object.entries({onUpdateStatus:'update-status',onDownloadProgress:'download-progress',onExportProgress:'export-progress'}))api[name]=subscribe(event);
window.musical=api;
// Chromium runs our code in a frozen page but silently skips EventTarget listeners there, so a
// song change in the background would never reach the queue. Plain calls are not skipped.
class Emitter{
 constructor(){this.handlers=new Map();}
 addEventListener(type,fn,options){const list=this.handlers.get(type)||[];if(!list.some(h=>h.fn===fn))this.handlers.set(type,[...list,{fn,once:!!options?.once}]);}
 removeEventListener(type,fn){this.handlers.set(type,(this.handlers.get(type)||[]).filter(h=>h.fn!==fn));}
 dispatchEvent(event){for(const {fn,once}of this.handlers.get(event.type)||[]){if(once)this.removeEventListener(event.type,fn);try{fn.call(this,event);}catch(error){console.error(error);}}return true;}
}
class NativeAudio extends Emitter{
 constructor(){super();this.sourceEpoch=0;this.state={paused:true,currentTime:0,duration:NaN,volume:1,error:null,src:''};subscribe('audio')(event=>{
  if(event.epoch!==undefined&&event.epoch!==this.sourceEpoch)return;
  const transition=event.type==='queue-transition';
  if(transition){this.state.src=event.src;this.queuePlanKey=null;this.nativeTransition={index:event.index,id:event.id,nextIndex:event.nextIndex};}
  else if(event.src!==undefined&&event.src!==this.src)return;
  const previous=this.duration;Object.assign(this.state,event.state);if(!(this.state.duration>0))this.state.duration=NaN;
  if(transition)this.dispatchEvent(new Event('nativequeuechange'));
  if(!Object.is(previous,this.duration))this.dispatchEvent(new Event('durationchange'));
  if(event.type&&!transition)this.dispatchEvent(new Event(event.type));
 });}
 getAttribute(name){return name==='src'?this.src:null;}
 get paused(){return this.state.paused;}get duration(){return this.state.duration;}get error(){return this.state.error;}get readyState(){return Number.isFinite(this.duration)?4:0;}
 get currentTime(){return this.state.currentTime;}set currentTime(value){this.state.currentTime=value;void call('audio-seek',value);}
 get volume(){return this.state.volume;}set volume(value){this.state.volume=value;void call('audio-volume',value);}
 get src(){return this.state.src;}set src(value){this.sourceEpoch++;this.queuePlanKey=null;this.state.src=value;this.state.currentTime=0;this.state.duration=NaN;this.state.error=null;this.sourceJob=call('audio-source',value,this.sourceEpoch);}
 setQueuePlan(plan){const value={...plan,src:this.src,epoch:this.sourceEpoch},key=JSON.stringify(value);if(key===this.queuePlanKey)return;this.queuePlanKey=key;void call('audio-queue',value).catch(()=>{if(this.queuePlanKey===key)this.queuePlanKey=null;});}
 // Keeps Android from idling the app while one song hands over to the next.
 setHold(value){if(value===!!this.held)return;this.held=value;void call('audio-hold',value).catch(()=>{});}
 get muted(){return !!this.state.muted;}set muted(value){this.state.muted=value;void call('audio-volume',value?0:this.volume);}
 setSinkId(id){return call('audio-output',id);}
 async play(){await this.sourceJob;await call('audio-play');}pause(){void call('audio-pause');}
 removeAttribute(name){if(name==='src'){this.sourceEpoch++;this.queuePlanKey=null;this.state.src='';this.state.currentTime=0;this.state.duration=NaN;this.state.paused=true;this.sourceJob=call('audio-clear',this.sourceEpoch);}}load(){}
}
window.musicalAudio=new NativeAudio();
subscribe('transport')(action=>{const app=window.timbre;if(!app)return;if(action==='next')void app.next();else if(action==='previous')void app.prev();else if(action==='pause')app.pause();else void app.toggle();});
