// Renderer-only Android fixture. Native playback/storage are tested separately.
const {contextBridge}=require('electron');
const timerCalls=[],searchCalls=[];let searchMode='normal',resolveSearch;
let pageMode='normal';const pageCalls=[],pageSongs=(artist,n)=>Array.from({length:n},(_,i)=>({id:'pagesong'+String(i).padStart(3,'0'),title:'Page song '+(i+1),artist,kind:'youtube',duration:100+i,album:'Online album'}));
const noEvents=()=>()=>{};
contextBridge.exposeInMainWorld('musical',{
 platform:'android',cancelSearch:async()=>{},suggest:async()=>({terms:[],songs:[]}),testSearchMode:mode=>{searchMode=mode},testResolveSearch:()=>resolveSearch?.(),search:async q=>{searchCalls.push(q);if(searchMode==='error')throw Error('Fixture connection failed');if(searchMode==='slow')await new Promise(resolve=>{resolveSearch=resolve});return [{id:'12345678901',title:q,artist:'Fixture',kind:'youtube'}]},testSearchCalls:()=>searchCalls,load:async()=>({library:[{id:'12345678901',kind:'youtube',title:'Album song',artist:'Fixture artist',album:'Fixture album',artwork:'musical://app/icon.svg',duration:120}],favourites:[],playlists:[],queue:[],index:-1,settings:{volume:.7,autoplay:false},timbre:{}}),
 save:async()=>{},cacheStatus:async()=>({bytes:0,tracks:0}),connections:async()=>({}),updateStatus:async()=>({message:'Android fixture'}),localTree:async()=>[],devices:async()=>[],discover:async()=>[],related:async()=>[],
 onDownloadProgress:noEvents,onExportProgress:noEvents,onUpdateStatus:noEvents,onSleepTimer:noEvents,
 artistMetadata:async()=>({artistId:'UC'+'a'.repeat(22),name:'Fixture artist',description:'Fixture biography',artwork:'musical://app/icon.svg'}),savedStorage:async()=>({bytes:4096,tracks:1,totalBytes:100000,freeBytes:90000}),
 searchCollections:async q=>({artists:[{id:'UC'+'b'.repeat(22),name:q+' band',artwork:'musical://app/icon.svg'}],albums:q==='Page'?[{id:'MPREb_fixture1',title:'Page record',artist:'Page band',artistId:'UC'+'b'.repeat(22),year:'2020',artwork:'musical://app/icon.svg'}]:[]}),
 artistPage:async ref=>{pageCalls.push(ref);if(pageMode==='error')throw Error('Fixture page failed');const id=ref.id||'UC'+'a'.repeat(22),name=ref.name||'Fixture artist';return {artistId:id,name,description:'Fixture biography',artwork:'musical://app/icon.svg',listeners:'1M monthly audience',moreSongs:'VLfixture',songs:pageSongs(name,5),albums:[{id:'MPREb_fixture1',title:'Online album',artist:name,year:'2020',artwork:'musical://app/icon.svg'}],singles:[],similar:[{id:'UC'+'c'.repeat(22),name:'Similar band',artwork:''}]};},
 artistSongs:async()=>pageSongs('More',12),albumPage:async id=>({id,title:'Online album',artist:'Page band',artistId:'UC'+'b'.repeat(22),year:'2020',artwork:'musical://app/icon.svg',songs:pageSongs('Page band',3)}),testPageMode:mode=>{pageMode=mode},testPageCalls:()=>pageCalls,
 sleepTimer:async value=>{timerCalls.push(value)},testTimerCalls:()=>timerCalls,
 presence:async()=>{},warm:async()=>{},stream:async()=>{throw Error('No audio in settings fixture')},
});
