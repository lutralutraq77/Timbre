const fs=require('node:fs/promises');
const {createHash}=require('node:crypto');
const {Client}=require('@xhayper/discord-rpc');
function signature(params,secret){return createHash('md5').update(Object.keys(params).sort().map(k=>k+params[k]).join('')+secret).digest('hex');}
function activity(track,playing,elapsed,duration,hideBooks){
  if(!track || !playing)return {type:2,details:'Timbre is paused',state:'Nothing playing',instance:false};
  if(track.book && hideBooks)return {type:2,details:'Listening to an audiobook',state:'Timbre',instance:false};
  const result={type:2,details:track.title.slice(0,128).padEnd(2,' '),state:track.artist.slice(0,128).padEnd(2,' '),instance:false};
  if(track.artwork)result.largeImageKey=track.artwork;
  if(track.album)result.largeImageText=track.album.slice(0,128);
  if(duration>0&&Number.isFinite(duration)){result.startTimestamp=Math.round(Date.now()/1000-elapsed);result.endTimestamp=result.startTimestamp+Math.round(duration);}
  if(track.kind==='youtube')result.buttons=[{label:'Listen on YouTube',url:`https://music.youtube.com/watch?v=${track.id}`}];
  return result;
}
class Connections{
  constructor(file,open){this.file=file;this.open=open;this.config={};this.discord=null;this.generation=0;this.lastPush=0;this.lastKey='';this.lastStart=0;this.status='Not connected';this.lastfmError='';}
  async init(){try{this.config=JSON.parse(await fs.readFile(this.file,'utf8'));}catch{}if(this.config.discordOn)void this.connectDiscord(this.config.clientId);}
  async save(){await fs.writeFile(this.file+'.tmp',JSON.stringify(this.config),{mode:0o600});await fs.rename(this.file+'.tmp',this.file);}
  state(){return {lastfm:!!this.config.session,lastfmName:this.config.username||'',lastfmPending:!!this.token,lastfmError:this.lastfmError,discord:!!this.discord?.isConnected,discordStatus:this.status,discordOn:!!this.config.discordOn};}
  async lastfm(method,params={}){const body={method,api_key:this.config.apiKey,...params};body.api_sig=signature(body,this.config.apiSecret);body.format='json';const response=await fetch('https://ws.audioscrobbler.com/2.0/',{method:'POST',body:new URLSearchParams(body),signal:AbortSignal.timeout(15000)});if(!response.ok)throw new Error('Last.fm is unavailable.');const data=await response.json();if(data.error)throw new Error(data.error===14?'Approve Timbre in your browser, then click Finish connection.':'Last.fm rejected the request. Check your application credentials.');return data;}
  async auth(key,secret){if(!/^[a-f\d]{32}$/i.test(key)||!/^[a-f\d]{32}$/i.test(secret))throw new Error('Enter a valid Last.fm API key and shared secret.');this.config.apiKey=key;this.config.apiSecret=secret;const result=await this.lastfm('auth.getToken');this.token=result.token;await this.open(`https://www.last.fm/api/auth/?api_key=${key}&token=${encodeURIComponent(this.token)}`);return this.state();}
  async finish(){if(!this.token)throw new Error('Start the Last.fm connection first.');const result=await this.lastfm('auth.getSession',{token:this.token});this.config.session=result.session.key;this.config.username=result.session.name;this.token=null;await this.save();return this.state();}
  async disconnectLastfm(){delete this.config.session;delete this.config.apiKey;delete this.config.apiSecret;delete this.config.username;this.token=null;await this.save();return this.state();}
  async connectDiscord(id){if(!/^\d{16,22}$/.test(id||''))throw new Error('Enter a Discord application ID.');await this.disconnectDiscord(false);this.config.clientId=id;this.config.discordOn=true;await this.save();const version=++this.generation;this.status='Connecting to Discord…';
    for(let attempt=0;attempt<5&&version===this.generation;attempt++){
      const rpc=new Client({clientId:id,transport:{type:'ipc'}});this.discord=rpc;
      try{await rpc.login();if(version!==this.generation){await rpc.destroy();return this.state();}this.status='Connected to Discord';this.lastKey='';return this.state();}catch{rpc.removeAllListeners();await rpc.destroy().catch(()=>{});if(version!==this.generation)return this.state();this.status=`Discord is not running. Retry ${attempt+1}/5`;if(attempt<4)await new Promise(resolve=>{this.retryTimer=setTimeout(resolve,10000);this.retryResolve=resolve;});}
    }if(version===this.generation){this.discord=null;this.status='Could not connect. Open Discord and retry.';}return this.state();}
  async disconnectDiscord(save=true){this.generation++;clearTimeout(this.retryTimer);this.retryResolve?.();const rpc=this.discord;this.discord=null;this.lastKey='';if(rpc){rpc.removeAllListeners();await rpc.user?.clearActivity().catch(()=>{});await rpc.destroy().catch(()=>{});}this.status='Not connected';if(save){this.config.discordOn=false;await this.save();}return this.state();}
  async update({track,playing,elapsed,duration,hideBooks}){
    if(this.discord?.isConnected && Date.now()-this.lastPush>=4500){const payload=activity(track,playing,elapsed,duration,hideBooks);const key=JSON.stringify({...payload,startTimestamp:!!payload.startTimestamp,endTimestamp:!!payload.endTimestamp});if(key!==this.lastKey||Math.abs((payload.startTimestamp||0)-this.lastStart)>2){this.lastPush=Date.now();try{await this.discord.user.setActivity(payload);this.lastKey=key;this.lastStart=payload.startTimestamp||0;}catch{this.status='Discord connection lost. Reconnect in Settings.';}}}
    const now=Date.now();
    if(!track||!playing){if(this.listening)this.listening.last=now;return;}
    if(!this.listening||this.listening.id!==track.id){this.listening={id:track.id,start:Math.floor(now/1000),last:now,seconds:0,sent:false};if(this.config.session&&!track.book)void this.lastfm('track.updateNowPlaying',{sk:this.config.session,artist:track.artist,track:track.title,album:track.album||''}).catch(()=>{this.lastfmError='Now-playing update failed.';});}
    const listen=this.listening;listen.seconds+=Math.min(2,(now-listen.last)/1000);listen.last=now;
    if(this.config.session&&!track.book&&!listen.sent&&duration>30&&listen.seconds>=Math.min(duration/2,240)){
      listen.sent=true;try{await this.lastfm('track.scrobble',{sk:this.config.session,artist:track.artist,track:track.title,album:track.album||'',timestamp:String(listen.start)});this.lastfmError='';}catch{this.lastfmError='Scrobble failed; check your Last.fm connection.';}
    }
  }
  async close(){await this.disconnectDiscord(false);}
}
module.exports={Connections,signature,activity};
