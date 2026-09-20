import React from 'react';

export function Artwork({track,round=false,large=false}){
 const [failed,setFailed]=React.useState('');
 const original=track?.artwork;
 const high=large?original?.replace('/hqdefault.jpg','/maxresdefault.jpg'):original;
 const src=failed===high?original:high;
 return <span className={'home-art'+(round?' round':'')}>{src&&failed!==original?<img src={src} alt={large?(track.title+' artwork'):''} loading={large?'eager':'lazy'} onError={()=>setFailed(src)}/>:<i className={'bi '+(round?'bi-person':'bi-music-note-beamed')}/>}</span>;
}
function Shelf({app,title,caption,tracks}){
 if(!tracks.length)return null;
 return <section className="home-section"><div className="home-section-heading"><div>{caption&&<p>{caption}</p>}<h2>{title}</h2></div><button onClick={()=>app.homePlay(tracks)}><i className="bi bi-play-fill"/> Play all</button></div><div className="home-shelf">{tracks.slice(0,12).map((t,i)=><article className="home-card" key={t.id} onContextMenu={e=>app.openTrackMenu(e,t)}><button className="home-cover" onClick={e=>app.songTap(e,t,()=>app.homePlay(tracks,i))} aria-label={'Play '+t.title}><Artwork track={t}/><span className="cover-play"><i className="bi bi-play-fill"/></span></button><button className="home-track-title" onClick={e=>app.songTap(e,t,()=>app.homePlay(tracks,i))}>{t.title}</button><p>{t.artist}</p><div className="home-card-actions">{app.renderQueueActions(t)}<button title={'Favourite '+t.title} aria-pressed={!!app.state.fav[t.id]} onClick={()=>app.setState(s=>({fav:{...s.fav,[t.id]:!s.fav[t.id]}}))}><i className={'bi '+(app.state.fav[t.id]?'bi-heart-fill':'bi-heart')}/></button></div></article>)}</div></section>;
}
export function ArtistsHome({app}){
 const artists=app.D.artists;
 return <section className="music-home artists-home"><div className="home-title"><div><p>YOUR LIBRARY</p><h1>Artists</h1><span>Artists from your music, favourites and playlists</span></div><button onClick={()=>app.searchRef.current?.focus()}><i className="bi bi-search"/> Find an artist</button></div>{!artists.length?<div className="home-empty"><i className="bi bi-mic"/><h2>Your artists live here</h2><p>Save music or favourite a song to start your collection.</p><button onClick={()=>app.searchRef.current?.focus()}>Search music</button></div>:<div className="home-artist-grid">{artists.map(a=><button className="home-artist" key={a.id} onClick={()=>app.setState({view:'artist',artistId:a.id})}><Artwork track={a.artwork?{artwork:a.artwork}:a.tracks.find(t=>t.artwork)} round/><strong>{a.name}</strong><span>{a.tracks.length} tracks · {a.albums.length} albums</span></button>)}</div>}</section>;
}
export function MusicHome({app}){
 const s=app.state,D=app.D;
 const fav=Object.keys(s.fav).filter(id=>s.fav[id]).map(id=>D.all.get(id)||app.known?.get(id)).filter(t=>t&&!t.book);
 const again=[...D.tracks].filter(t=>t.plays>0).sort((a,b)=>b.plays-a.plays);
 const queue=app.player.queue.filter(t=>!t.book);
 const quick=[...new Map([...queue,...fav,...again,...s.homeFeed].map(t=>[t.id,t])).values()].slice(0,6);
 const greeting=new Date().getHours()<12?'Good morning':new Date().getHours()<18?'Good afternoon':'Good evening';
 return <div className="music-home"><div className="home-title"><div><p>YOUR EVERYDAY SOUNDTRACK</p><h1>{greeting}</h1><span>Pick something you love. Find something new.</span></div><button disabled={s.homeLoading} onClick={()=>app.loadHome(s.homeMood)} title="Refresh recommendations"><i className="bi bi-arrow-clockwise"/> Refresh</button></div>
  <div className="home-chips" aria-label="Music moods">{['All','Chill','Focus','Workout','Jazz','Indie','Electronic'].map(m=><button aria-pressed={s.homeMood===m} onClick={()=>app.loadHome(m)} key={m}>{m}</button>)}</div>
  <div className="home-library-links"><button onClick={()=>app.setState({musicTab:'Downloads'})}><i className="bi bi-download"/> Downloads</button><button onClick={()=>app.setState({musicTab:'Albums'})}><i className="bi bi-vinyl"/> Albums</button><button onClick={()=>app.setState({musicTab:'Tracks'})}><i className="bi bi-music-note-list"/> Tracks</button><button onClick={()=>app.setState({view:'artists'})}><i className="bi bi-mic"/> Artists</button><button onClick={()=>app.importMusic(false)}><i className="bi bi-plus-lg"/> Import music</button></div>
  {!!quick.length&&<section className="home-section"><div className="home-section-heading"><div><p>ONE TAP AWAY</p><h2>Quick picks</h2></div><button onClick={()=>app.homePlay(quick)}>Play mix</button></div><div className="home-quick-grid">{quick.map((t,i)=><div className="home-quick-item" key={t.id} onContextMenu={e=>app.openTrackMenu(e,t)}><button onClick={e=>app.songTap(e,t,()=>app.homePlay(quick,i))} className="home-quick"><Artwork track={t}/><span><strong>{t.title}</strong><small>{t.artist}</small></span><i className="bi bi-play-fill"/></button>{app.renderQueueActions(t,true,'quick-queue-add')}</div>)}</div></section>}
  <Shelf app={app} title={s.homeMood==='All'?'Made for your next listen':s.homeMood+' picks'} caption={s.homeSeed?'Because you listened to '+s.homeSeed:'DISCOVER MUSIC'} tracks={s.homeFeed}/>
  {s.homeLoading&&<div role="status" className="home-loading"><span/> Finding your next listen…</div>}
  {s.homeError&&<div className="home-empty"><p>{s.homeError}</p><button onClick={()=>app.loadHome(s.homeMood)}>Try again</button></div>}
  <Shelf app={app} title="Your favourites" caption="ALWAYS A GOOD CHOICE" tracks={fav}/>
  <Shelf app={app} title="Listen again" caption="ON REPEAT" tracks={again}/>
  {!!D.albums.length&&<section className="home-section"><div className="home-section-heading"><div><p>YOUR COLLECTION</p><h2>Albums to get lost in</h2></div><button onClick={()=>app.setState({musicTab:'Albums'})}>See all</button></div><div className="home-shelf">{D.albums.slice(0,12).map(a=><article className="home-card" key={a.id}><button className="home-cover" onClick={()=>app.setState({view:'album',albumId:a.id})}><Artwork track={a.tracks.find(t=>t.artwork)}/></button><button className="home-track-title" onClick={()=>app.setState({view:'album',albumId:a.id})}>{a.title}</button><p>{a.artist}</p></article>)}</div></section>}
  {!!D.artists.length&&<section className="home-section"><div className="home-section-heading"><div><p>FAMILIAR VOICES</p><h2>Your artists</h2></div><button onClick={()=>app.setState({view:'artists'})}>See all</button></div><div className="home-shelf">{D.artists.slice(0,10).map(a=><button className="home-artist" key={a.id} onClick={()=>app.setState({view:'artist',artistId:a.id})}><Artwork track={a.artwork?{artwork:a.artwork}:a.tracks.find(t=>t.artwork)} round/><strong>{a.name}</strong><span>Artist</span></button>)}</div></section>}
  {!D.tracks.length&&!fav.length&&<div className="home-collection-note"><i className="bi bi-collection"/><div><h3>Make this space yours</h3><p>Favourite songs or import your music. Your collection and artists will appear here.</p></div><button onClick={()=>app.importMusic(false)}>Add music</button></div>}
 </div>;
}
