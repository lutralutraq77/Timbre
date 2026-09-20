const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const load=()=>import('data:text/javascript;base64,'+fs.readFileSync('ui/library.js').toString('base64'));
test('large library grouping preserves album indexes, artist totals and book resume',async()=>{
 const {makeLibrary}=await load();const tracks=Array.from({length:5000},(_,i)=>({id:String(i),kind:'local',title:'Track '+i,artist:'Artist '+(i%500),album:'Album '+(i%1000),duration:60,trackNumber:i,artwork:i<500?'art-'+i:''}));
 tracks.push({id:'book',book:true,title:'Chapter',album:'Book',artist:'Reader',duration:100,startTime:10});
 const d=makeLibrary(tracks,[],{book:60},{'0':3});assert.equal(d.tracks.length,5000);assert.equal(d.albums.length,1000);assert.equal(d.artists.length,500);
 for(const t of d.tracks)assert.ok(d.albums[t.ai].tracks.includes(t));
 assert.equal(d.artists[0].plays,3);assert.equal(d.artists[0].tracks.length,10);assert.equal(d.artists[0].albums.length,2);assert.equal(d.artists[0].artwork,'art-0');assert.equal(d.books[0].pct,50);assert.equal(d.bookTracks[0].bi,0);
});
