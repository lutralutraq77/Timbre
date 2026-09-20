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
const search=new MusicSearch(nativeFetch),discovery=new MusicSearch(nativeFetch);
// Discovery and typed search share one client bootstrap, but retain separate cancellation.
discovery.client=()=>search.client();
const api={platform:'android',prepareSearch:()=>search.client(),savedStorage:tracks=>call('saved-storage',tracks),sleepTimer:options=>call('sleep-timer',options),onSleepTimer:subscribe('sleep-timer')};
for(const [name,method]of Object.entries({quit:'quit',updateStatus:'update-status',checkUpdates:'check-updates',cacheStatus:'cache-status',cacheLimit:'cache-limit',cacheClear:'cache-clear',cacheTrack:'cache-track',details:'file-details',reveal:'reveal-file',localTree:'local-tree',connections:'connections-state',lastfmConnect:'lastfm-connect',lastfmFinish:'lastfm-finish',lastfmDisconnect:'lastfm-disconnect',presence:'presence',exportLibrary:'export-library',cancelExport:'cancel-export',saveAudio:'save-audio',load:'load',save:'save',download:'download',cancelDownload:'cancel-download',stream:'stream',warm:'warm',import:'import'}))api[name]=(...args)=>call(method,...args);
api.search=q=>{let id;try{const u=new URL(q);if(['youtube.com','www.youtube.com','music.youtube.com','m.youtube.com'].includes(u.hostname))id=u.searchParams.get('v');else if(u.hostname==='youtu.be')id=u.pathname.slice(1);}catch{}return /^[\w-]{11}$/.test(id||'')?call('video-info',id).then(t=>[t]):search.request('search',q);};api.suggest=q=>search.request('suggest',q);api.discover=q=>discovery.request('search',q);api.cancelSearch=()=>search.cancel();
api.bookArtwork=track=>call('book-artwork',track);
api.artistMetadata=track=>discovery.artist(track);
api.devices=()=>call('audio-devices');
api.related=async track=>{if(track.kind==='local')return(await api.load()).library;const context=await discovery.client();const response=await nativeFetch('https://music.youtube.com/youtubei/v1/next?prettyPrint=false',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({context,videoId:track.id,isAudioOnly:true})});const data=await response.json(),tracks=parseSongs(data);function walk(node){if(!node||typeof node!=='object')return;const v=node.playlistPanelVideoRenderer;if(v&&/^[\w-]{11}$/.test(v.videoId||''))tracks.push({id:v.videoId,kind:'youtube',title:(v.title?.runs||[]).map(r=>r.text).join(''),artist:(v.longBylineText?.runs||[]).map(r=>r.text).join(''),duration:(v.lengthText?.runs?.[0]?.text||'0').split(':').reduce((n,x)=>n*60+Number(x),0),artwork:`https://i.ytimg.com/vi/${v.videoId}/hqdefault.jpg`});for(const child of Object.values(node))walk(child);}walk(data);return[...new Map(tracks.filter(t=>t.title).map(t=>[t.id,t])).values()].slice(0,25);};
for(const [name,event]of Object.entries({onUpdateStatus:'update-status',onDownloadProgress:'download-progress',onExportProgress:'export-progress'}))api[name]=subscribe(event);
window.musical=api;
class NativeAudio extends EventTarget{
 constructor(){super();this.state={paused:true,currentTime:0,duration:NaN,volume:1,error:null,src:''};subscribe('audio')(event=>{if(event.src!==undefined&&event.src!==this.src)return;const previous=this.duration;Object.assign(this.state,event.state);if(!(this.state.duration>0))this.state.duration=NaN;if(!Object.is(previous,this.duration))this.dispatchEvent(new Event('durationchange'));if(event.type)this.dispatchEvent(new Event(event.type));});}
 getAttribute(name){return name==='src'?this.src:null;}
 get paused(){return this.state.paused;}get duration(){return this.state.duration;}get error(){return this.state.error;}get readyState(){return Number.isFinite(this.duration)?4:0;}
 get currentTime(){return this.state.currentTime;}set currentTime(value){this.state.currentTime=value;void call('audio-seek',value);}
 get volume(){return this.state.volume;}set volume(value){this.state.volume=value;void call('audio-volume',value);}
 get src(){return this.state.src;}set src(value){this.state.src=value;this.state.currentTime=0;this.state.duration=NaN;this.state.error=null;this.sourceJob=call('audio-source',value);}
 get muted(){return !!this.state.muted;}set muted(value){this.state.muted=value;void call('audio-volume',value?0:this.volume);}
 setSinkId(id){return call('audio-output',id);}
 async play(){await this.sourceJob;await call('audio-play');}pause(){void call('audio-pause');}
 removeAttribute(name){if(name==='src'){this.state.src='';this.state.currentTime=0;this.state.duration=NaN;this.state.paused=true;this.sourceJob=call('audio-clear');}}load(){}
}
window.musicalAudio=new NativeAudio();
subscribe('transport')(action=>{const app=window.timbre;if(!app)return;if(action==='next')void app.next();else if(action==='previous')void app.prev();else void app.toggle();});
