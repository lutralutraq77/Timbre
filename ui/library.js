export const emptyTrack={id:'',title:'Nothing playing',artist:'',album:'',fmt:'—',dur:0,plays:0,ai:0,n:0};
export const emptyAlbum={id:'',title:'No albums yet',artist:'',year:'',n:0,fmt:'—',tracks:[],addedDays:0};
export const emptyArtist={id:'',name:'',bio:'',plays:0,tracks:[],albums:[]};
export const emptyBook={id:'',title:'Import an audiobook',author:'',narrator:'',blurb:'',chapters:[emptyTrack],atChapter:0,pct:0,leftLabel:'',lengthLabel:''};
export function makeLibrary(library,others,positions={},playCounts={},artistTracks=[],artistMetadata={}){
 const tracks=[],albums=[],books=[],artists=[];const albumMap=new Map(),bookMap=new Map();
 const convert=t=>({...t,dur:t.duration||0,fmt:t.format||(t.kind==='local'?'Audio':'Stream'),n:t.trackNumber||1,plays:playCounts[t.id]||0,album:t.album||'Singles'});
 for(const raw of library){const t=convert(raw);const key=t.artist+'\0'+t.album;
  if(t.book){let b=bookMap.get(key);if(!b){b={id:key,title:t.album==='Singles'?t.title:t.album,author:t.artist,narrator:t.narrator||'',artwork:t.artwork||'',blurb:t.description||'',chapters:[],atChapter:0,index:books.length};bookMap.set(key,b);books.push(b);}t.bi=b.index;b.chapters.push(t);}
  else{let a=albumMap.get(key);if(!a){a={id:key,title:t.album,artist:t.artist,year:t.year||'',tracks:[],index:albums.length,fmt:t.fmt,addedDays:(Date.now()-(t.added||Date.now()))/86400000};albumMap.set(key,a);albums.push(a);}t.ai=a.index;a.tracks.push(t);tracks.push(t);}
 }
 for(const a of albums){a.tracks.sort((a,b)=>a.n-b.n);a.n=a.tracks.length;a.artwork=a.tracks.find(t=>t.artwork)?.artwork||'';}
 for(const b of books){b.chapters.sort((a,b)=>a.n-b.n);const total=b.chapters.reduce((n,c)=>n+c.dur,0);let done=0;b.chapters.forEach((c,i)=>{const p=positions[c.id];if(p!==undefined){done+=Math.min(c.dur,Math.max(0,p-(c.startTime||0)));b.atChapter=i;}});b.pct=Math.min(100,Math.round(done/Math.max(1,total)*100));b.lengthLabel=Math.round(total/60)+' min';b.leftLabel=Math.round((total-done)/60)+' min left';b.dur=total;b.author=b.author||'Unknown author';}
 const artistPool=new Map([...tracks,...artistTracks.filter(t=>!t.book).map(convert)].map(t=>[t.id,t]));
 const artistMap=new Map();for(const t of artistPool.values()){let a=artistMap.get(t.artist);if(!a){a={id:t.artist,name:t.artist,bio:'',artwork:'',albums:[],tracks:[],plays:0};artistMap.set(t.artist,a);artists.push(a);}a.tracks.push(t);a.plays+=t.plays;if(!a.artwork&&t.artwork)a.artwork=t.artwork;}
 for(const a of albums)artistMap.get(a.artist)?.albums.push(a);
 for(const a of artists){const meta=artistMetadata[a.id];if(meta){a.bio=meta.description||'';a.artwork=meta.artwork||a.artwork;}}
 const all=new Map([...tracks,...books.flatMap(b=>b.chapters)].map(t=>[t.id,t]));for(const t of others)if(t&&!all.has(t.id))all.set(t.id,convert(t));
 return {tracks,albums,books,artists,bookTracks:books.flatMap(b=>b.chapters),local:{},localTrackIds:new Set(library.filter(t=>t.kind==='local').map(t=>t.id)),all};
}
