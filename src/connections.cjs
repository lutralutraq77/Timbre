const fs=require('node:fs/promises');
const {createHash}=require('node:crypto');
const {DiscordPresence,activity}=require('./discord-presence.cjs');
const {Scrobbles}=require('./scrobbles.cjs');
function signature(params,secret){return createHash('md5').update(Object.keys(params).sort().map(k=>k+params[k]).join('')+secret).digest('hex');}
class Connections{
  constructor(file,open,{onChange=()=>{},...discordOptions}={}){this.file=file;this.open=open;this.config={};this.lastfmError='';this.scrobbles=new Scrobbles(file.replace(/[^/]*$/,'scrobbles.json'),play=>this.lastfm('track.scrobble',{sk:this.config.session,artist:play.artist,track:play.track,album:play.album||'',timestamp:String(play.timestamp)}));this.presence=new DiscordPresence({...discordOptions,onChange:()=>onChange(this.state())});}
  async init(){try{this.config=JSON.parse(await fs.readFile(this.file,'utf8'));}catch{}await this.scrobbles.init();if(this.config.discordOn&&/^\d{16,22}$/.test(this.config.clientId||''))this.presence.start(this.config.clientId);}
  async save(){await fs.writeFile(this.file+'.tmp',JSON.stringify(this.config),{mode:0o600});await fs.rename(this.file+'.tmp',this.file);}
  state(){return {lastfm:!!this.config.session,lastfmName:this.config.username||'',lastfmPending:!!this.token,lastfmError:this.lastfmError,lastfmWaiting:this.config.session?this.scrobbles.waiting(this.config.username):0,discord:this.presence.connected,discordStatus:this.presence.status,discordOn:!!this.config.discordOn,discordConfigured:/^\d{16,22}$/.test(this.config.clientId||'')};}
  async lastfm(method,params={}){const body={method,api_key:this.config.apiKey,...params};body.api_sig=signature(body,this.config.apiSecret);body.format='json';const response=await fetch('https://ws.audioscrobbler.com/2.0/',{method:'POST',body:new URLSearchParams(body),signal:AbortSignal.timeout(15000)});const data=await response.json().catch(()=>null);
    // Last.fm explains refusals in the body, also beside a 4xx status.
    if(data?.error)throw Object.assign(new Error(data.error===14?'Approve Timbre in your browser, then click Finish connection.':'Last.fm rejected the request. Check your application credentials.'),{code:data.error});
    if(!response.ok||!data)throw new Error('Last.fm is unavailable.');return data;}
  async auth(key,secret){if(!/^[a-f\d]{32}$/i.test(key)||!/^[a-f\d]{32}$/i.test(secret))throw new Error('Enter a valid Last.fm API key and shared secret.');this.config.apiKey=key;this.config.apiSecret=secret;const result=await this.lastfm('auth.getToken');this.token=result.token;await this.open(`https://www.last.fm/api/auth/?api_key=${key}&token=${encodeURIComponent(this.token)}`);return this.state();}
  async finish(){if(!this.token)throw new Error('Start the Last.fm connection first.');const result=await this.lastfm('auth.getSession',{token:this.token});this.config.session=result.session.key;this.config.username=result.session.name;this.token=null;this.lastfmError='';await this.save();this.scrobbles.retry();void this.sendScrobbles();return this.state();}
  async disconnectLastfm(){delete this.config.session;delete this.config.apiKey;delete this.config.apiSecret;delete this.config.username;this.token=null;await this.save();return this.state();}
  async connectDiscord(id){id=id||this.config.clientId;if(!/^\d{16,22}$/.test(id||''))throw new Error('Enter a Discord application ID.');this.config.clientId=id;this.config.discordOn=true;await this.save();this.presence.start(id);return this.state();}
  async disconnectDiscord(save=true){if(save){this.config.discordOn=false;await this.save();}await this.presence.stop();return this.state();}
  async update({track,playing,elapsed,duration,hideBooks}){
    this.presence.update({track,playing,elapsed,duration,hideBooks});
    const now=Date.now();if(this.config.session)void this.sendScrobbles();
    if(!track||!playing){if(this.listening)this.listening.last=now;return;}
    if(!this.listening||this.listening.id!==track.id){this.listening={id:track.id,start:Math.floor(now/1000),last:now,seconds:0,sent:false};if(this.config.session&&!track.book)void this.lastfm('track.updateNowPlaying',{sk:this.config.session,artist:track.artist,track:track.title,album:track.album||''}).catch(()=>{this.lastfmError='Now-playing update failed.';});}
    const listen=this.listening;listen.seconds+=Math.min(2,(now-listen.last)/1000);listen.last=now;
    if(this.config.session&&!track.book&&!listen.sent&&duration>30&&listen.seconds>=Math.min(duration/2,240)){
      listen.sent=true;await this.sendScrobbles({user:this.config.username,artist:track.artist,track:track.title,album:track.album||'',timestamp:listen.start});
    }
  }
  async sendScrobbles(play){
    const problem=await(play?this.scrobbles.add(play):this.scrobbles.flush(this.config.username));
    if(problem==='credentials')this.lastfmError='Last.fm no longer accepts this connection. Disconnect, then connect again; waiting plays are kept.';
    else if(!this.scrobbles.waiting(this.config.username)&&(play||this.lastfmError))this.lastfmError='';
  }
  async close(){await this.disconnectDiscord(false);}
}
module.exports={Connections,signature,activity};
