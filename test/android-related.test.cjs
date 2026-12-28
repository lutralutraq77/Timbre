const {test}=require('node:test');
const assert=require('node:assert/strict');
const {parseRadio,relatedSongs}=require('../rust/core/tests/related.cjs');
const seed={id:'aaaaaaaaaaa',kind:'youtube',title:'Song',artist:'Artist'};
const song=id=>({id,kind:'youtube',title:id});
const panel=id=>({playlistPanelVideoRenderer:{videoId:id,title:{simpleText:'Song'},longBylineText:{runs:[{text:'Artist'}]},lengthText:{simpleText:'3:20'}}});
test('radio parses simple text, removes duplicates and excludes unplayable entries',()=>{
 const songs=parseRadio([panel('bbbbbbbbbbb'),panel('bbbbbbbbbbb'),{playlistPanelVideoRenderer:{...panel('ccccccccccc').playlistPanelVideoRenderer,isPlayable:false}}]);
 assert.equal(songs.length,1);assert.equal(songs[0].duration,200);
});
test('downloaded songs request radio using original video ID and exclude the seed',async()=>{
 let body;
 const result=await relatedSongs({...seed,id:'local:file',kind:'local',downloaded:true,sourceId:seed.id},{client:async()=>({}),fetch:async(_url,options)=>{body=JSON.parse(options.body);return Response.json([panel(seed.id),panel('bbbbbbbbbbb')]);},library:async()=>[],search:async()=>{throw Error('Should not search');}});
 assert.equal(body.videoId,seed.id);assert.equal(body.playlistId,'RDAMVM'+seed.id);assert.deepEqual(result.map(t=>t.id),['bbbbbbbbbbb']);
});
test('empty or failed radio uses independent search fallback',async()=>{
 for(const status of [200,503]){
 const result=await relatedSongs(seed,{client:async()=>({}),fetch:async()=>new Response('{}',{status}),search:async q=>{assert.equal(q,'Artist Song');return [seed,song('bbbbbbbbbbb')];},library:async()=>[]});
 assert.deepEqual(result.map(t=>t.id),['bbbbbbbbbbb']);
 }
});
test('offline downloads continue with local music, excluding books and the original song',async()=>{
 const result=await relatedSongs({...seed,id:'local:one',kind:'local',sourceId:seed.id},{client:async()=>{throw Error('offline');},search:async()=>{throw Error('offline');},library:async()=>[{id:'local:one',kind:'local',sourceId:seed.id},{id:'local:two',kind:'local'},{id:'local:book',kind:'local',book:true}]});
 assert.deepEqual(result.map(t=>t.id),['local:two']);
});
test('audiobooks never start a radio queue',async()=>{
 assert.deepEqual(await relatedSongs({...seed,book:true},{}),[]);
});
