import React from 'react';
const FIELDS=['title','artist','album','year','trackNumber'];
const form=track=>({title:track.title||'',artist:track.artist==='Unknown artist'?'':track.artist||'',album:track.album==='Singles'?'':track.album||'',year:track.year?String(track.year):'',trackNumber:track.trackNumber?String(track.trackNumber):''});
export function TagDialog({app,api,track,close}){
 const [values,setValues]=React.useState(()=>form(track)),[extra,setExtra]=React.useState({}),[query,setQuery]=React.useState(''),[matches,setMatches]=React.useState(null),[picked,setPicked]=React.useState(''),[busy,setBusy]=React.useState(''),[error,setError]=React.useState('');
 const alive=React.useRef(true);React.useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
 const run=async(name,work)=>{if(busy)return;setBusy(name);setError('');try{await work();}catch(e){if(alive.current)setError(e.message);}finally{if(alive.current)setBusy('');}};
 const search=()=>run('search',async()=>{const found=await api.tagSearch(track,query);if(alive.current){setMatches(found);setPicked('');}});
 const pick=match=>run('details',async()=>{const id=match.provider+match.id;setPicked(id);let full=match;
  if(match.provider==='deezer')try{full=await api.tagDetails(match.id);}catch(e){if(alive.current)setError(e.message+' The year and track number are missing.');}
  if(!alive.current)return;const next=form(full);
  // Details the match does not know stay as they were.
  setValues(old=>Object.fromEntries(FIELDS.map(k=>[k,next[k]||old[k]])));setExtra({albumArtist:full.albumArtist||'',discNumber:full.discNumber||0,isrc:full.isrc||''});});
 const save=e=>{e.preventDefault();void run('save',async()=>{await app.saveTags(track,{...values,...extra});close();});};
 const input=(key,label,props={})=><label>{label}<input value={values[key]} onChange={e=>setValues({...values,[key]:e.target.value})} autoComplete="off" {...props}/></label>;
 return <div className="timbre-dialog tag-dialog" role="dialog" aria-modal="true" aria-label="Edit Tags" onClick={e=>{if(e.target===e.currentTarget)close();}}><form onSubmit={save}><h2>Edit Tags</h2>
  <div className="tag-search"><input aria-label="Look up song" placeholder="Song and artist, or leave empty" value={query} maxLength="200" onChange={e=>setQuery(e.target.value)} onKeyDown={e=>{if(e.key==='Enter'){e.preventDefault();void search();}}}/><button type="button" className="btn" disabled={!!busy} onClick={()=>search()}>{busy==='search'?'Finding…':'Find Matches'}</button></div>
  {matches&&(matches.length?<div className="tag-matches" role="radiogroup" aria-label="Matches">{matches.map(m=><button type="button" role="radio" aria-checked={picked===m.provider+m.id} disabled={!!busy} key={m.provider+m.id} onClick={()=>pick(m)}><span><strong>{m.title}</strong><small>{[m.artist,m.album,m.year||''].filter(Boolean).join(' · ')}</small></span><span className="tag-length">{m.duration?app.fmtTime(m.duration):'—'}</span></button>)}</div>:<p role="status">No matches. Try typing the song and artist.</p>)}
  {matches?.length>0&&track.duration>0&&<p className="tag-hint">This file is {app.fmtTime(track.duration)} long. A match of the same length is usually the right one.</p>}
  {input('title','Title',{required:true,maxLength:500})}{input('artist','Artist',{maxLength:500})}{input('album','Album',{maxLength:500})}
  <div className="tag-pair">{input('year','Year',{inputMode:'numeric',pattern:'[0-9]{4}',title:'Four digits'})}{input('trackNumber','Track number',{inputMode:'numeric',pattern:'[0-9]{1,3}',title:'Up to three digits'})}</div>
  <p className="tag-hint">Saving changes the file itself. The audio is not altered.</p>
  {error&&<p className="dialog-error" role="alert">{error}</p>}
  <div className="actions"><button type="button" onClick={close}>Cancel</button><button type="submit" disabled={!!busy}>{busy==='save'?'Saving…':'Save to File'}</button></div></form></div>;
}
