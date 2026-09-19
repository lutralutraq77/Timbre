const {test}=require('node:test');
const assert=require('node:assert/strict');
const {MetadataCache}=require('../src/metadata-cache.cjs');
const tick=()=>new Promise(r=>setImmediate(r));
test('unchanged metadata shares work and returns isolated copies, changes invalidate it',async()=>{
 let calls=0,version=1;
 const cache=new MetadataCache(async()=>{calls++;await tick();return {chapters:[{title:'Chapter'}]};},{inspect:async()=>({size:1,mtimeMs:version})});
 const results=await Promise.all(Array.from({length:20},()=>cache.get('song')));assert.equal(calls,1);
 results[0].chapters[0].title='Changed';assert.equal(results[1].chapters[0].title,'Chapter');
 assert.equal((await cache.get('song')).chapters[0].title,'Chapter');assert.equal(calls,1);
 version++;await cache.get('song');assert.equal(calls,2);
});
test('metadata workers are bounded, failures retry, and LRU cache stays bounded',async()=>{
 let active=0,peak=0,calls=0,fail=true;
 const cache=new MetadataCache(async file=>{calls++;active++;peak=Math.max(peak,active);await tick();active--;if(file==='bad'&&fail)throw Error('probe');return {title:file};},{inspect:async()=>({size:1}),limit:3});
 const results=await Promise.all(Array.from({length:10},(_,i)=>cache.get(String(i))));
 assert.equal(peak,2);assert.equal(results.length,10);assert.equal(cache.cache.size,3);assert.equal(cache.pending.size,0);
 await assert.rejects(cache.get('bad'),/probe/);fail=false;assert.equal((await cache.get('bad')).title,'bad');assert.equal(calls,12);
 await cache.get('8');await cache.get('new');assert.equal(cache.cache.has('8'),true);assert.equal(cache.cache.size,3);
});
