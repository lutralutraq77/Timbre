/* The old Android app's autoplay discovery. GPL-3.0-only. */
const {parseSongs}=require('../../../src/search.cjs');
const videoId=/^[\w-]{11}$/;
const text=value=>value?.simpleText||(value?.runs||[]).map(run=>run.text||'').join('');
function parseRadio(data){
 const tracks=parseSongs(data);
 function walk(node){
  if(!node||typeof node!=='object')return;
  const item=node.playlistPanelVideoRenderer;
  if(item&&item.isPlayable!==false&&videoId.test(item.videoId||''))tracks.push({id:item.videoId,kind:'youtube',title:text(item.title),artist:text(item.longBylineText)||text(item.shortBylineText)||'YouTube Music',duration:text(item.lengthText).split(':').reduce((n,x)=>n*60+(Number(x)||0),0),artwork:`https://i.ytimg.com/vi/${item.videoId}/hqdefault.jpg`});
  for(const child of Object.values(node))walk(child);
 }
 walk(data);
 return [...new Map(tracks.filter(t=>t.title).map(t=>[t.id,t])).values()];
}
async function relatedSongs(track,{client,fetch,search,library}){
 if(track.book)return [];
 const id=track.kind==='youtube'?track.id:track.sourceId;
 if(!videoId.test(id||''))return (await library()).filter(t=>!t.book&&t.id!==track.id);
 let failure;
 try{
  const context=await client();
  const response=await fetch('https://music.youtube.com/youtubei/v1/next?prettyPrint=false',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({context,videoId:id,playlistId:`RDAMVM${id}`,isAudioOnly:true,enablePersistentPlaylistPanel:true}),signal:AbortSignal.timeout(15000)});
  if(!response.ok)throw Error(`Recommendations unavailable (${response.status})`);
  const tracks=parseRadio(await response.json()).filter(t=>t.id!==id);
  if(tracks.length)return tracks.slice(0,25);
 }catch(error){failure=error;}
 try{
  const tracks=(await search(`${track.artist||''} ${track.title||''}`.trim())).filter(t=>t.id!==id&&!t.book);
  if(tracks.length)return tracks;
 }catch(error){failure=error;}
 // Downloaded music can keep playing offline without adding audiobooks.
 const local=(await library()).filter(t=>t.kind==='local'&&!t.book&&t.id!==track.id&&t.sourceId!==id);
 if(local.length)return local;
 if(failure)throw failure;
 return [];
}
module.exports={parseRadio,relatedSongs};
