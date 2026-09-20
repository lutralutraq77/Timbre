const {test}=require('node:test');
const assert=require('node:assert/strict');
const {EventEmitter}=require('node:events');
const {DiscordPresence}=require('../src/discord-presence.cjs');
const {Connections}=require('../src/connections.cjs');
const settle=async()=>{for(let i=0;i<20;i++)await Promise.resolve();};
const deferred=()=>{let resolve,reject;const promise=new Promise((a,b)=>{resolve=a;reject=b;});return{promise,resolve,reject};};
const track={id:'12345678901',title:'First song',artist:'Artist',kind:'youtube'};
function setup(behavior=()=>{}) {
  let time=100000;const timers=new Map(),clients=[],statuses=[];let sequence=0;
  class RPC extends EventEmitter {
    constructor(){super();this.isConnected=false;this.sent=[];this.cleared=0;this.destroyed=0;this.user={setActivity:async p=>{this.sent.push(p);await this.send?.(p);},clearActivity:async()=>{this.cleared++;}};behavior(this,clients.length);}
    async login(){await this.loginJob?.();this.isConnected=true;}
    async destroy(){this.destroyed++;this.isConnected=false;}
  }
  const options={createClient:()=>{const rpc=new RPC();clients.push(rpc);return rpc;},now:()=>time,setTimer:(fn,ms)=>{const id=++sequence;timers.set(id,{fn,at:time+ms});return id;},clearTimer:id=>timers.delete(id),onChange:()=>statuses.push(presence.status)};
  const presence=new DiscordPresence(options);
  return{presence,options,clients,timers,statuses,update:(changes={})=>presence.update({track,playing:true,elapsed:(time-100000)/1000,duration:200,hideBooks:true,...changes}),advance:async ms=>{time+=ms;for(const[id,timer]of [...timers])if(timer.at<=time){timers.delete(id);timer.fn();}await settle();},start:async()=>{presence.start('123456789012345678');await settle();}};
}
test('playback ticks deduplicate, seeks coalesce and final pause is not lost',async()=>{
 const h=setup();h.update();await h.start();const rpc=h.clients[0];assert.equal(rpc.sent.length,1);
 for(let i=0;i<10;i++){await h.advance(1000);h.update();await settle();}assert.equal(rpc.sent.length,1);
 h.update({elapsed:70});await settle();assert.equal(rpc.sent.length,2);
 h.update({track:{...track,title:'Intermediate'}});h.update({playing:false});await settle();assert.equal(rpc.sent.length,2);
 await h.advance(4500);assert.equal(rpc.sent.length,3);assert.equal(rpc.sent[2].details,'Timbre is paused');
 await h.presence.stop();assert.equal(rpc.cleared,1);assert.equal(h.timers.size,0);
});
test('duration becoming known publishes timestamps; private books disclose no metadata',async()=>{
 const h=setup();h.update({duration:NaN});await h.start();assert.equal(h.clients[0].sent[0].startTimestamp,undefined);
 h.update();await h.advance(4500);assert.equal(h.clients[0].sent[1].endTimestamp-h.clients[0].sent[1].startTimestamp,200);
 h.update({track:{...track,book:true,title:'Private book',artwork:'https://example.test/private'}});await h.advance(4500);
 assert.doesNotMatch(JSON.stringify(h.clients[0].sent.at(-1)),/Private|example|Timestamp|buttons/);await h.presence.stop();
});
test('Discord restart reconnects and republishes the latest playback snapshot',async()=>{
 const h=setup();h.update();await h.start();h.clients[0].isConnected=false;h.clients[0].emit('disconnected');
 h.update({track:{...track,title:'Latest song'}});assert.match(h.presence.status,/Waiting/);
 await h.advance(10000);assert.equal(h.clients.length,2);assert.equal(h.clients[1].sent[0].details,'Latest song');assert.equal(h.presence.connected,true);await h.presence.stop();
});
test('failed login backs off and disabling cancels future retries',async()=>{
 const h=setup(rpc=>{rpc.loginJob=()=>Promise.reject(Error('Discord absent'));});await h.start();
 for(let i=0;i<5;i++)await h.advance(10000);
 assert.equal(h.clients.length,6);assert.match(h.presence.status,/60s/);await h.advance(10000);assert.equal(h.clients.length,6);
 await h.presence.stop();await h.advance(120000);assert.equal(h.clients.length,6);assert.equal(h.timers.size,0);
});
test('late login completion after disable cannot restore presence',async()=>{
 const login=deferred(),h=setup(rpc=>{rpc.loginJob=()=>login.promise;});h.update();await h.start();await h.presence.stop();login.resolve();await settle();
 assert.equal(h.presence.connected,false);assert.equal(h.presence.status,'Not connected');assert.equal(h.clients[0].sent.length,0);assert.equal(h.timers.size,0);
});
test('failed sends reconnect and retry the same payload; slow sends never overlap',async()=>{
 const send=deferred(),h=setup((rpc,i)=>{if(i===0)rpc.send=()=>send.promise;});h.update();await h.start();h.update({track:{...track,title:'Newest'}});await h.advance(10000);assert.equal(h.clients[0].sent.length,1);
 send.reject(Error('Lost connection'));await settle();await h.advance(10000);
 assert.equal(h.clients[1].sent[0].details,'Newest');await h.presence.stop();
});
test('saved application ID supports one-click reconnect without exposing credentials',async()=>{
 const h=setup(),connection=new Connections('/unused',()=>{},{...h.options,onChange:()=>{}});connection.save=async()=>{};
 connection.config={clientId:'123456789012345678',session:'secret'};
 await connection.connectDiscord();await settle();assert.equal(connection.state().discord,true);assert.equal(connection.state().discordConfigured,true);assert.doesNotMatch(JSON.stringify(connection.state()),/secret|clientId/);
 await connection.disconnectDiscord();assert.equal(connection.state().discordOn,false);assert.equal(connection.state().discordConfigured,true);
 await connection.connectDiscord();await settle();assert.equal(connection.state().discord,true);await connection.close();
});
