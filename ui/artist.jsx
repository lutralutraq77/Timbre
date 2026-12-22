import React from 'react';
import {Artwork,Scroller} from './home';
const plural=(n,word)=>n+' '+word+(n===1?'':'s');
export function SongRow({app,track:t,title,owned,play,number}){
 return <div className="android-search-row" data-current={app.player.current?.id===t.id} onContextMenu={e=>app.openTrackMenu(e,t)}><button className="android-search-play" onPointerDown={e=>app.songPress(e,t)} onClick={e=>app.songTap(e,t,play)}>{number?<span className="song-number">{number}</span>:<Artwork track={t}/>}<span><strong>{title||t.title}</strong><small>{owned&&<i className="bi bi-check-circle-fill" title="In your library" aria-label="In your library"/>}{t.artist}{!number&&t.album?' · '+t.album:''}</small></span></button>{!app.phone&&app.renderQueueActions(t,true,'search-queue-add')}<span className="search-time">{t.duration?app.fmtTime(t.duration):''}</span><button className="android-search-actions" aria-label={`Song actions: ${t.title}`} onClick={e=>app.openTrackMenu(e,t)}><i className="bi bi-three-dots"/></button></div>;
}
function Songs({app,title,tracks,more}){
 const [all,setAll]=React.useState(false),[full,setFull]=React.useState(null),[busy,setBusy]=React.useState(false);
 if(!tracks.length)return null;
 const list=all?full||tracks:tracks.slice(0,5);
 const open=async()=>{if(more&&!full){setBusy(true);try{const songs=await more();if(songs.length>tracks.length)setFull(songs);}catch(e){app.say(e.message);}finally{setBusy(false);}}setAll(true);};
 return <section><div className="search-heading"><h2>{title}</h2>{!all&&(more||tracks.length>5)&&<button disabled={busy} onClick={open}>{busy?'Loading…':'See All'}</button>}</div><div className="search-songs">{list.map((t,i)=><SongRow key={t.id} app={app} track={t} owned={app.owns(t)} play={()=>app.homePlay(list,i)}/>)}</div></section>;
}
function Cards({title,children}){return children.length?<section><div className="search-heading"><h2>{title}</h2></div><Scroller className="home-shelf">{children}</Scroller></section>:null;}
function AlbumCard({album,open}){return <button className="search-card" onClick={open}><Artwork track={album.artwork?album:null}/><strong>{album.title}</strong><small>{album.year||album.artist}</small></button>;}
function Hero({name,artwork,round,meta,children,tracks,app}){
 const shuffle=()=>{app.setState({shuffle:true});app.homePlay(tracks,Math.floor(Math.random()*tracks.length));};
 return <div className="hero"><div className={'hero-cover'+(round?' round':'')}>{artwork?<img src={artwork} alt=""/>:<i className={'bi '+(round?'bi-person':'bi-music-note-beamed')}/>}</div><div className="hero-text"><h1 className="title-1">{name}</h1>{children}{meta&&<div className="dim-label">{meta}</div>}{tracks.length>0&&<div className="button-row"><button className="btn pill suggested" onClick={()=>app.homePlay(tracks)}><i className="bi bi-play-fill"/>Play</button><button className="btn pill" onClick={shuffle}><i className="bi bi-shuffle"/>Shuffle</button></div>}</div></div>;
}
function Status({page,retry}){return <div className="android-search-status" role="status" aria-live="polite">{page?.busy?'Loading…':page?.error?<><span>{page.error}</span><button onClick={retry}>Retry</button></>:''}</div>;}
function About({text}){
 const [open,setOpen]=React.useState(false);
 return <section><div className="search-heading"><h2>About</h2>{text.length>280&&<button aria-expanded={open} onClick={()=>setOpen(!open)}>{open?'Less':'More'}</button>}</div><p className="artist-about" data-open={open||undefined}>{text}</p></section>;
}
// One page for every artist: what is in the library first, then what YouTube Music has.
export function ArtistPage({app,api}){
 const s=app.state,key=s.artistId,own=app.D.artists.find(a=>a.id===key),ref=app.artistRefs.get(key)||{},page=s.pages[key],data=page?.data;
 const mine=own?[...own.tracks].sort((a,b)=>b.plays-a.plays):[],popular=data?.songs||[],titles=new Set((own?.albums||[]).map(a=>a.title.toLowerCase()));
 const about=data?.description||own?.bio;
 return <section data-screen-label="Artist" className="page artist-page" key={key}>
  <Hero app={app} round name={data?.name||own?.name||ref.name||'Artist'} artwork={data?.artwork||own?.artwork||ref.artwork} meta={[data?.listeners,mine.length?plural(mine.length,'song')+' in your library':''].filter(Boolean).join(' · ')} tracks={popular.length?popular:mine}/>
  <Songs app={app} title="In Your Library" tracks={mine}/>
  <Songs app={app} title="Popular" tracks={popular} more={data?.moreSongs?async()=>{const songs=await api.artistSongs(data.moreSongs);songs.forEach(t=>app.known.set(t.id,t));return songs;}:null}/>
  <Cards title="Albums">{[...(own?.albums||[]).map(a=><AlbumCard key={a.id} album={a} open={()=>app.setState({view:'album',albumId:a.id})}/>),...(data?.albums||[]).filter(a=>!titles.has(a.title.toLowerCase())).map(a=><AlbumCard key={a.id} album={a} open={()=>app.openAlbum(a)}/>)]}</Cards>
  <Cards title="Singles &amp; EPs">{(data?.singles||[]).filter(a=>!titles.has(a.title.toLowerCase())).map(a=><AlbumCard key={a.id} album={a} open={()=>app.openAlbum(a)}/>)}</Cards>
  <Cards title="Similar Artists">{(data?.similar||[]).map(a=><button className="home-artist" key={a.id} onClick={()=>app.openArtist(a)}><Artwork track={a} round/><strong>{a.name}</strong></button>)}</Cards>
  {about&&<About text={about}/>}
  <Status page={page} retry={()=>app.loadPage(key)}/>
 </section>;
}
export function AlbumPage({app}){
 const key=app.state.albumId,ref=app.albumRefs.get(key)||{},page=app.state.pages[key],data=page?.data,album=data||ref,songs=data?.songs||[];
 const total=songs.reduce((n,t)=>n+t.duration,0);
 return <section data-screen-label="Album" className="page artist-page" key={key}>
  <Hero app={app} name={album.title||'Album'} artwork={album.artwork} tracks={songs} meta={[album.year,songs.length?plural(songs.length,'song'):'',total?Math.round(total/60)+' min':''].filter(Boolean).join(' · ')}>{album.artist&&<button className="link-button" onClick={()=>app.openArtist({id:album.artistId,name:album.artist})}>{album.artist}</button>}</Hero>
  <div className="search-songs">{songs.map((t,i)=><SongRow key={t.id} app={app} track={t} number={i+1} owned={app.owns(t)} play={()=>app.homePlay(songs,i)}/>)}</div>
  <Status page={page} retry={()=>app.loadPage(key)}/>
 </section>;
}
