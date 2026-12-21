import React from 'react';
import {Artwork} from './home';

const ALBUMS=120,SONGS=400;
const count=(n,word)=>n.toLocaleString()+' '+word+(n===1?'':'s');
const collator=new Intl.Collator(undefined,{sensitivity:'base',numeric:true}),byName=collator.compare;
export function serverAlbums(tracks){
 const albums=new Map();
 for(const t of tracks){
  const artist=t.albumArtist||t.artist,title=t.album||'Singles',id=artist+'\0'+title;let album=albums.get(id);
  if(!album){album={id,title,artist,year:0,added:0,tracks:[],artwork:''};albums.set(id,album);}
  album.tracks.push(t);album.year=album.year||t.year;album.added=Math.max(album.added,t.added||0);album.artwork=album.artwork||t.artwork;
 }
 for(const a of albums.values())a.tracks.sort((x,y)=>(x.discNumber||1)-(y.discNumber||1)||x.trackNumber-y.trackNumber||byName(x.title,y.title));
 return [...albums.values()];
}
export function matching(tracks,query){
 const words=query.toLowerCase().split(/\s+/).filter(Boolean);
 return words.length?tracks.filter(t=>{const text=(t.title+' '+t.artist+' '+t.album).toLowerCase();return words.every(w=>text.includes(w));}):tracks;
}
// Saved queues have a size limit, so a large list is queued around the chosen song.
export function queueAround(tracks,index,before=50,total=500){const start=Math.max(0,index-before);return {tracks:tracks.slice(start,start+total),index:index-start};}

export function ServerLibrary({app}){
 const s=app.state,server=s.server,tracks=s.serverTracks;
 const [query,setQuery]=React.useState(''),[mode,setMode]=React.useState('Albums'),[sort,setSort]=React.useState('Recent'),[albumId,setAlbum]=React.useState(null),[limit,setLimit]=React.useState(1);
 const albums=React.useMemo(()=>serverAlbums(tracks),[tracks]);
 const songs=React.useMemo(()=>{const list=[...matching(tracks,query)];
  return list.sort((a,b)=>sort==='Title'?byName(a.title,b.title):sort==='Artist'?byName(a.artist,b.artist)||byName(a.album,b.album)||a.trackNumber-b.trackNumber:b.added-a.added);},[tracks,query,sort]);
 const shown=React.useMemo(()=>{const ids=query.trim()?new Set(matching(tracks,query).map(t=>t.id)):null;const list=ids?albums.filter(a=>a.tracks.some(t=>ids.has(t.id))):[...albums];
  return list.sort((a,b)=>sort==='Title'?byName(a.title,b.title):sort==='Artist'?byName(a.artist,b.artist)||a.year-b.year:b.added-a.added);},[albums,tracks,query,sort]);
 const play=(list,index)=>{const q=queueAround(list,index);app.homePlay(q.tracks,q.index);};
 const row=(t,i,list,number)=><div className="row track-row activatable" key={t.id} data-current={app.player.current?.id===t.id} onContextMenu={e=>app.openTrackMenu(e,t)} onClick={()=>play(list,i)}>
  <span className="track-num">{number}</span><button className="row-text server-song" aria-label={`Play ${t.title}`}><span className="row-title">{t.title}</span><span className="row-subtitle">{t.artist}</span></button>
  <span className="track-album">{t.album}</span><span className="track-fmt">{t.format}</span><span className="track-dur">{app.fmtTime(t.duration)}</span>
  <button className="btn flat icon" title="More" aria-label={`Song actions: ${t.title}`} aria-haspopup="menu" onClick={e=>app.openTrackMenu(e,t)}><i className="bi bi-three-dots"/></button></div>;
 if(!server.connected)return <div className="status-page"><i className="bi bi-hdd-network"/><h1 className="title-1">No Server Connected</h1><p>Connect to your Audical server to browse and play its music here.</p><button className="btn pill suggested" onClick={()=>app.openServerDialog()}>Connect to Audical…</button></div>;
 const problem=server.error&&<div className="server-problem" role="alert"><i className="bi bi-exclamation-triangle"/><span>{server.error}</span><button className="btn" onClick={()=>app.syncServer()}>Try Again</button></div>;
 if(!tracks.length)return <section className="page wide-page">{problem}<div className="status-page"><i className="bi bi-hdd-network"/><h1 className="title-1">{server.syncing?'Loading Library…':'No Songs Yet'}</h1><p role="status">{server.syncing?'Getting the song list from Audical.':'Songs you add to Audical will appear here.'}</p>{!server.syncing&&!server.error&&<button className="btn pill" onClick={()=>app.syncServer()}>Refresh</button>}</div></section>;
 const album=albumId&&albums.find(a=>a.id===albumId);
 if(album)return <section className="page server-library" aria-label={album.title}>{problem}
  <div className="page-toolbar"><button className="btn" onClick={()=>setAlbum(null)}><i className="bi bi-chevron-left"/>All Albums</button></div>
  <div className="hero"><div className="hero-cover"><Artwork track={album}/></div><div className="hero-text"><h1 className="title-1">{album.title}</h1><p className="dim-label">{[album.artist,album.year||'',count(album.tracks.length,'song')].filter(Boolean).join(' · ')}</p><div className="button-row"><button className="btn pill suggested" onClick={()=>play(album.tracks,0)}><i className="bi bi-play-fill"/>Play</button></div></div></div>
  <div className="boxed-list track-list">{album.tracks.map((t,i)=>row(t,i,album.tracks,t.trackNumber||i+1))}</div></section>;
 const size=mode==='Albums'?ALBUMS:SONGS,list=mode==='Albums'?shown:songs,left=list.length-size*limit;
 const pick=(set,value)=>{set(value);setLimit(1);};
 return <section className="page wide-page server-library" aria-label="Audical server">{problem}
  <div className="page-toolbar"><div className="search-entry"><i className="bi bi-search"/><input type="search" aria-label="Search your Audical server" placeholder="Search your server" value={query} onChange={e=>pick(setQuery,e.target.value)}/></div>
   <div className="toggle-group small" role="group" aria-label="Show">{['Albums','Songs'].map(m=><button key={m} aria-pressed={mode===m} onClick={()=>pick(setMode,m)}>{m}</button>)}</div>
   <div className="toggle-group small" role="group" aria-label="Sort by">{['Recent','Title','Artist'].map(m=><button key={m} aria-pressed={sort===m} onClick={()=>pick(setSort,m)}>{m}</button>)}</div>
   <button className="btn flat icon" title="Refresh from server" aria-label="Refresh from server" disabled={server.syncing} onClick={()=>app.syncServer()}><i className="bi bi-arrow-clockwise"/></button></div>
  <p className="dim-label server-summary" role="status">{server.syncing?'Refreshing… · ':''}{query.trim()?count(list.length,mode==='Albums'?'album':'song')+' found':count(albums.length,'album')+' · '+count(tracks.length,'song')}</p>
  {!list.length?<div className="status-page compact"><i className="bi bi-search"/><h2 className="title-2">No Results</h2><p>Try a different search.</p></div>
   :mode==='Albums'?<div className="album-grid">{list.slice(0,size*limit).map(a=><div className="album-card" key={a.id} onClick={()=>setAlbum(a.id)}><div className="cover"><Artwork track={a}/><button className="btn circular suggested cover-action" title="Play" aria-label={`Play ${a.title}`} onClick={e=>{e.stopPropagation();play(a.tracks,0);}}><i className="bi bi-play-fill"/></button></div><button className="card-title server-album">{a.title}</button><div className="card-subtitle">{a.artist}{a.year?' · '+a.year:''}</div></div>)}</div>
   :<div className="boxed-list track-list">{list.slice(0,size*limit).map((t,i)=>row(t,i,list,i+1))}</div>}
  {left>0&&<div className="list-footer"><button className="btn" onClick={()=>setLimit(limit+1)}>Show {Math.min(size,left).toLocaleString()} more of {left.toLocaleString()} remaining</button></div>}
 </section>;
}
