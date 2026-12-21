import React from 'react';
const size=bytes=>bytes>=1073741824?(bytes/1073741824).toFixed(1)+' GB':(bytes/1048576).toFixed(1)+' MB';
const count=(n,word)=>n.toLocaleString()+' '+word+(n===1?'':'s');
const LOSSLESS=/^(FLAC|WAV)$/;
// Best copy first: lossless, then the higher bitrate, then the one added earlier.
export const byQuality=(a,b)=>LOSSLESS.test(b.format)-LOSSLESS.test(a.format)||(b.bitrate||0)-(a.bitrate||0)||(a.added||0)-(b.added||0);
export const taskText=task=>task.label+(task.total>0?` · ${Math.floor(task.done/task.total*100)}%`:'…');

function Dialog({title,close,wide,children,actions}){
 return <div className="timbre-dialog care-dialog" role="dialog" aria-modal="true" aria-label={title} onClick={e=>{if(e.target===e.currentTarget)close();}}><form className={wide?'wide':''} onSubmit={e=>e.preventDefault()}><h2>{title}</h2><div className="care-body">{children}</div><div className="actions">{actions||<button type="button" autoFocus onClick={close}>Close</button>}</div></form></div>;
}
export function FoldersGroup({app}){
 const {folders=[],missing=[],task}=app.state;
 return <div className="pref-group"><h2 id="settings-folders" tabIndex={-1} className="group-title">Music Folders</h2><div className="boxed-list">
  {folders.map(f=><div className="row" key={f.path+f.book}><i className={(f.book?'bi bi-headphones':'bi bi-folder')+' row-icon'}/><span className="row-text"><span className="row-title">{f.path.split('/').pop()||f.path}</span><span className="row-subtitle">{f.path}{f.book?' · audiobooks':''}</span></span><button className="btn flat icon small" title="Stop checking this folder" aria-label={`Stop checking ${f.path}`} onClick={()=>app.removeFolder(f.path)}><i className="bi bi-x-lg"/></button></div>)}
  <div className="row"><span className="row-text"><span className="row-title">Check for Changes</span><span className="row-subtitle">{folders.length?'Finds new, edited and moved files. Also runs when Timbre starts.':'Add a folder and Timbre keeps your library up to date with it.'}</span></span><button className="btn" onClick={()=>app.importMusic(true)}>Add Folder…</button><button className="btn" disabled={!!task} onClick={()=>app.scanFolders()}>Check Now</button></div>
  {missing.length>0&&<div className="row"><i className="bi bi-exclamation-triangle row-icon"/><span className="row-text"><span className="row-title">{count(missing.length,'Missing Song')}</span><span className="row-subtitle">Their files were deleted, or moved somewhere Timbre does not check</span></span><button className="btn" onClick={()=>app.setState({dialog:{kind:'missing'}})}>Review…</button></div>}
 </div></div>;
}
export function LibraryCareGroup({app}){
 const busy=!!app.state.task,row=(title,text,label,run,disabled)=><div className="row"><span className="row-text"><span className="row-title">{title}</span><span className="row-subtitle">{text}</span></span><button className="btn" disabled={disabled} onClick={run}>{label}</button></div>;
 return <div className="pref-group"><h2 id="settings-library" tabIndex={-1} className="group-title">Library</h2><div className="boxed-list">
  {row('Duplicate Songs','Listens to your files, so it finds copies in other formats and with other names','Find Duplicates',()=>app.findDuplicates(),busy)}
  {row('Damaged Files','Plays every file through once to find broken or incomplete ones','Check Files',()=>app.checkFiles(),busy)}
  {row('Statistics','Sizes, formats and what you play most','Show',()=>app.setState({dialog:{kind:'stats'}}))}
 </div></div>;
}
const describe=t=>[t.artist,t.album&&t.album!=='Singles'?t.album:'',[t.format,t.bitrate&&!LOSSLESS.test(t.format)?Math.round(t.bitrate/1000)+' kbps':''].filter(Boolean).join(' '),size(t.size||0)].filter(Boolean).join(' · ');
function Duplicates({app,dialog,close}){
 const [busy,setBusy]=React.useState(''),byId=new Map(app.state.library.map(t=>[t.id,t]));
 const groups=dialog.groups.map(ids=>ids.map(id=>byId.get(id)).filter(Boolean).sort(byQuality)).filter(g=>g.length>1);
 const drop=async(track,group,trash)=>{setBusy(track.id);await app.dropDuplicate(track,group.find(t=>t.id!==track.id),trash);setBusy('');};
 return <Dialog title="Duplicate Songs" wide close={close}>
  {groups.length?<p>The best copy is listed first. Playlists and favourites switch to a copy you keep.</p>:<p>{dialog.groups.length?'All duplicates are sorted out.':'No duplicates found.'}</p>}
  {groups.map(g=><section className="care-list" key={g[0].id} aria-label={g[0].title}>{g.map((t,i)=><div className="care-row" key={t.id}><span className="care-text"><strong>{t.title}{i===0&&<em>Best copy</em>}</strong><small>{describe(t)}</small><small title={app.fileOf(t.id)}>{app.fileOf(t.id)}</small></span><button type="button" disabled={!!busy} onClick={()=>drop(t,g,false)} title="Keeps the file on your disk">Remove</button><button type="button" disabled={!!busy} onClick={()=>drop(t,g,true)} title="Moves the file to the trash">Trash</button></div>)}</section>)}
  {dialog.failed>0&&<p>{count(dialog.failed,'file')} could not be read. Use Check Files to see why.</p>}
 </Dialog>;
}
function Problems({app,dialog,close}){
 const byId=new Map(app.state.library.map(t=>[t.id,t]));
 return <Dialog title="File Check" wide={dialog.problems.length>0} close={close}><p>{dialog.problems.length?`${count(dialog.problems.length,'problem')} in ${count(dialog.checked,'file')}. Timbre did not change anything. Replace these files from a backup or download them again.`:`${count(dialog.checked,'file')} checked. No problems found.`}</p>
  {dialog.problems.length>0&&<section className="care-list">{dialog.problems.map(p=>{const t=byId.get(p.id);return t&&<div className="care-row" key={p.id}><span className="care-text"><strong>{t.book?t.album:t.title}</strong><small>{p.problem}</small><small title={app.fileOf(p.id)}>{app.fileOf(p.id)}</small></span><button type="button" onClick={()=>app.revealSong(t)}>Show File</button></div>;})}</section>}</Dialog>;
}
function Missing({app,close}){
 const ids=new Set(app.state.missing),songs=app.state.library.filter(t=>ids.has(t.id));
 return <Dialog title="Missing Songs" wide close={close} actions={<><button type="button" autoFocus onClick={close}>Keep Them</button><button type="button" className="danger" onClick={async()=>{await app.removeSongs(songs);close();}}>Remove from Library</button></>}><p>These files are gone. If they are on a drive that is not connected, connect it and check again. Removing them also takes them out of your playlists.</p><section className="care-list">{songs.map(t=><div className="care-row" key={t.id}><span className="care-text"><strong>{t.title}</strong><small>{t.artist}</small><small title={app.fileOf(t.id)}>{app.fileOf(t.id)}</small></span></div>)}</section></Dialog>;
}
function Statistics({app,close}){
 const library=app.state.library,music=library.filter(t=>!t.book),books=app.D.books.length,plays=app.state.playCounts,seconds=music.reduce((n,t)=>n+(t.duration||0),0),bytes=music.reduce((n,t)=>n+(t.size||0),0);
 const formats=[...music.reduce((m,t)=>{const f=t.kind==='local'?t.format:'Online';const v=m.get(f)||{n:0,bytes:0};v.n++;v.bytes+=t.size||0;return m.set(f,v);},new Map())].sort((a,b)=>b[1].n-a[1].n);
 const untagged=music.filter(t=>t.kind==='local'&&(!t.artist||t.artist==='Unknown artist'||!t.album||t.album==='Singles')).length;
 const all=app.D.all,top=Object.entries(plays).map(([id,n])=>({t:all.get(id)||app.known?.get(id),n})).filter(x=>x.t&&!x.t.book&&x.n>0).sort((a,b)=>b.n-a.n),artists=[...top.reduce((m,x)=>m.set(x.t.artist,(m.get(x.t.artist)||0)+x.n),new Map())].sort((a,b)=>b[1]-a[1]);
 const hours=seconds>=172800?`${(seconds/86400).toFixed(1)} days`:seconds>=3600?`${(seconds/3600).toFixed(1)} hours`:count(Math.round(seconds/60),'minute');
 const table=(title,rows)=>rows.length>0&&<section><h3>{title}</h3><dl className="care-list">{rows.map(([k,v],i)=><div className="care-row" key={k+i}><dt>{k}</dt><dd>{v}</dd></div>)}</dl></section>;
 return <Dialog title="Library Statistics" wide close={close}>
  {table('Library',[['Songs',music.length.toLocaleString()],['Albums',app.D.albums.filter(a=>a.title!=='Singles').length.toLocaleString()],['Artists',new Set(music.map(t=>t.artist)).size.toLocaleString()],...(books?[['Audiobooks',books.toLocaleString()]]:[]),['Playing time',hours],['Size on disk',size(bytes)],['Without an artist or album',untagged.toLocaleString()]])}
  {table('Formats',formats.map(([f,v])=>[f,count(v.n,'song')+(v.bytes?' · '+size(v.bytes):'')]))}
  {table('Most Played Songs',top.slice(0,10).map(x=>[`${x.t.title} · ${x.t.artist}`,count(x.n,'play')]))}
  {table('Most Played Artists',artists.slice(0,5).map(([a,n])=>[a,count(n,'play')]))}
 </Dialog>;
}
const REPAIRS=[['denoise','Light hiss','Removes clicks and gentle background hiss. Try this first.'],['declick','Clicks and crackle','Repairs clicks, pops and clipped peaks. Leaves everything else alone.'],['vinyl','Vinyl or tape','Removes clicks, surface noise and low turntable rumble.'],['strong','Heavy hiss','For very noisy recordings. Can leave a watery sound, so compare it with the original.'],['enhance','Dull, low-quality file','Adds new treble that imitates what compression removed. It cannot bring back the original sound.']];
function Repair({app,dialog,close}){
 const [kind,setKind]=React.useState('denoise'),[format,setFormat]=React.useState('FLAC'),track=dialog.track;
 return <Dialog title="Repair Audio" close={close} actions={<><button type="button" onClick={close}>Cancel</button><button type="button" className="primary" disabled={!!app.state.task} onClick={()=>{close();void app.repairSong(track,kind,format);}}>Make Repaired Copy</button></>}><p>Saves a new copy of “{track.title}” beside the original. The original is not changed.</p>
  <div className="tag-matches care-options" role="radiogroup" aria-label="Repair">{REPAIRS.map(([id,title,text])=><button type="button" role="radio" aria-checked={kind===id} key={id} onClick={()=>setKind(id)}><span><strong>{title}</strong><small>{text}</small></span></button>)}</div>
  <div className="care-format"><span>Format</span><div className="toggle-group" role="group" aria-label="Format">{['FLAC','MP3 320'].map(f=><button type="button" key={f} aria-pressed={format===f} onClick={()=>setFormat(f)}>{f}</button>)}</div></div></Dialog>;
}
export function CareDialog({app,dialog,close}){const View={duplicates:Duplicates,problems:Problems,missing:Missing,stats:Statistics,repair:Repair}[dialog.kind];return View?<View app={app} dialog={dialog} close={close}/>:null;}

const PLACES={archive:'Internet Archive',soundcloud:'SoundCloud'};
export function SourcePicker({app}){const s=app.state;return <div className="toggle-group source-picker" role="group" aria-label="Where to search">{[['','YouTube Music'],...Object.entries(PLACES)].map(([id,label])=><button key={id} aria-pressed={(s.source||'')===id} onClick={()=>app.setState({source:id})}>{label}</button>)}</div>;}
export function SourceResults({app,api}){
 const {q,source,task}=app.state,query=q.trim(),[found,setFound]=React.useState(null),[item,setItem]=React.useState(null),[chosen,setChosen]=React.useState(new Set()),[busy,setBusy]=React.useState(false),[error,setError]=React.useState(''),[again,setAgain]=React.useState(0),turn=React.useRef(0);
 const run=async(work,done)=>{const mine=++turn.current;setBusy(true);setError('');try{const value=await work();if(mine===turn.current)done(value);}catch(e){if(mine===turn.current)setError(e.message);}finally{if(mine===turn.current)setBusy(false);}};
 // These services are asked once typing stops, not for every letter.
 React.useEffect(()=>{setItem(null);setFound(null);setError('');turn.current++;setBusy(false);if(query.length<2||/^https?:/i.test(query))return;const timer=setTimeout(()=>run(()=>api.sourceSearch(source,query),setFound),again?0:700);return()=>{clearTimeout(timer);turn.current++;};},[query,source,again]);
 const open=r=>r.album?run(()=>api.sourceSongs(r.id),value=>{setItem(value);setChosen(new Set(value.songs.map(s=>s.name)));}):app.saveFromSource(source,r.id);
 const flip=name=>setChosen(old=>{const next=new Set(old);if(!next.delete(name))next.add(name);return next;});
 const place=PLACES[source];
 return <section className="source-results" aria-label={place}>
  <div className="android-search-status" role="status" aria-live="polite">{busy?(item||found?'Loading…':`Searching ${place}…`):error?<><span>{error}</span><button onClick={()=>setAgain(n=>n+1)}>Retry</button></>:item?'':found?`${count(found.length,'result')} from ${place}`:source==='archive'?'Concerts, old records and other free recordings. Save them to listen.':'Songs can be saved when the artist offers them for download.'}</div>
  {item?<><div className="source-item"><button className="btn flat icon" aria-label="Back to results" title="Back to results" onClick={()=>{turn.current++;setBusy(false);setItem(null);setError('');}}><i className="bi bi-arrow-left"/></button><span className="row-text"><span className="row-title">{item.title}</span><span className="row-subtitle">{[item.artist,item.year||''].filter(Boolean).join(' · ')}</span></span><button className="btn suggested" disabled={!chosen.size||!!task} onClick={()=>app.saveFromSource('archive',item.id,[...chosen])}>Save {count(chosen.size,'Song')}…</button></div>
   <div className="boxed-list">{item.songs.map(s=><button className="row activatable" role="checkbox" aria-checked={chosen.has(s.name)} key={s.name} onClick={()=>flip(s.name)}><span className="check"><i className="bi bi-check"/></span><span className="row-text"><span className="row-title">{s.title}</span><span className="row-subtitle">{[s.artist!==item.artist?s.artist:'',s.extension.toUpperCase(),s.size?size(s.size):''].filter(Boolean).join(' · ')}</span></span><span className="track-dur">{s.duration?app.fmtTime(s.duration):''}</span></button>)}</div></>
  :found?.length>0&&<div className="boxed-list">{found.map(r=><button className="row activatable" key={r.id} disabled={busy||(!r.album&&!!task)} onClick={()=>open(r)}><i className={(r.album?'bi bi-collection':'bi bi-download')+' row-icon'}/><span className="row-text"><span className="row-title">{r.title}</span><span className="row-subtitle">{[r.artist,r.year||''].filter(Boolean).join(' · ')}</span></span>{r.album?<i className="bi bi-chevron-right dim-label"/>:<span className="track-dur">{r.duration?app.fmtTime(r.duration):''}</span>}</button>)}</div>}
 </section>;
}
// Drag a song, or use Move up and Move down in its menu. Android keeps only the
// menu, because a long press there already opens it.
export function PlaylistRows({app,playlist,rows}){
 const [drag,setDrag]=React.useState(null),[over,setOver]=React.useState(null),fixed=playlist.virtual||window.musical?.platform==='android';
 const drop=e=>{e.preventDefault();if(drag!==null&&over!==null)app.moveInPlaylist(playlist.id,drag,over);setDrag(null);setOver(null);};
 return <div className="boxed-list track-list playlist-rows" onDragOver={e=>{if(drag!==null){e.preventDefault();e.dataTransfer.dropEffect='move';}}} onDrop={drop}>{rows.map((r,i)=><div key={r.position} className="row track-row activatable" data-song-press data-current={r.current} data-dragging={drag===i} data-drop={drag!==null&&over===i?'before':drag!==null&&over===rows.length&&i===rows.length-1?'after':undefined} draggable={!fixed} onDragStart={e=>{setDrag(i);e.dataTransfer.effectAllowed='move';e.dataTransfer.setData('text/plain',r.title);}} onDragOver={e=>{if(drag===null)return;const box=e.currentTarget.getBoundingClientRect();setOver(e.clientY<box.top+box.height/2?i:i+1);}} onDragEnd={()=>{setDrag(null);setOver(null);}} onPointerDown={e=>app.songPress(e,r.track)} onClick={r.play} onContextMenu={r.context}>
  {!fixed&&<i className="bi bi-grip-vertical drag-handle" aria-hidden="true"/>}<span className="track-num">{i+1}</span><span className="row-text"><span className="row-title">{r.title}</span><span className="row-subtitle">{r.artist}</span></span><span className="track-dur">{r.dur}</span>
  <button className="btn flat icon" onClick={r.toggleMenu} title="More" aria-label="More" aria-expanded={r.menuOpen}><i className="bi bi-three-dots"/></button>
  {r.menuOpen&&<div className="popover menu row-menu" data-menu="1" role="menu">{r.actions.map(a=><button key={a.label} className="menu-item" role="menuitem" onClick={a.run}><i className={a.icon}/><span>{a.label}</span></button>)}</div>}
 </div>)}</div>;
}
