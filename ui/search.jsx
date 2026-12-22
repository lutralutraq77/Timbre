import React from 'react';
import {Artwork,Scroller} from './home';
import {SongRow} from './artist';
import {SourcePicker,SourceResults} from './care';
const FILTERS=['All','Songs','Artists','Albums','Playlists'];
const BROWSE=[['Pop','#c2255c'],['Hip-Hop','#a14a00'],['Indie','#5f3dc4'],['Electronic','#0b6e99'],['Rock','#b02a2a'],['Jazz','#8a5a00'],['Chill','#23705a'],['Focus','#3b5bdb'],['Workout','#9c36b5'],['Classical','#5c5f66']];
const lower=text=>(text||'').toLowerCase();
const uniq=(list,key)=>{const seen=new Set();return list.filter(x=>{const k=key(x);if(!k||seen.has(k))return false;seen.add(k);return true;});};
const fit=(text,q)=>{const t=lower(text);return t===q?4:t.startsWith(q)?3:t.includes(' '+q)?2:t.includes(q)?1:0;};
function Match({text,words}){
 if(!words.length)return text;
 const parts=text.split(new RegExp('('+words.map(w=>w.replace(/[.*+?^${}()|[\]\\]/g,'\\$&')).join('|')+')','i'));
 return parts.map((p,i)=>i%2?<mark key={i}>{p}</mark>:p);
}
// Everything the page shows for a query. Library matches come first; online songs that are already in the library are dropped.
export function findAll(q,{library,online,onlineArtists=[],onlineAlbums=[],albums,artists,playlists}){
 const query=lower(q.trim()),words=query.split(/\s+/).filter(Boolean),has=text=>words.every(w=>lower(text).includes(w));
 const mine=query?library.filter(t=>!t.book&&has(t.title+' '+t.artist+' '+(t.album||''))).sort((a,b)=>fit(b.title,query)-fit(a.title,query)):[];
 const name=t=>lower(t.title)+'\n'+lower(t.artist),owned=new Set(mine.map(name));
 const web=online.filter(t=>!owned.has(name(t))),songs=[...mine,...web];
 const known=new Set(artists.map(a=>lower(a.name)));
 // Real YouTube Music artists come next: those whose name matches, or who made one of the songs found.
 const by=web.flatMap(t=>t.artists?.length?t.artists.filter(a=>a.id).map(a=>({...a,track:t})):t.artist==='YouTube Music'?[]:[{name:t.artist,id:t.artistId,track:t}]),ids=new Set(by.map(a=>a.id));
 const found=uniq([...onlineArtists.filter(a=>has(a.name)||ids.has(a.id)),...by.filter(a=>has(a.name))].filter(a=>!known.has(lower(a.name))),a=>lower(a.name)).map(a=>({...a,online:true}));
 const allArtists=query?[...artists.filter(a=>has(a.name)),...found]:[];
 const ownAlbums=query?albums.filter(a=>has(a.title+' '+a.artist)):[],titles=new Set(ownAlbums.map(a=>lower(a.title)));
 const makers=new Set(found.map(a=>a.id).filter(Boolean)),fromSongs=web.filter(t=>t.album).map(t=>({id:t.albumId,title:t.album,artist:t.artist,artistId:t.artistId,artwork:t.artwork,track:t}));
 const allAlbums=[...ownAlbums,...(query?uniq([...onlineAlbums.filter(a=>has(a.title+' '+a.artist)||makers.has(a.artistId)),...fromSongs.filter(a=>has(a.title+' '+a.artist))].filter(a=>!titles.has(lower(a.title))),a=>lower(a.title)+lower(a.artist)).map(a=>({...a,online:true})):[])];
 const lists=query?playlists.filter(p=>has(p.name)):[];
 const best=[[allArtists[0],'artist',a=>fit(a.name,query)+.3],[allAlbums[0],'album',a=>fit(a.title,query)+.2],[lists[0],'playlist',p=>fit(p.name,query)+.1],[songs[0],'song',t=>fit(t.title,query)]]
  .filter(x=>x[0]).map(([item,kind,score])=>({item,kind,score:score(item)})).sort((a,b)=>b.score-a.score)[0]||null;
 return {words,songs,mine,artists:allArtists,albums:allAlbums,playlists:lists,best};
}
export function SearchPage({app,api}){
 const s=app.state,D=app.D,q=s.q.trim(),link=/^https?:/i.test(q),phone=api.platform==='android';
 const r=React.useMemo(()=>findAll(link?'':q,{library:s.library,online:q?s.online:[],onlineArtists:q?s.onlineArtists:[],onlineAlbums:q?s.onlineAlbums:[],albums:D.albums,artists:D.artists,playlists:s.pls}),[q,link,s.library,s.online,s.onlineArtists,s.onlineAlbums,D,s.pls]);
 const [filter,setFilter]=React.useState('All');React.useEffect(()=>{if(!q)setFilter('All');},[!q]);
 const view=['All','Songs'].includes(filter)||r[lower(filter)].length?filter:'All',all=view==='All';
 const leave=run=>()=>{app.searchRef.current?.blur();app.rememberSearch(q);run();},look=term=>{app.setState({q:term});void app.search(term);};
 const openArtist=a=>a.online&&!api.artistPage?look(a.name):leave(()=>a.online?app.openArtist(a):app.setState({view:'artist',artistId:a.id}))(),openAlbum=a=>a.online&&!(a.id&&api.albumPage)?look(a.title+' '+a.artist):leave(()=>a.online?app.openAlbum(a):app.setState({view:'album',albumId:a.id}))(),openList=p=>leave(()=>app.setState({view:'playlist',plId:p.id}))();
 const play=tracks=>leave(()=>app.homePlay(tracks)),art=a=>(a.artwork?{artwork:a.artwork}:a.track||a.tracks?.find(t=>t.artwork)),songsOf=p=>p.ids.map(id=>D.all.get(id)||app.known?.get(id)).filter(Boolean);
 const row=t=><SongRow key={t.id} app={app} track={t} title={<Match text={t.title} words={r.words}/>} owned={r.mine.includes(t)} play={play([t])}/>;
 const heading=(name,count,limit)=><div className="search-heading"><h2>{name}</h2>{all&&count>limit&&<button onClick={()=>setFilter(name)}>See All</button>}</div>;
 const show=name=>all||view===name,wrap=all?'home-shelf':'search-grid';
 const top=()=>{const {item,kind}=r.best,tracks=kind==='song'?[item]:kind==='playlist'?songsOf(item):item.online?r.songs.filter(t=>kind==='album'?t.album===item.title:t.artist===item.name||t.artists?.some(a=>a.id===item.id)):item.tracks;
  const open=kind==='song'?play([item]):()=>({artist:openArtist,album:openAlbum,playlist:openList})[kind](item),label={artist:'Artist',album:'Album · '+item.artist,playlist:'Playlist',song:'Song · '+item.artist}[kind];
  return <section className="search-top"><h2>Top Result</h2><div className="search-top-card"><button className="search-top-open" onClick={open}><Artwork track={kind==='song'?item:kind==='playlist'?tracks[0]:art(item)} round={kind==='artist'}/><span><strong>{item.title||item.name}</strong><small>{label}</small></span></button>{tracks.length>0&&<button className="btn circular suggested" title="Play" aria-label={'Play '+(item.title||item.name)} onClick={play(tracks)}><i className="bi bi-play-fill"/></button>}</div></section>;};
 const status=s.searchBusy?'Searching…':s.searchError?<><span>{s.searchError}</span><button onClick={()=>app.search(s.q)}>Retry</button></>:link?'Press Enter to open the link':q.length===1?'Keep typing':'';
 const none=q&&!link&&s.searchTitle&&!s.searchBusy&&!s.searchError&&!r.songs.length&&!r.best;
 const keys=e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();app.searchRef.current?.focus();}else if(['ArrowDown','ArrowUp'].includes(e.key)){const buttons=[...e.currentTarget.querySelectorAll('.android-search-terms button,.android-search-play')],index=buttons.indexOf(document.activeElement);if(index>=0){e.preventDefault();e.stopPropagation();buttons[(index+(e.key==='ArrowDown'?1:-1)+buttons.length)%buttons.length]?.focus();}}};
 const picker=api.sourceSearch&&<SourcePicker app={app}/>;
 if(!q)return <section className="android-search" aria-label="Music search" onKeyDown={keys}>{picker}
  {s.history.length>0&&<><div className="search-heading"><h2>Recent</h2><button onClick={()=>app.setState({history:[]})}>Clear</button></div><div className="android-search-terms search-recent" aria-label="Recent searches">{s.history.slice(0,6).map(term=><div key={term}><button onClick={()=>look(term)}><i className="bi bi-clock-history"/><span>{term}</span></button><button className="search-forget" aria-label={'Remove '+term} title="Remove" onClick={()=>app.setState(st=>({history:st.history.filter(x=>x!==term)}))}><i className="bi bi-x-lg"/></button></div>)}</div></>}
  <div className="search-heading"><h2>Browse</h2></div><div className="search-browse">{BROWSE.map(([name,color])=><button key={name} style={{background:color}} onClick={()=>look(name+' music')}><span>{name}</span><i className="bi bi-music-note-beamed" aria-hidden="true"/></button>)}</div></section>;
 return <section className="android-search" aria-label="Music search" onKeyDown={keys}>{picker}
  {s.source&&api.sourceSearch?<SourceResults app={app} api={api}/>:<>
   {!link&&<Scroller small className="search-filters" role="group" aria-label="Show">{FILTERS.filter(f=>['All','Songs'].includes(f)||r[lower(f)].length).map(f=><button key={f} aria-pressed={view===f} onClick={()=>setFilter(f)}>{f}</button>)}</Scroller>}
   {!r.songs.length&&!r.best&&s.suggestions.length>0&&<div className="android-search-terms search-recent" aria-label="Search suggestions">{s.suggestions.slice(0,6).map(term=><div key={term}><button onClick={()=>look(term)}><i className="bi bi-search"/><span>{term}</span></button></div>)}</div>}
   <div className="search-lead">{all&&r.best&&top()}
   {show('Songs')&&r.songs.length>0&&<section className="android-search-results" aria-busy={!!s.searchBusy}>{heading('Songs',r.songs.length,4)}<div className="search-songs">{(all?r.songs.slice(0,4):r.songs).map(row)}</div></section>}</div>
   {show('Artists')&&r.artists.length>0&&<section>{heading('Artists',r.artists.length,6)}<Scroller className={wrap}>{(all?r.artists.slice(0,6):r.artists).map(a=><button className="home-artist" key={a.name} onClick={()=>openArtist(a)}><Artwork track={art(a)} round/><strong>{a.name}</strong></button>)}</Scroller></section>}
   {show('Albums')&&r.albums.length>0&&<section className="android-search-collections">{heading('Albums',r.albums.length,6)}<Scroller className={wrap}>{(all?r.albums.slice(0,6):r.albums).map(a=><button className="search-card" key={a.title+a.artist} onClick={()=>openAlbum(a)}><Artwork track={art(a)}/><strong>{a.title}</strong><small>{a.artist}</small></button>)}</Scroller></section>}
   {show('Playlists')&&r.playlists.length>0&&<section>{heading('Playlists',r.playlists.length,6)}<Scroller className={wrap}>{r.playlists.map(p=><button className="search-card" key={p.id} onClick={()=>openList(p)}><Artwork track={songsOf(p)[0]}/><strong>{p.name}</strong><small>{p.ids.length} {p.ids.length===1?'song':'songs'}</small></button>)}</Scroller></section>}
   <div className="android-search-status" role="status" aria-live="polite">{status}</div>
   {none&&<div className="status-page"><i className="bi bi-search"/><h1 className="title-1">No Results</h1><p>Check the spelling, or try fewer words.</p></div>}
  </>}</section>;
}
