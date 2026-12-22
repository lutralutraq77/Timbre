import React from 'react';

// A row that scrolls sideways. Touch swipes it; a mouse can drag it or use the arrows, which show only when there is more to see.
export function Scroller({className='',small=false,children,...rest}){
 const row=React.useRef(null),drag=React.useRef(null),[more,setMore]=React.useState({back:false,next:false});
 const check=()=>{const el=row.current;if(!el)return;const back=el.scrollLeft>4,next=el.scrollLeft+el.clientWidth<el.scrollWidth-4;setMore(m=>m.back===back&&m.next===next?m:{back,next});};
 React.useEffect(check);
 React.useEffect(()=>{const watch=new ResizeObserver(check);watch.observe(row.current);return()=>watch.disconnect();},[]);
 const step=dir=>row.current.scrollBy({left:dir*row.current.clientWidth*.8,behavior:'smooth'});
 const down=e=>{if(e.pointerType!=='mouse'||e.button)return;const el=row.current,start={x:e.clientX,left:el.scrollLeft,moved:false};drag.current=start;
  const move=ev=>{const by=ev.clientX-start.x;if(!start.moved&&Math.abs(by)<6)return;start.moved=true;el.dataset.dragging='1';el.scrollLeft=start.left-by;};
  const up=()=>{window.removeEventListener('pointermove',move);window.removeEventListener('pointerup',up);delete el.dataset.dragging;setTimeout(()=>{drag.current=null;},0);};
  window.addEventListener('pointermove',move);window.addEventListener('pointerup',up);};
 const click=e=>{if(drag.current?.moved){e.preventDefault();e.stopPropagation();}};
 return <div className="scroller" data-size={small?'small':undefined} data-back={more.back||undefined} data-next={more.next||undefined}><div {...rest} ref={row} className={'scroller-row '+className} onScroll={check} onPointerDown={down} onClickCapture={click} onDragStart={e=>e.preventDefault()}>{children}</div>
  {more.back&&<button className="scroller-arrow" data-side="back" aria-label="Scroll back" title="Back" onClick={()=>step(-1)}><i className="bi bi-chevron-left"/></button>}
  {more.next&&<button className="scroller-arrow" data-side="next" aria-label="Scroll forward" title="More" onClick={()=>step(1)}><i className="bi bi-chevron-right"/></button>}</div>;
}
export function Artwork({track,round=false,large=false}){
 const [failed,setFailed]=React.useState('');
 const original=track?.artwork;
 const high=large?original?.replace('/hqdefault.jpg','/maxresdefault.jpg'):original;
 const src=failed===high?original:high;
 return <span className={'home-art'+(round?' round':'')}>{src&&failed!==original?<img src={src} alt={large?(track.title+' artwork'):''} loading={large?'eager':'lazy'} onError={()=>setFailed(src)}/>:<i className={'bi '+(round?'bi-person':'bi-music-note-beamed')}/>}</span>;
}
function Shelf({app,title,caption,tracks}){
 if(!tracks.length)return null;
 return <section className="home-section"><div className="home-section-heading"><div>{caption&&<p>{caption}</p>}<h2>{title}</h2></div><button onClick={()=>app.homePlay(tracks)}><i className="bi bi-play-fill"/> Play All</button></div><Scroller className="home-shelf">{tracks.slice(0,12).map((t,i)=><article className="home-card" key={t.id} onContextMenu={e=>app.openTrackMenu(e,t)}><button className="home-cover" onPointerDown={e=>app.songPress(e,t)} onClick={e=>app.songTap(e,t,()=>app.homePlay(tracks,i))} aria-label={'Play '+t.title}><Artwork track={t}/><span className="cover-play"><i className="bi bi-play-fill"/></span></button><button className="home-track-title" onPointerDown={e=>app.songPress(e,t)} onClick={e=>app.songTap(e,t,()=>app.homePlay(tracks,i))}>{t.title}</button><p>{t.artist}</p><div className="home-card-actions">{app.renderQueueActions(t)}<button title={'Favourite '+t.title} aria-pressed={!!app.state.fav[t.id]} onClick={()=>app.setState(s=>({fav:{...s.fav,[t.id]:!s.fav[t.id]}}))}><i className={'bi '+(app.state.fav[t.id]?'bi-heart-fill':'bi-heart')}/></button></div></article>)}</Scroller></section>;
}
export function ArtistsHome({app}){
 const artists=app.D.artists;
 return <section className="music-home artists-home"><div className="home-title"><div><h1>Artists</h1></div></div>{!artists.length?<div className="home-empty"><i className="bi bi-mic"/><h2>No Artists Yet</h2><p>Save or favourite a song to start.</p><button onClick={()=>app.focusSearch()}>Search Music</button></div>:<div className="home-artist-grid">{artists.map(a=><button className="home-artist" key={a.id} onClick={()=>app.setState({view:'artist',artistId:a.id})}><Artwork track={a.artwork?{artwork:a.artwork}:a.tracks.find(t=>t.artwork)} round/><strong>{a.name}</strong><span>{a.tracks.length} {a.tracks.length===1?'track':'tracks'}{a.albums.length?` · ${a.albums.length} ${a.albums.length===1?'album':'albums'}`:''}</span></button>)}</div>}</section>;
}
export function MusicHome({app}){
 const s=app.state,D=app.D;
 const fav=Object.keys(s.fav).filter(id=>s.fav[id]).map(id=>D.all.get(id)||app.known?.get(id)).filter(t=>t&&!t.book);
 const again=[...D.tracks].filter(t=>t.plays>0).sort((a,b)=>b.plays-a.plays);
 const queue=app.player.queue.filter(t=>!t.book);
 const quick=[...new Map([...queue,...fav,...again,...s.homeFeed].map(t=>[t.id,t])).values()].slice(0,6);
 const greeting=new Date().getHours()<12?'Good morning':new Date().getHours()<18?'Good afternoon':'Good evening';
 return <div className="music-home"><div className="home-title"><div><h1>{greeting}</h1></div><button disabled={s.homeLoading} onClick={()=>app.loadHome(s.homeMood)} title="Refresh recommendations"><i className="bi bi-arrow-clockwise"/> Refresh</button></div>
  <Scroller small className="home-chips" role="group" aria-label="Music moods">{['All','Chill','Focus','Workout','Jazz','Indie','Electronic'].map(m=><button aria-pressed={s.homeMood===m} onClick={()=>app.loadHome(m)} key={m}>{m}</button>)}</Scroller>
  {!!quick.length&&<section className="home-section"><div className="home-section-heading"><div><h2>Quick Picks</h2></div><button onClick={()=>app.homePlay(quick)}><i className="bi bi-play-fill"/> Play All</button></div><div className="home-quick-grid">{quick.map((t,i)=><div className="home-quick-item" key={t.id} onContextMenu={e=>app.openTrackMenu(e,t)}><button onPointerDown={e=>app.songPress(e,t)} onClick={e=>app.songTap(e,t,()=>app.homePlay(quick,i))} className="home-quick"><Artwork track={t}/><span><strong>{t.title}</strong><small>{t.artist}</small></span><i className="bi bi-play-fill"/></button>{app.renderQueueActions(t,true,'quick-queue-add')}</div>)}</div></section>}
  <Shelf app={app} title={s.homeMood==='All'?'Made for Your Next Listen':s.homeMood+' Picks'} caption={s.homeSeed?'Because you listened to '+s.homeSeed:''} tracks={s.homeFeed}/>
  {s.homeLoading&&<div role="status" className="home-loading"><span/> Finding your next listen…</div>}
  {s.homeError&&<div className="home-empty"><p>{s.homeError}</p><button onClick={()=>app.loadHome(s.homeMood)}>Try Again</button></div>}
  <Shelf app={app} title="Listen Again" tracks={again}/>
  {!!D.albums.length&&<section className="home-section"><div className="home-section-heading"><div><h2>Albums</h2></div><button onClick={()=>app.openAlbums()}>See All</button></div><Scroller className="home-shelf">{D.albums.slice(0,12).map(a=><article className="home-card" key={a.id}><button className="home-cover" onClick={()=>app.setState({view:'album',albumId:a.id})}><Artwork track={a.tracks.find(t=>t.artwork)}/></button><button className="home-track-title" onClick={()=>app.setState({view:'album',albumId:a.id})}>{a.title}</button><p>{a.artist}</p></article>)}</Scroller></section>}
  {!!D.artists.length&&<section className="home-section"><div className="home-section-heading"><div><h2>Artists</h2></div><button onClick={()=>app.setState({view:'artists'})}>See All</button></div><Scroller className="home-shelf">{D.artists.slice(0,10).map(a=><button className="home-artist" key={a.id} onClick={()=>app.setState({view:'artist',artistId:a.id})}><Artwork track={a.artwork?{artwork:a.artwork}:a.tracks.find(t=>t.artwork)} round/><strong>{a.name}</strong><span>Artist</span></button>)}</Scroller></section>}
  {!D.tracks.length&&!fav.length&&<div className="home-collection-note"><i className="bi bi-collection"/><div><h3>Start Your Library</h3><p>Import music or favourite songs.</p></div><button onClick={()=>app.importMusic(false)}>Import Music…</button></div>}
 </div>;
}
