// Renderer-only Android fixture. Native playback/storage are tested separately.
const {contextBridge}=require('electron');
const timerCalls=[],searchCalls=[];let searchMode='normal',resolveSearch;
const noEvents=()=>()=>{};
contextBridge.exposeInMainWorld('musical',{
 platform:'android',cancelSearch:async()=>{},suggest:async()=>({terms:[],songs:[]}),testSearchMode:mode=>{searchMode=mode},testResolveSearch:()=>resolveSearch?.(),search:async q=>{searchCalls.push(q);if(searchMode==='error')throw Error('Fixture connection failed');if(searchMode==='slow')await new Promise(resolve=>{resolveSearch=resolve});return [{id:'12345678901',title:q,artist:'Fixture',kind:'youtube'}]},testSearchCalls:()=>searchCalls,load:async()=>({library:[{id:'12345678901',kind:'youtube',title:'Album song',artist:'Fixture artist',album:'Fixture album',artwork:'musical://app/icon.svg',duration:120}],favourites:[],playlists:[],queue:[],index:-1,settings:{volume:.7,autoplay:false},timbre:{}}),
 save:async()=>{},cacheStatus:async()=>({bytes:0,tracks:0}),connections:async()=>({}),updateStatus:async()=>({message:'Android fixture'}),localTree:async()=>[],devices:async()=>[],discover:async()=>[],related:async()=>[],
 onDownloadProgress:noEvents,onExportProgress:noEvents,onUpdateStatus:noEvents,onSleepTimer:noEvents,
 artistMetadata:async()=>({artistId:'UC'+'a'.repeat(22),name:'Fixture artist',description:'Fixture biography',artwork:'musical://app/icon.svg'}),savedStorage:async()=>({bytes:4096,tracks:1,totalBytes:100000,freeBytes:90000}),
 sleepTimer:async value=>{timerCalls.push(value)},testTimerCalls:()=>timerCalls,
 presence:async()=>{},warm:async()=>{},stream:async()=>{throw Error('No audio in settings fixture')},
});
