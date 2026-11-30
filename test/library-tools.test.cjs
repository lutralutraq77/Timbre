const {test}=require('node:test');const assert=require('node:assert/strict');const fs=require('node:fs/promises');const path=require('node:path');const os=require('node:os');const {execFile}=require('node:child_process');const {promisify}=require('node:util');const exec=promisify(execFile);
const {metadata,transcode,exportZip,OfflineCache,safeName}=require('../src/library-tools.cjs');
test('audio metadata, real conversion and safe ZIP export',async()=>{const dir=await fs.mkdtemp(path.join(os.tmpdir(),'timbre-tools-'));try{
 const source=path.join(dir,'tone.wav');await exec('/usr/bin/ffmpeg',['-hide_banner','-loglevel','error','-f','lavfi','-i','sine=frequency=220:duration=1','-metadata','album=Test album','-metadata','artist=Test artist','-y',source]);
 const info=await metadata(source);assert.equal(info.album,'Test album');assert.equal(info.artist,'Test artist');assert.equal(info.duration,1);assert.ok(info.size>1000);
 const converted=path.join(dir,'tone.opus');await transcode(source,converted,'Opus 128',undefined);assert.equal((await metadata(converted)).format,'OPUS');
 const tracks=[{id:'local:test',artist:'../escape',album:'../album',title:'../tone'}];const destination=path.join(dir,'export.zip');await exportZip({tracks,files:new Map([['local:test',source]]),destination,format:'Original'});
 const zip=await fs.readFile(destination);assert.equal(zip.subarray(0,2).toString(),'PK');assert.equal(safeName('../escape'),'__escape');
 const {stdout}=await exec('python3',['-c','import zipfile,sys; z=zipfile.ZipFile(sys.argv[1]); assert all(not n.startswith("/") and ".." not in n.split("/") for n in z.namelist()); assert z.read(z.namelist()[0])==open(sys.argv[2],"rb").read();print("ok")',destination,source]);assert.match(stdout,/ok/);
 const controller=new AbortController();controller.abort();await assert.rejects(exportZip({tracks,files:new Map([['local:test',source]]),destination:path.join(dir,'cancel.zip'),format:'Opus 128',signal:controller.signal}));assert.ok(!(await fs.readdir(dir)).some(n=>n.startsWith('.timbre-export-')));
 }finally{await fs.rm(dir,{recursive:true,force:true});}});
test('offline cache enforces eviction order and reports actual stored bytes',async()=>{const dir=await fs.mkdtemp(path.join(os.tmpdir(),'timbre-cache-'));try{const cache=new OfflineCache(dir,()=>{throw new Error('not used')});await cache.init(128);const a=cache.filename('dQw4w9WgXcQ'),b=cache.filename('pk9qhimEE-w');await fs.writeFile(a,'1234');await fs.utimes(a,new Date(0),new Date(0));await fs.writeFile(b,'5678');cache.limit=4;await cache.trim();assert.equal(await cache.get('dQw4w9WgXcQ'),null);assert.equal((await cache.status()).bytes,4);assert.ok(await cache.get('pk9qhimEE-w'));await cache.clear();assert.equal((await cache.status()).tracks,0);assert.throws(()=>cache.filename('../../secret'));}finally{await fs.rm(dir,{recursive:true,force:true});}});
test('overlapping offline cache requests reserve one slot before disk lookup',async()=>{
 const cache=new OfflineCache('/tmp',async()=>{throw new Error('must not resolve after cancellation');});let release,lookups=0;
 cache.get=async()=>{lookups++;return new Promise(r=>{release=r;});};
 const first=cache.store('dQw4w9WgXcQ');await cache.store('dQw4w9WgXcQ');await cache.store('pk9qhimEE-w');
 assert.equal(lookups,1);assert.equal(cache.jobs.size,1);cache.close();release(null);await first;assert.equal(cache.jobs.size,0);
});
test('cancelling an export during the final ZIP write settles and removes staging files',async()=>{const dir=await fs.mkdtemp(path.join(os.tmpdir(),'timbre-cancel-'));try{
 const files=new Map(),tracks=[];for(let i=0;i<3;i++){const file=path.join(dir,`t${i}.mp3`);await fs.writeFile(file,Buffer.alloc(24*1024*1024,i));files.set('local:'+i,file);tracks.push({id:'local:'+i,title:'T'+i,artist:'A',album:'B'});}
 const controller=new AbortController(),job=exportZip({tracks,files,destination:path.join(dir,'out.zip'),format:'Original',signal:controller.signal});
 setTimeout(()=>controller.abort(),30);
 const outcome=await Promise.race([job.then(()=>'resolved',()=>'rejected'),new Promise(resolve=>setTimeout(()=>resolve('hung'),5000))]);
 assert.notEqual(outcome,'hung');assert.ok(!(await fs.readdir(dir)).some(n=>n.startsWith('.timbre-export-')));
}finally{await fs.rm(dir,{recursive:true,force:true});}});
test('export reports moved files instead of leaving them out of the ZIP',async()=>{const dir=await fs.mkdtemp(path.join(os.tmpdir(),'timbre-missing-'));try{
 const present=path.join(dir,'present.mp3');await fs.writeFile(present,'audio');
 const tracks=[{id:'local:a',title:'Present',artist:'A',album:'B'},{id:'local:b',title:'Moved song',artist:'A',album:'B'}];
 await assert.rejects(exportZip({tracks,files:new Map([['local:a',present],['local:b',path.join(dir,'gone.mp3')]]),destination:path.join(dir,'out.zip'),format:'Original'}),/Moved song/);
 assert.deepEqual((await fs.readdir(dir)).sort(),['present.mp3']);
}finally{await fs.rm(dir,{recursive:true,force:true});}});
