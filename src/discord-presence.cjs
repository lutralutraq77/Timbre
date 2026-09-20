const {Client}=require('@xhayper/discord-rpc');
function activity(track,playing,elapsed,duration,hideBooks,now=Date.now()){
  if(!track || !playing)return {type:2,details:'Timbre is paused',state:'Nothing playing',instance:false};
  if(track.book && hideBooks)return {type:2,details:'Listening to an audiobook',state:'Timbre',instance:false};
  const result={type:2,statusDisplayType:1,details:track.title.slice(0,128).padEnd(2,' '),state:track.artist.slice(0,128).padEnd(2,' '),instance:false};
  if(track.artwork)result.largeImageKey=track.artwork;
  if(track.album)result.largeImageText=track.album.slice(0,128);
  if(duration>0&&Number.isFinite(duration)){result.startTimestamp=Math.round(now/1000-Math.max(0,Math.min(duration,Number(elapsed)||0)));result.endTimestamp=result.startTimestamp+Math.round(duration);}
  if(track.kind==='youtube')result.buttons=[{label:'Listen on YouTube',url:`https://music.youtube.com/watch?v=${track.id}`}];
  return result;
}
// Main-process playback observer, following TIDAL Hi-Fi's local RPC architecture.
// The latest snapshot survives reconnects; only successful sends enter the dedupe cache.
class DiscordPresence {
  constructor({createClient=id=>new Client({clientId:id,transport:{type:'ipc'}}),now=Date.now,setTimer=setTimeout,clearTimer=clearTimeout,onChange=()=>{}}={}) {
    Object.assign(this,{createClient,now,setTimer,clearTimer,onChange});
    this.generation=0;this.rpc=null;this.status='Not connected';this.enabled=false;
    this.lastPush=-Infinity;this.lastKey='';this.lastStart=0;this.latest=null;this.sending=null;
  }
  get connected(){return this.status==='Connected to Discord'&&!!this.rpc?.isConnected;}
  setStatus(status){this.status=status;this.onChange();}
  timer(fn,delay){const timer=this.setTimer(fn,delay);timer?.unref?.();return timer;}
  clearTimers(){this.clearTimer(this.retryTimer);this.clearTimer(this.flushTimer);this.retryTimer=null;this.flushTimer=null;}
  async dispose(rpc,clear=false){if(!rpc)return;try{if(clear&&rpc.isConnected)await rpc.user?.clearActivity();}catch{}try{await rpc.destroy();}catch{}rpc.removeAllListeners();}
  start(id) {
    const version=++this.generation,old=this.rpc;this.clearTimers();this.rpc=null;this.enabled=true;this.clientId=id;
    this.attempts=0;this.lastKey='';this.lastStart=0;this.lastPush=-Infinity;this.sending=null;
    void this.dispose(old,true).then(()=>{if(version===this.generation)void this.connect(version);});
    this.setStatus('Connecting to Discord…');
  }
  async connect(version) {
    if(!this.enabled||version!==this.generation)return;
    const rpc=this.createClient(this.clientId);this.rpc=rpc;
    const lost=()=>{if(version===this.generation&&this.rpc===rpc)this.retry(rpc,version);};
    rpc.on('disconnected',lost);rpc.on('error',lost);
    try {
      await rpc.login();
      if(version!==this.generation||this.rpc!==rpc){await this.dispose(rpc);return;}
      this.attempts=0;this.lastKey='';this.lastPush=-Infinity;this.setStatus('Connected to Discord');this.flush();
    }catch{if(version===this.generation&&this.rpc===rpc)this.retry(rpc,version);else await this.dispose(rpc);}
  }
  retry(rpc,version) {
    this.rpc=null;this.sending=null;this.clearTimer(this.flushTimer);this.flushTimer=null;
    void this.dispose(rpc);this.attempts++;
    // Short retries for normal startup, then low-frequency probes while enabled.
    const delay=this.attempts<=5?10000:60000;
    this.setStatus(`Waiting for Discord · retrying in ${delay/1000}s`);
    this.retryTimer=this.timer(()=>{this.retryTimer=null;if(version===this.generation)void this.connect(version);},delay);
  }
  update({track,playing,elapsed,duration,hideBooks}) {
    this.latest=activity(track,playing,elapsed,duration,hideBooks,this.now());this.flush();
  }
  flush() {
    if(!this.connected||!this.latest||this.sending)return;
    const payload=this.latest,start=payload.startTimestamp||0;
    const key=JSON.stringify({...payload,startTimestamp:payload.startTimestamp!==undefined,endTimestamp:payload.endTimestamp!==undefined});
    if(key===this.lastKey&&Math.abs(start-this.lastStart)<=2)return;
    const remaining=4500-(this.now()-this.lastPush);
    if(remaining>0){if(!this.flushTimer)this.flushTimer=this.timer(()=>{this.flushTimer=null;this.flush();},remaining);return;}
    const rpc=this.rpc,version=this.generation,send={};this.sending=send;this.lastPush=this.now();
    Promise.resolve().then(()=>{if(version===this.generation&&this.rpc===rpc)return rpc.user.setActivity(payload);}).then(()=>{
      if(version===this.generation&&this.rpc===rpc){this.lastKey=key;this.lastStart=start;}
    },()=>{if(version===this.generation&&this.rpc===rpc)this.retry(rpc,version);}).finally(()=>{
      if(this.sending===send){this.sending=null;this.flush();}
    });
  }
  async stop() {
    ++this.generation;this.enabled=false;this.clearTimers();const rpc=this.rpc;this.rpc=null;this.sending=null;
    this.lastKey='';this.lastStart=0;this.setStatus('Not connected');await this.dispose(rpc,true);
  }
}
module.exports={DiscordPresence,activity};
