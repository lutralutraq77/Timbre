const {contextBridge}=require('electron');
const downloaded={id:'local:download',kind:'local',title:'Downloaded song',artist:'Test artist',downloaded:true,sourceId:'abcdefghijk',duration:120};
const imported={id:'local:import',kind:'local',title:'Imported song',artist:'Test artist',duration:120};
let state={library:[downloaded,imported],favourites:[downloaded],playlists:[{id:'one',name:'Test playlist',tracks:[downloaded,imported]}],queue:[downloaded,imported],index:1,settings:{volume:.7,autoplay:false},timbre:{}};
let deletes=0,downloads=0,failDelete=false;
const noEvents=()=>()=>{};
contextBridge.exposeInMainWorld('musical',{
 platform:'android',load:async()=>state,save:async value=>{state=value},prepareSearch:async()=>{},cacheStatus:async()=>({bytes:0,tracks:0}),connections:async()=>({}),updateStatus:async()=>({}),localTree:async()=>[],devices:async()=>[],discover:async()=>[],related:async()=>[],presence:async()=>{},warm:async()=>{},cacheTrack:async()=>{},
 savedStorage:async()=>({bytes:1024*state.library.length,tracks:state.library.length}),onDownloadProgress:noEvents,onExportProgress:noEvents,onUpdateStatus:noEvents,
 download:async()=>{downloads++;return downloaded},deleteDownload:async()=>{if(failDelete)throw Error('Could not delete this download');deletes++;},
 testState:()=>({state,deletes,downloads}),testFailDelete:value=>{failDelete=value},
});
