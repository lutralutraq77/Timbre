const fs = require('node:fs');
const fsp = require('node:fs/promises');
const path = require('node:path');
const { execFile } = require('node:child_process');
const { promisify } = require('node:util');
const { randomUUID } = require('node:crypto');
const { pipeline } = require('node:stream/promises');
const { downloadTo } = require('./download.cjs');
const { MetadataCache } = require('./metadata-cache.cjs');
const { isLiveSegment } = require('./live-stream.cjs');
const exec = promisify(execFile);
const safeName = s => String(s || 'Untitled').replace(/[\x00-\x1f/\\:*?"<>|]/g, '_').replace(/^\.+/, '_').slice(0, 100);
async function probeMetadata(file) {
    const { stdout } = await exec('/usr/bin/ffprobe', ['-v','quiet','-show_format','-show_streams','-show_chapters','-of','json',file], { timeout:15000,maxBuffer:4*1024*1024 });
    const data = JSON.parse(stdout), format = data.format || {}, audio = (data.streams || []).find(s=>s.codec_type==='audio') || {};
    // Ogg and Opus files keep their tags on the audio stream.
    const tags = Object.fromEntries(Object.entries({ ...audio.tags, ...format.tags }).map(([k,v])=>[k.toLowerCase(),v]));
    return { hasArtwork:(data.streams||[]).some(stream=>stream.disposition?.attached_pic===1),title: tags.title, artist: tags.artist || tags.author, album: tags.album, year: Number(String(tags.date || '').slice(0,4)) || 0,
      trackNumber: parseInt(tags.track) || 0, duration:Number(format.duration)||0, format:path.extname(file).slice(1).toUpperCase(), size:Number(format.size)||0,
      bitrate:Number(format.bit_rate)||0,sampleRate:Number(audio.sample_rate)||0, channels:audio.channels||0,
      narrator:tags.narrator || tags.composer || '', description:tags.description || tags.comment || '',
      book: /\.(m4b|m4b\.mp4)$/i.test(file) || /audiobook/i.test(tags.genre || ''),
      chapters:(data.chapters || []).map((c,i)=>({title:c.tags?.title || `Chapter ${i+1}`,start:Number(c.start_time),end:Number(c.end_time)})).filter(c=>Number.isFinite(c.start)&&Number.isFinite(c.end)&&c.end>c.start) };
}
const metadataCache = new MetadataCache(probeMetadata);
async function metadata(file) {
  try { return await metadataCache.get(file); }
  catch { return { format:path.extname(file).slice(1).toUpperCase() }; }
}
const artworkCache=new Map(),artworkJobs=new Map();
async function artwork(file){
  const stat=await fsp.stat(file),key=file+'\0'+stat.size+'\0'+stat.mtimeMs;
  if(artworkCache.has(key))return artworkCache.get(key);
  if(artworkJobs.has(key))return artworkJobs.get(key);
  const job=(async()=>{try{const {stdout}=await exec('/usr/bin/ffmpeg',['-hide_banner','-loglevel','error','-i',file,'-an','-map','0:v:0','-frames:v','1','-vf','scale=512:512:force_original_aspect_ratio=decrease','-f','image2pipe','-vcodec','mjpeg','pipe:1'],{encoding:'buffer',maxBuffer:1024*1024,timeout:15000});artworkCache.set(key,stdout);while(artworkCache.size>32)artworkCache.delete(artworkCache.keys().next().value);return stdout;}catch{return null;}})();artworkJobs.set(key,job);try{return await job;}finally{artworkJobs.delete(key);}
}
async function transcode(source,destination,format,signal,track={}) {
  const opus = format === 'Opus 128';
  if (!opus && format !== 'MP3 320') throw new Error('Unsupported audio format.');
  await exec('/usr/bin/ffmpeg',['-hide_banner','-loglevel','error','-y',...(track.startTime?['-ss',String(track.startTime)]:[]),'-i',source,
    ...(track.endTime?['-t',String(track.endTime-(track.startTime||0))]:[]),'-map','0:a:0','-vn','-c:a',opus?'libopus':'libmp3lame','-b:a',opus?'128k':'320k',destination],{signal,timeout:30*60*1000,maxBuffer:1024*1024});
}
async function exportZip({ tracks, files, destination, format, signal, progress = () => {} }) {
  if (!['Original','MP3 320','Opus 128'].includes(format)) throw new Error('Invalid export format.');
  const seen=new Set();
  const chosen = tracks.filter(t=>{if(!files.has(t.id))return false;const key=format==='Original'?files.get(t.id):t.id;if(seen.has(key))return false;seen.add(key);return true;});
  if (!chosen.length) throw new Error('Download or import files before exporting them.');
  // Resolve symlinks and find moved files first, so the archive never drops entries silently.
  const sources = new Map(), missing = [];
  for (const track of chosen) { try { sources.set(track.id, await fsp.realpath(files.get(track.id))); } catch { missing.push(track.title); } }
  if (missing.length) throw new Error(`${missing.length === 1 ? 'A file' : missing.length + ' files'} could not be found, for example “${missing[0]}”. Import ${missing.length === 1 ? 'it' : 'them'} again or leave ${missing.length === 1 ? 'it' : 'them'} out.`);
  const stage = await fsp.mkdtemp(path.join(path.dirname(destination), '.timbre-export-'));
  const partial = path.join(stage,'export.zip');
  const { ZipArchive } = await import('archiver');
  const archive = new ZipArchive({ zlib:{level:0} });
  const output = fs.createWriteStream(partial,{flags:'wx',mode:0o600});
  const done = pipeline(archive,output,{signal}); done.catch(()=>{});
  const warned = new Promise((_, reject) => archive.on('warning', reject)); warned.catch(()=>{});
  try {
    const names = new Set();
    for (let i=0;i<chosen.length;i++) {
      signal?.throwIfAborted(); const track=chosen[i]; let file=sources.get(track.id);
      const ext = format==='Original'?path.extname(file):format==='Opus 128'?'.opus':'.mp3';
      if (format!=='Original') { const converted=path.join(stage,`${i}${ext}`); await transcode(file,converted,format,signal,track); file=converted; }
      let name=`${safeName(track.artist)}/${safeName(track.album || 'Singles')}/${safeName(track.book&&format==='Original'&&track.endTime?track.album:track.title)}${ext}`;
      if(names.has(name)) name=name.slice(0,-ext.length)+` (${i+1})`+ext; names.add(name);
      archive.file(file,{name}); progress({received:i+1,total:chosen.length});
    }
    await Promise.race([Promise.all([archive.finalize(), done]), warned]); signal?.throwIfAborted(); await fsp.rename(partial,destination);
    return destination;
  } finally { archive.abort(); output.destroy(); await done.catch(()=>{}); await fsp.rm(stage,{recursive:true,force:true}); }
}
class OfflineCache {
  constructor(directory, resolve) {this.directory=directory;this.resolve=resolve;this.jobs=new Map();this.limit=512*1048576;this.closed=false;}
  async init(limit) {this.limit=Math.max(128,Math.min(4096,Number(limit)||512))*1048576;await fsp.mkdir(this.directory,{recursive:true});if(!this.initialized){this.initialized=true;for(const name of await fsp.readdir(this.directory))if(/^\.musical-[a-f0-9-]+\.part$/.test(name))await fsp.unlink(path.join(this.directory,name));}await this.trim();}
  filename(id){if(!/^[\w-]{11}$/.test(id))throw new Error('Invalid song');return path.join(this.directory,id+'.audio');}
  async entries(){return (await Promise.all((await fsp.readdir(this.directory)).filter(n=>/^[\w-]{11}\.audio$/.test(n)).map(async name=>{const file=path.join(this.directory,name),stat=await fsp.stat(file);return {file,size:stat.size,time:stat.mtimeMs};}))).sort((a,b)=>a.time-b.time);}
  async status(){const entries=await this.entries();return {bytes:entries.reduce((n,e)=>n+e.size,0),tracks:entries.length,limit:this.limit,working:this.jobs.size};}
  async get(id){const file=this.filename(id);try{
    // Older versions cached five seconds of a live stream; drop that stub so the broadcast plays live.
    const handle=await fsp.open(file);let head;try{const {buffer,bytesRead}=await handle.read(Buffer.alloc(4096),0,4096,0);head=buffer.subarray(0,bytesRead);}finally{await handle.close();}
    if(isLiveSegment(head)){await fsp.unlink(file).catch(()=>{});return null;}
    const date=new Date();await fsp.utimes(file,date,date);return file;}catch{return null;}}
  async trim(){const entries=await this.entries();let size=entries.reduce((n,e)=>n+e.size,0);for(const e of entries){if(size<=this.limit)break;await fsp.unlink(e.file);size-=e.size;}}
  async store(id){if(this.closed||this.jobs.has(id)||this.jobs.size>=1)return;const controller=new AbortController();this.jobs.set(id,controller);try{if(await this.get(id))return;controller.signal.throwIfAborted();const entry=await this.resolve(id);controller.signal.throwIfAborted();if(this.closed||entry.live)return;await downloadTo(fetch,{...entry,useRangeChunks:Number.isSafeInteger(Number(entry.contentLength))&&Number(entry.contentLength)>0,rangeChunkSizeBytes:256*1024},this.filename(id),{signal:AbortSignal.any([controller.signal,AbortSignal.timeout(10*60*1000)]),progress:({received})=>{if(received>this.limit)controller.abort();}});await this.trim();}catch{}finally{this.jobs.delete(id);}}
  close(){this.closed=true;for(const c of this.jobs.values())c.abort();}
  async clear(){for(const c of this.jobs.values())c.abort();for(const e of await this.entries())await fsp.unlink(e.file);}
}
module.exports={artwork,metadata,transcode,exportZip,OfflineCache,safeName};
