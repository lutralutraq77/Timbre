import React from 'react';
import {createSongPress} from '../src/song-press.cjs';
import {MusicHome,ArtistsHome,Artwork} from './home';
import {TagDialog} from './tags';
import {CareDialog,FoldersGroup,LibraryCareGroup,PlaylistRows,taskText} from './care';
import {SearchPage} from './search';
import {createRoot} from 'react-dom/client';
import {Reference} from './reference';
import {renderTemplate} from './template';
import {ArtistPage,AlbumPage} from './artist';
import {makeLibrary,emptyTrack,emptyAlbum,emptyArtist,emptyBook} from './library';
const api=window.musical;
const audio=window.musicalAudio||document.getElementById('audio');
const mb=n=>(n/1048576).toFixed(1)+' MB';
class Timbre extends Reference{
 constructor(props){super(props);this.emptyTrack=emptyTrack;this.emptyAlbum=emptyAlbum;this.emptyArtist=emptyArtist;this.emptyBook=emptyBook;
  this.state={...this.state,pls:[{id:'favourites',name:'Favourites',virtual:true,ids:[]}],fav:{},library:[],online:[],q:'',volume:70,connections:{},jobs:{},tree:[],devices:[],suggestions:[],history:[],selected:-1,cacheMb:512,cache:{bytes:0,tracks:0},positions:{},playCounts:{},discordHideBooks:true,view:'music',musicTab:'Home',homeFeed:[],homeMood:'All',homeLoading:false,homeError:'',dialog:null,artistMetadata:{},pages:{},onlineArtists:[],onlineAlbums:[],navModel:'Sidebar',folders:[],missing:[],task:null,source:''};
  this.songHold=createSongPress((event,track)=>this.openTrackMenu(event,track));
  this.downloading=new Set();this.searchCache=new Map();this.resultCache=new Map();this.artistAttempts=new Map();this.artistMetadataJobs=new Set();this.artistRefs=new Map();this.albumRefs=new Map();this.phone=api.platform==='android';this.albumAttempts=new Set();this.queryVersion=0;this.ready=false;this.audio=audio;
  this.player=new window.MusicalPlayer({audio,resolve:(track,refresh)=>api.stream(track,refresh),related:track=>api.related(track),warm:track=>api.warm(track),changed:()=>this.playerChanged(),report:msg=>msg&&this.say(msg),delay:api.recoveryDelay});
  this.searchKey=this.searchKey.bind(this);window.timbre=this;
 }
 componentWillUnmount(){this.songHold.cancel();for(const [name,handler] of Object.entries(this.pressListeners||{}))document.removeEventListener(name,handler,true);clearInterval(this.tick);}
 get D(){const keys=[this.state.artistMetadata,this.state.library,this.state.online,this.player.queue,this.player.queue.length,this.state.fav,this.state.pls,this.state.positions,this.state.playCounts,this.suggestedSongs];if(this.dataKeys&&keys.every((k,i)=>k===this.dataKeys[i]))return this.data;this.dataKeys=keys;return this.data=makeLibrary(this.state.library,[...this.player.queue,...this.state.online,...(this.suggestedSongs||[])],this.state.positions,this.state.playCounts,[...Object.keys(this.state.fav).filter(id=>this.state.fav[id]),...this.state.pls.flatMap(p=>p.ids)].map(id=>this.known?.get(id)).filter(Boolean),this.state.artistMetadata);}

 now(){const track=this.D.all.get(this.player.current?.id);return track?{...track,dur:this.player.duration}:null;}
 async componentDidMount(){
  void api.prepareSearch?.().catch(()=>{});
  this.pressListeners={pointermove:this.songHold.move,pointerup:this.songHold.end,pointercancel:this.songHold.cancel,scroll:this.songHold.cancel,click:this.songHold.click,pointerdown:this.songHold.freshPointer};
  for(const [name,handler] of Object.entries(this.pressListeners))document.addEventListener(name,handler,true);

  this.onKey=e=>this.key(e);document.addEventListener('keydown',this.onKey);
  this.onResize=()=>this.setState({w:window.innerWidth});window.addEventListener('resize',this.onResize);this.onResize();
  this.onOutside=e=>{if(!e.target.closest('[data-menu],.search-extensions,#search,.timbre-dialog'))this.setState({settingsOpen:false,rowMenu:null,trackMenu:null,sortOpen:false,volOpen:false,sleepOpen:false,queueOpen:false});};document.addEventListener('click',this.onOutside);
  this.beforeUnload=()=>{if(this.ready)void api.save(this.snapshot());};window.addEventListener('beforeunload',this.beforeUnload);
  this.removeSleepTimer=api.onSleepTimer?.(timer=>{if(timer.expired){this.pause();this.say('Sleep timer — paused');}this.setState({sleepLeft:timer.seconds,sleepChapter:timer.atEnd,...(!timer.seconds&&!timer.atEnd?{sleepMins:0}:{})});});
  this.removeConnections=api.onConnections?.(connections=>this.setState({connections}));
  this.removeUpdate=api.onUpdateStatus(update=>this.setState({update}));
  this.removeDownload=api.onDownloadProgress(p=>this.setState(s=>({jobs:{...s.jobs,[p.id]:{...(s.jobs[p.id]||{}),label:p.complete?'Adding to library…':`Downloading ${p.total?Math.round(p.received/p.total*100)+'%':mb(p.received)}`}}})));
  this.removeTask=api.onTask?.(task=>this.setState({task}));
  this.removeExport=api.onExportProgress(p=>this.setState({exportBusy:`Exporting ${p.received}/${p.total} files…`}));
  try{const saved=await api.load();this.saved=saved;const prefs=saved.timbre||{};
   this.player.queue=saved.queue||[];this.player.index=Math.min(saved.index??-1,this.player.queue.length-1);Object.assign(this.player,{autoplay:saved.settings.autoplay,shuffle:saved.settings.shuffle,repeat:saved.settings.repeat,positions:prefs.positions||{}});audio.volume=saved.settings.volume;
   const favourites=saved.favourites||[];
   await new Promise(resolve=>this.setState({...prefs,cssDraft:prefs.cssLive||'',library:saved.library||[],history:saved.searchHistory||[],fav:Object.fromEntries(favourites.map(t=>[t.id,true])),pls:[{id:'favourites',name:'Favourites',virtual:true,ids:favourites.map(t=>t.id)},...(saved.playlists||[]).map(p=>({...p,ids:p.tracks.map(t=>t.id)}))],volume:audio.volume*100,shuffle:this.player.shuffle,repeat:this.player.repeat,autoplayOn:this.player.autoplay},resolve));
   this.known=new Map([...saved.library,...favourites,...(saved.playlists||[]).flatMap(p=>p.tracks),...this.player.queue].map(t=>[t.id,t]));
   this.ready=true;this.styleEl().textContent=prefs.cssLive||'';this.playerChanged();if(this.player.current)void this.player.warmCurrent();
   if(prefs.outputId&&audio.setSinkId)try{await audio.setSinkId(prefs.outputId);}catch{this.say('Saved output unavailable. Using the default.');}
   if(saved.startupError)this.say(saved.startupError);
   await this.refreshAux();void this.loadHome();if(api.folders&&(await api.folders()).length)void this.scanFolders(true);
  }catch(error){this.say(error.message);}
  this.tick=setInterval(()=>this.tickPlayback(),1000);
  if('mediaSession'in navigator){const actions={play:()=>{if(audio.paused)void this.toggle();},pause:()=>this.pause(),nexttrack:()=>this.next(),previoustrack:()=>this.prev(),seekto:d=>{if(audio.duration!==Infinity)audio.currentTime=(this.player.current?.startTime||0)+d.seekTime;}};for(const[k,v]of Object.entries(actions))try{navigator.mediaSession.setActionHandler(k,v);}catch{}}
 }
 async refreshAux(){const [cache,connections,update,tree]=await Promise.all([api.cacheStatus(),api.connections(),api.updateStatus(),api.localTree()]);let devices=[];try{devices=api.devices?await api.devices():(await navigator.mediaDevices.enumerateDevices()).filter(d=>d.kind==='audiooutput');}catch{}this.setState({cache,connections,update,tree,devices,...(api.folders?{folders:await api.folders()}:{})});await this.refreshSavedStorage();}
 async refreshSavedStorage(){
  const version=(this.storageVersion||0)+1;this.storageVersion=version;
  try{const tracks=this.state.library.filter(t=>t.kind==='local'&&!t.book);const usage=api.savedStorage?await api.savedStorage(tracks):{bytes:tracks.reduce((n,t)=>n+(t.size||0),0),tracks:tracks.length};if(version===this.storageVersion)this.setState({savedStorage:usage});}catch{if(version===this.storageVersion)this.setState({savedStorage:null});}
 }
 componentDidUpdate(_props,previous){
  if(['search','online'].includes(previous.view)&&!['search','online'].includes(this.state.view)){this.queryVersion++;clearTimeout(this.searchTimer);clearTimeout(this.suggestTimer);void api.cancelSearch();if(this.state.searchOpen||this.state.searchBusy)this.setState({searchOpen:false,searchBusy:false});}

  document.body.dataset.theme=this.state.theme||'Dark';
  if(!this.ready)return;
  const moved=previous.view!==this.state.view||(this.state.view==='artist'&&previous.artistId!==this.state.artistId)||(this.state.view==='album'&&previous.albumId!==this.state.albumId);
  if(moved&&!this.navigatingBack)this.backStack=[...(this.backStack||[]),{view:previous.view,albumId:previous.albumId,artistId:previous.artistId,bookId:previous.bookId,plId:previous.plId,musicTab:previous.musicTab}].slice(-30);
  this.navigatingBack=false;
  if((previous.view!==this.state.view||previous.artistId!==this.state.artistId||previous.albumId!==this.state.albumId)&&this.ready){
   if(this.state.view==='artists')void this.loadArtistCards();
   if(['artist','album'].includes(this.state.view)){const main=document.querySelector('main.view');if(main)main.scrollTop=0;}
   if(this.state.view==='artist'&&api.artistPage)void this.loadPage(this.state.artistId);
   else if(this.state.view==='artist'){const artist=this.D.artists.find(a=>a.id===this.state.artistId);if(artist&&!this.state.artistMetadata[artist.id]?.artwork&&(this.artistAttempts.get(artist.id)||0)<Date.now()-300000){this.artistAttempts.set(artist.id,Date.now());void this.loadArtistMetadata(artist,true);}}
   if(this.state.view==='album'&&this.albumRefs.has(this.state.albumId))void this.loadPage(this.state.albumId);
   else if(this.state.view==='album'){const album=this.D.albums.find(a=>a.id===this.state.albumId);if(album&&!album.artwork&&!this.albumAttempts.has(album.id)){this.albumAttempts.add(album.id);void this.loadAlbumArtwork(album);}}
  }
  if(previous.library!==this.state.library)void this.refreshSavedStorage();
  if(previous.volume!==this.state.volume)audio.volume=Math.min(1,Math.max(0,this.state.volume/100));
  this.player.stopAtEnd=!!this.state.sleepChapter;
  if(api.sleepTimer&&(previous.sleepMins!==this.state.sleepMins||previous.sleepChapter!==this.state.sleepChapter||this.state.sleepLeft>previous.sleepLeft))void api.sleepTimer({seconds:this.state.sleepLeft||0,atEnd:!!this.state.sleepChapter}).catch(e=>this.say(e.message));
  if(previous.shuffle!==this.state.shuffle){this.player.shuffle=this.state.shuffle;if(!this.player.planned?.explicit)this.player.planned=null;this.player.visited.clear();if(this.player.current)this.player.visited.add(this.player.current.id);void this.player.warmNext();}
  this.player.repeat=this.state.repeat;this.player.autoplay=this.state.autoplayOn!==false;
  this.player.syncNativeQueue();
  if(previous.autoplayOn!==this.state.autoplayOn&&this.state.autoplayOn){this.player.attempted.clear();void this.player.fill();}
  if(previous.fav!==this.state.fav){const ids=Object.keys(this.state.fav).filter(id=>this.state.fav[id]);this.setState(s=>({pls:s.pls.map(p=>p.virtual?{...p,ids}:p)}));}
  if(previous.cssLive!==this.state.cssLive)this.styleEl().textContent=this.state.cssLive||'';
  const keys=['artistMetadata','library','pls','fav','theme','navModel','cssLive','volume','shuffle','repeat','autoplayOn','cacheMb','positions','playCounts','history','outputId','discordHideBooks'];
  if(keys.some(k=>previous[k]!==this.state[k]))this.save();
 }
 snapshot(){const all=this.D.all;const find=id=>all.get(id)||this.known?.get(id);return {library:this.state.library,favourites:Object.keys(this.state.fav).filter(id=>this.state.fav[id]).map(find).filter(Boolean),playlists:this.state.pls.filter(p=>!p.virtual).map(p=>({id:p.id,name:p.name,tracks:p.ids.map(find).filter(Boolean)})),queue:this.player.queue,index:this.player.index,searchHistory:this.state.history,settings:{autoplay:this.player.autoplay,shuffle:this.state.shuffle,repeat:this.state.repeat,volume:audio.volume},timbre:{artistMetadata:this.state.artistMetadata,theme:this.state.theme,navModel:this.state.navModel,cssLive:this.state.cssLive,cacheMb:this.state.cacheMb,positions:this.state.positions,playCounts:this.state.playCounts,outputId:this.state.outputId,discordHideBooks:this.state.discordHideBooks}};}
 save(){clearTimeout(this.saveTimer);this.saveTimer=setTimeout(()=>api.save(this.snapshot()).catch(e=>this.say(e.message)),150);}
 playerChanged(){if(!this.ready)return;this.playerRevision=(this.playerRevision||0)+1;const t=this.player.current;if(t?.kind==='youtube'&&!this.player.loading&&!audio.paused&&this.cacheId!==t.id){this.cacheId=t.id;void api.cacheTrack(t);}this.setState({playingId:t?.id||null,playing:!audio.paused,elapsed:Math.max(0,audio.currentTime-(t?.startTime||0))});this.save();if(t&&'mediaSession'in navigator){navigator.mediaSession.metadata=new MediaMetadata({title:t.title,artist:t.artist,album:t.album||'',artwork:t.artwork?[{src:t.artwork}]:[]});navigator.mediaSession.playbackState=audio.paused?'paused':'playing';}}
 tickPlayback(){if(!this.ready)return;const t=this.player.current,elapsed=Math.max(0,audio.currentTime-(t?.startTime||0));
  if(!audio.paused){if(!api.sleepTimer&&this.state.sleepLeft>0){if(this.state.sleepLeft<=1){this.pause();this.setState({sleepLeft:0,sleepMins:0});this.say('Sleep timer — paused');}else this.setState(s=>({sleepLeft:s.sleepLeft-1}));}
   if(t&&t.id!==this.lastCounted&&elapsed>=Math.min(30,(t.duration||60)/2)){this.lastCounted=t.id;this.setState(s=>({playCounts:{...s.playCounts,[t.id]:(s.playCounts[t.id]||0)+1}}));}
   if(t?.kind==='youtube'&&this.cacheId!==t.id){this.cacheId=t.id;void api.cacheTrack(t);}
   if(t?.book){this.player.positions[t.id]=audio.currentTime;this.setState(s=>({positions:{...s.positions,[t.id]:audio.currentTime}}));}
  }
  this.player.stopAtEnd=!!this.state.sleepChapter;
  if(this.state.sleepChapter&&!this.player.intent&&audio.paused&&t&&elapsed>=t.duration-.3)this.setState({sleepChapter:false});
  if(this.state.elapsed!==elapsed||this.state.playing!==!audio.paused)this.setState({elapsed,playing:!audio.paused});
  void api.presence({track:t,playing:!audio.paused&&!this.player.buffering,elapsed,duration:this.player.duration,hideBooks:this.state.discordHideBooks}).catch(()=>{});
  if(!audio.paused&&t?.duration-elapsed<45&&Date.now()-(this.lastWarm||0)>10000){this.lastWarm=Date.now();void this.player.lookAhead();}
 }
 pause(){this.player.intent=false;audio.pause();this.player.changed();}
 async play(id){const D=this.D;const t=D.all.get(id)||this.known?.get(id);if(!t)return;let list;if(t.bi!=null)list=D.books[t.bi].chapters;else if(this.state.view==='playlist')list=(this.state.pls.find(p=>p.id===this.state.plId)?.ids||[]).map(id=>D.all.get(id)||this.known?.get(id)).filter(Boolean);else list=D.albums[t.ai]?.tracks||[t];if(!list.some(x=>x.id===id))list=[t];this.known?.set(t.id,t);this.lastCounted=null;await this.player.playQueue(list,list.findIndex(x=>x.id===id));}
 async toggle(){if(!this.player.current){const t=this.D.tracks[0]||this.D.bookTracks[0];if(t)return this.play(t.id);return;}if(!audio.getAttribute('src')&&!this.player.loading)return this.player.playAt(this.player.index);await this.player.toggle();}
 cycleRepeat(){this.setState(s=>({repeat:['off','all','one'][(['off','all','one'].indexOf(s.repeat)+1)%3]}));}
 playNext(track){this.known?.set(track.id,track);this.player.playNext(track);this.say(`${track.title} will play next`);}
 enqueue(track){this.known?.set(track.id,track);this.player.enqueue(track);this.say(`Added ${track.title} to queue`);}
 next(){return this.player.next();}prev(){return this.player.previous();}
 navFor(id,active){return {...super.navFor(id,active),current:active?'page':undefined};}
 pageTitle(){const s=this.state;return ({music:'Music',artists:'Artists',artist:'Artist',album:'Album',books:'Audiobooks',book:'Audiobook',local:'Local Files',track:'Track Information',settings:'Preferences',search:'Search',online:'Search',playlist:(s.pls.find(p=>p.id===s.plId)||s.pls[0])?.name||'Playlist'})[s.view]||'Timbre';}
 goBack(){const s=this.state,stack=this.backStack||[];let target=null;while(stack.length){const e=stack.pop();if(e.view&&(e.view!==s.view||(s.view==='artist'&&e.artistId!==s.artistId)||(s.view==='album'&&e.albumId!==s.albumId))){target=e;break;}}
  if(!target)target={view:{album:'music',artist:'artists',book:'books',track:'music',settings:'music'}[s.view]||'music'};
  this.navigatingBack=true;this.setState({...target,searchOpen:false,rowMenu:null});}
 key(e){const typing=/INPUT|TEXTAREA|SELECT/.test(e.target.tagName);if(e.key==='Escape'){this.setState({trackMenu:null,searchOpen:false,queueOpen:false,npOpen:false,exportOpen:false,settingsOpen:false,rowMenu:null,dialog:null});return;}
  if((e.key==='/'&&!typing)||((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k')){e.preventDefault();this.focusSearch();return;}
  if(e.key==='F10'){e.preventDefault();this.setState(s=>({settingsOpen:!s.settingsOpen}));return;}
  if(e.ctrlKey&&e.key===','){e.preventDefault();this.go('settings');return;}
  if(e.ctrlKey&&e.key.toLowerCase()==='q'){e.preventDefault();void api.quit();return;}if(typing||e.target.tagName==='BUTTON'||this.state.dialog)return;
  const actions={' ':()=>this.toggle(),ArrowRight:()=>this.next(),ArrowLeft:()=>this.prev(),ArrowUp:()=>this.setState(s=>({volume:Math.min(100,s.volume+5)})),ArrowDown:()=>this.setState(s=>({volume:Math.max(0,s.volume-5)})),s:()=>this.setState(s=>({shuffle:!s.shuffle})),r:()=>this.cycleRepeat(),f:()=>{const t=this.now();if(t)this.setState(s=>({fav:{...s.fav,[t.id]:!s.fav[t.id]}}));},q:()=>this.setState(s=>({queueOpen:!s.queueOpen})),n:()=>this.setState(s=>({npOpen:!s.npOpen}))};const action=actions[e.key]||actions[e.key.toLowerCase()];if(action){e.preventDefault();action();}}
 focusSearch(){this.setState({view:'search',npOpen:false},()=>this.searchRef.current?.focus());}
 compositionStart(){this.composing=true;this.queryVersion++;clearTimeout(this.suggestTimer);clearTimeout(this.searchTimer);void api.cancelSearch();this.setState({searchOpen:false,searchBusy:false});}
 searchKey(e){if(this.composing)return;if(e.key==='Enter'){e.preventDefault();void this.search(this.state.q);}else if(['ArrowDown','ArrowUp'].includes(e.key)){const buttons=[...document.querySelectorAll('.android-search-terms button,.android-search-play')];if(buttons.length){e.preventDefault();e.stopPropagation();buttons[e.key==='ArrowDown'?0:buttons.length-1].focus();}}}
 searchInput(query){this.queryVersion++;const version=this.queryVersion;clearTimeout(this.suggestTimer);clearTimeout(this.searchTimer);void api.cancelSearch();this.setState({q:query,view:'search',searchOpen:false,searchError:'',searchBusy:!this.composing&&query.trim().length>1,selected:-1});if(this.composing)return;
  const key=query.trim().replace(/\s+/g,' ').toLowerCase(),cached=this.searchCache.get(key);this.setState({suggestions:cached?.expires>Date.now()?cached.terms:[]});this.suggestedSongs=cached?.expires>Date.now()?cached.songs:[];
  if(!key){this.setState({online:[],onlineArtists:[],onlineAlbums:[],searchTitle:'',searchBusy:false});return;}if(/^https?:/i.test(key)){this.setState({searchBusy:false});return;}
  if(!cached||cached.expires<Date.now())this.suggestTimer=setTimeout(async()=>{try{const r=await api.suggest(query);this.searchCache.set(key,{...r,expires:Date.now()+300000});while(this.searchCache.size>80)this.searchCache.delete(this.searchCache.keys().next().value);if(version===this.queryVersion){this.suggestedSongs=r.songs;r.songs.forEach(t=>this.known.set(t.id,t));this.setState({suggestions:r.terms});}}catch{}},120);
  if(key.length>1){if(this.resultCache.get(key)?.expires>Date.now())void this.search(query,false,version);else this.searchTimer=setTimeout(()=>this.search(query,false,version),api.platform==='android'?150:250);}
 }
 async search(query,remember=true,version){query=query.trim();if(!query)return;if(version!==undefined&&version!==this.queryVersion)return;if(version===undefined){this.queryVersion++;void api.cancelSearch();clearTimeout(this.suggestTimer);clearTimeout(this.searchTimer);this.setState({searchOpen:false});}const current=this.queryVersion;this.setState({view:'search',searchBusy:true,searchError:''});try{const key=query.toLowerCase().replace(/\s+/g,' '),cached=this.resultCache.get(key);const results=cached?.expires>Date.now()?cached.results:await api.search(query),found=cached?.expires>Date.now()?cached.found:await api.searchCollections?.(query)||{artists:[],albums:[]};if(current!==this.queryVersion)return;this.resultCache.set(key,{results,found,expires:Date.now()+300000});while(this.resultCache.size>80)this.resultCache.delete(this.resultCache.keys().next().value);results.forEach(t=>this.known.set(t.id,t));this.setState(s=>({online:results,onlineArtists:found.artists,onlineAlbums:found.albums,searchTitle:query,...(remember?{history:[query,...s.history.filter(x=>x.toLowerCase()!==query.toLowerCase())].slice(0,20)}:{})}));if(results[0]&&!this.player.loading)void api.warm(results[0]);}catch(e){if(current===this.queryVersion){this.setState({searchError:e.message||'Search failed. Try again.'});}}finally{if(current===this.queryVersion)this.setState({searchBusy:false});}}
 searchOptions(){const q=this.state.q.toLowerCase().trim(),seen=new Set();const terms=[...this.state.history.filter(x=>x.toLowerCase().includes(q)).slice(0,3),...this.state.suggestions];const options=[];for(const term of terms){if(seen.has(term.toLowerCase()))continue;seen.add(term.toLowerCase());options.push({id:term,label:term,detail:'Search music',run:()=>{this.setState({q:term});void this.search(term);}});}const local=this.state.library.filter(t=>(t.title+' '+t.artist).toLowerCase().includes(q)).slice(0,3);for(const song of [...local,...(this.suggestedSongs||[])] ){if(seen.has(song.id))continue;seen.add(song.id);options.push({id:song.id,label:song.title,detail:song.artist,track:song,enqueue:()=>this.enqueue(song),playNext:()=>this.playNext(song),run:()=>{this.setState({searchOpen:false});void this.player.playQueue([song]);}});}return options.slice(0,12);}
 async importMusic(folder,books=false){this.setState({importBusy:true});try{const tracks=await api.import(folder,books);this.setState(s=>({library:[...new Map([...s.library,...tracks].map(t=>[t.id,t])).values()]}),()=>this.save());tracks.forEach(t=>this.known.set(t.id,t));this.say(`Imported ${tracks.length} tracks`);this.setState({view:books?'books':'music'});await api.save(this.snapshot());await this.refreshAux();}catch(e){this.say(e.message);}finally{this.setState({importBusy:false});}}
 async download(track){if(track.kind==='local')return this.saveAudio(track,'Original');if(this.downloading.has(track.id))return;if(api.platform==='android'&&this.state.library.some(t=>t.downloaded&&t.sourceId===track.id))return this.say('Already downloaded');this.downloading.add(track.id);this.setState(s=>({jobs:{...s.jobs,[track.id]:{track,label:'Preparing download…'}}}));try{const local=await api.download(track);if(local){this.known.set(local.id,local);this.setState(s=>({library:[...s.library.filter(t=>t.id!==local.id),local]}));this.say('Downloaded');}}catch(e){this.say(e.message);}finally{this.downloading.delete(track.id);this.setState(s=>{const jobs={...s.jobs};delete jobs[track.id];return{jobs};});}}
 async saveAudio(track,format){this.setState({exportBusy:'Saving audio…'});try{const file=await api.saveAudio(track,format);if(file)this.say('Audio saved');}catch(e){this.say(e.message);}finally{this.setState({exportBusy:''});}}
 async exportLibrary(){const D=this.D,pick=this.state.exportMode==='pick';const ids=[...D.albums.filter(a=>!pick||this.state.exportSel['a:'+a.id]).flatMap(a=>a.tracks),...D.books.filter(b=>!pick||this.state.exportSel['b:'+b.id]).flatMap(b=>b.chapters)].map(t=>t.id);if(!ids.length)return this.say('Choose at least one item');await api.save(this.snapshot());this.setState({exportBusy:'Preparing export…',exportOpen:false});try{const file=await api.exportLibrary(ids,this.state.exportFmt||'Original');this.say(file?'Library exported':'Export cancelled');}catch(e){this.say(e.message);}finally{this.setState({exportBusy:''});}}
 // The lists and settings alone, for opening them in another version of Timbre.
 async copyLibrary(){try{clearTimeout(this.saveTimer);await api.save(this.snapshot());if(await api.copyLibrary())this.say('Copy of the library saved, without the music');}catch(e){this.say(e.message);}}
 async deleteDownload(track){
  if(this.deletingDownload)return;this.deletingDownload=true;this.setState({deleteBusy:true});
  try{
   clearTimeout(this.saveTimer);await api.save(this.snapshot());
   await api.deleteDownload(track);
   const current=this.player.current;
   if(current?.id===track.id)this.player.stop();
   this.player.queue=this.player.queue.filter(t=>t.id!==track.id);
   this.player.index=current?.id===track.id?-1:this.player.queue.indexOf(current);
   this.known.delete(track.id);this.dataKeys=null;
   await new Promise(resolve=>this.setState(s=>({library:s.library.filter(t=>t.id!==track.id),fav:Object.fromEntries(Object.entries(s.fav).filter(([id])=>id!==track.id)),pls:s.pls.map(p=>({...p,ids:p.ids.filter(id=>id!==track.id)})),dialog:null,deleteBusy:false}),resolve));
   this.playerChanged();clearTimeout(this.saveTimer);await api.save(this.snapshot());await this.refreshSavedStorage();this.say('Download deleted');
  }catch(error){this.say(error.message);}finally{this.deletingDownload=false;this.setState({deleteBusy:false});}
 }
 async connect(kind,data){try{if(kind==='lastfm'){await api.lastfmConnect(data.key,data.secret);this.say('Approve in your browser, then finish here.');}else{this.setState({connections:{...this.state.connections,discordOn:true,discordStatus:'Connecting…'}});await api.discordConnect(data.id);}this.setState({dialog:null});await this.refreshAux();}catch(e){this.say(e.message);}}
 fileOf(id){return this.state.tree.find(x=>x.id===id)?.file||'';}
 async revealSong(track){try{await api.reveal(track);}catch(e){this.say(e.message);}}
 async refreshTree(){this.setState({tree:await api.localTree(),...(api.folders?{folders:await api.folders()}:{})});}
 // Runs one long job with the library saved first, so it works on what is on screen.
 async care(work){try{clearTimeout(this.saveTimer);await api.save(this.snapshot());return await work();}catch(e){this.say(e.message);return null;}}
 // Songs keep their place in playlists; only what the file says about them changes.
 async mergeSongs(tracks){
  const fresh=new Map(tracks.map(t=>[t.id,t])),merge=t=>{const n=fresh.get(t.id);return n?{...t,...n,added:t.added||n.added,downloaded:t.downloaded||n.downloaded,sourceId:t.sourceId||n.sourceId,artistId:t.artistId||n.artistId}:t;};
  for(const t of this.player.queue)Object.assign(t,merge(t));
  this.dataKeys=null;await new Promise(resolve=>this.setState(s=>{const have=new Set(s.library.map(t=>t.id));return{library:[...s.library.map(merge),...tracks.filter(t=>!have.has(t.id))]};},resolve));
  for(const t of this.state.library)if(fresh.has(t.id))this.known.set(t.id,t);
  await api.save(this.snapshot());await this.refreshTree();
 }
 async scanFolders(quiet=false){await this.care(async()=>{
  const result=await api.scanFolders(quiet);if(!result)return;const {added,updated,moved,missing,unavailable,skipped}=result;
  this.setState({missing});if(added.length||updated.length||moved)await this.mergeSongs([...updated,...added]);
  const parts=[[added.length,'added'],[updated.length,'updated'],[moved,'moved'],[missing.length,'missing']].filter(([n])=>n).map(([n,w])=>n+' '+w);
  if(skipped)this.say(`The library is full. ${skipped} new songs were left out.`);
  else if(parts.length&&(!quiet||added.length||updated.length))this.say('Music folders: '+parts.join(', '));
  else if(!quiet)this.say(unavailable.length?'A music folder is missing. Is its drive connected?':'Library up to date');
 });}
 async removeFolder(folder){try{this.setState({folders:await api.removeFolder(folder)});this.say('Folder removed. Its songs stay in your library.');}catch(e){this.say(e.message);}}
 // With a replacement, playlists and favourites use that song instead.
 async removeSongs(tracks,replacement=null,trash=false){return this.care(async()=>{
  const gone=new Set(tracks.map(t=>t.id)),current=this.player.current;
  if(trash)for(const t of tracks)await api.trashSong(t);
  await api.forgetSongs([...gone]);
  if(gone.has(current?.id))this.player.stop();
  this.player.queue=this.player.queue.filter(t=>!gone.has(t.id));this.player.index=gone.has(current?.id)?-1:this.player.queue.indexOf(current);
  const swap=ids=>[...new Set(ids.map(id=>gone.has(id)?replacement?.id:id).filter(Boolean))];
  for(const id of gone)this.known.delete(id);this.dataKeys=null;
  await new Promise(resolve=>this.setState(s=>({library:s.library.filter(t=>!gone.has(t.id)),missing:s.missing.filter(id=>!gone.has(id)),fav:Object.fromEntries(swap(Object.keys(s.fav).filter(id=>s.fav[id])).map(id=>[id,true])),pls:s.pls.map(p=>({...p,ids:swap(p.ids)}))}),resolve));
  this.playerChanged();clearTimeout(this.saveTimer);await api.save(this.snapshot());await this.refreshTree();return true;
 });}
 async dropDuplicate(track,keep,trash){if(await this.removeSongs([track],keep,trash))this.say(trash?'Moved to the trash':'Removed. The file is still on your disk.');}
 async findDuplicates(){const result=await this.care(()=>api.findDuplicates());if(result)this.setState({dialog:{kind:'duplicates',groups:result.groups,failed:result.failed.length}});}
 async checkFiles(){const result=await this.care(()=>api.checkFiles());if(result)this.setState({dialog:{kind:'problems',...result}});}
 async repairSong(track,kind,format){const song=await this.care(()=>api.repair(track,kind,format));if(song){await this.mergeSongs([song]);this.say(`Saved “${song.title}” beside the original`);}}
 async saveFromSource(provider,id,names){const result=await this.care(()=>api.sourceSave(provider,id,names));if(!result)return;await this.mergeSongs(result.tracks);const n=result.tracks.length;this.say(`Saved ${n} ${n===1?'song':'songs'} to your library`+(result.failed.length?`. ${result.failed.length} could not be downloaded.`:''));}
 moveInPlaylist(playlistId,from,to){this.setState(s=>({pls:s.pls.map(p=>{if(p.id!==playlistId||p.virtual)return p;
  // Rows leave out songs Timbre no longer knows, so positions are looked up first.
  const shown=this.playlistPositions(p),ids=[...p.ids],start=shown[from],end=to<shown.length?shown[to]:ids.length;if(start===undefined||to<0||end===start)return p;
  const [id]=ids.splice(start,1);ids.splice(end>start?end-1:end,0,id);return{...p,ids};})}));}
 playlistPositions(p){return p.ids.map((id,i)=>this.D.all.has(id)||this.known?.has(id)?i:-1).filter(i=>i>=0);}
 renderPlaylistRows(){
  const p=this.state.pls.find(x=>x.id===this.state.plId)||this.state.pls[0],shown=this.playlistPositions(p);
  const rows=shown.map((position,i)=>{const id=p.ids[position],row=this.row(this.D.all.get(id)||this.known.get(id),i),move=(label,icon,to)=>({label,icon,run:e=>{e.stopPropagation();this.setState({rowMenu:null});this.moveInPlaylist(p.id,i,to);}});
   return{...row,position:id,actions:[...(p.virtual?[]:[...(i>0?[move('Move up','bi bi-arrow-up',i-1)]:[]),...(i<shown.length-1?[move('Move down','bi bi-arrow-down',i+2)]:[])]),...row.actions]};});
  return <PlaylistRows app={this} playlist={p} rows={rows}/>;
 }
 renderFoldersGroup(){return api.folders?<><FoldersGroup app={this}/><LibraryCareGroup app={this}/></>:null;}
 canRepair(track){return !!api.repair&&track.kind==='local'&&!track.book;}
 canEditTags(track){return !!api.tagWrite&&track.kind==='local'&&!track.book;}
 openTagEditor(track){this.setState({dialog:{kind:'tags',title:'Edit Tags',track}});}
 async saveTags(track,values){
  const saved=await api.tagWrite(track,values),patch={title:saved.title,artist:saved.artist||'Unknown artist',album:saved.album,year:saved.year,trackNumber:saved.trackNumber,size:saved.size};
  for(const item of [...this.player.queue,this.known.get(track.id)])if(item?.id===track.id)Object.assign(item,patch);
  this.dataKeys=null;await new Promise(resolve=>this.setState(s=>({library:s.library.map(t=>t.id===track.id?{...t,...patch}:t)}),resolve));
  // New tags move the audio inside the file, so a loaded song is opened again.
  if(this.player.current?.id===track.id&&audio.getAttribute('src')){
   const position=audio.currentTime,paused=audio.paused,muted=audio.muted;if(paused)audio.muted=true;
   try{await this.player.playAt(this.player.index,true,position);if(paused)this.pause();}finally{audio.muted=muted;}
  }
  this.playerChanged();this.say('Tags saved');
 }
 newPlaylist(){this.setState({dialog:{kind:'playlist',title:'New playlist'}});}
 row(track,index=0){const on=this.player.current?.id===track.id;return {track,num:index+1,current:on,title:track.title,artist:track.artist,album:track.album||'',fmt:track.fmt||track.format||'Stream',dur:this.fmtTime(track.dur??track.duration),bg:on?'var(--color-accent-800)':'transparent',fg:on?'var(--color-accent-300)':'var(--color-text)',numFg:'var(--color-neutral-500)',tagBd:'var(--color-neutral-700)',tagFg:'var(--color-neutral-400)',favIcon:this.state.fav[track.id]?'bi bi-heart-fill':'bi bi-heart',favFg:this.state.fav[track.id]?'var(--color-accent)':'var(--color-neutral-500)',play:e=>e?this.songTap(e,track,()=>this.play(track.id)):this.play(track.id),fav:e=>{e.stopPropagation();this.setState(s=>({fav:{...s.fav,[track.id]:!s.fav[track.id]}}));},menuOpen:this.state.rowMenu===track.id,menuBg:this.state.rowMenu===track.id?'var(--color-neutral-800)':'transparent',context:e=>this.openTrackMenu(e,track),toggleMenu:e=>{e.stopPropagation();this.setState({rowMenu:this.state.rowMenu===track.id?null:track.id});},actions:[
  {label:this.state.fav[track.id]?'Remove favourite':'Favourite',icon:'bi bi-heart',run:()=>this.setState(s=>({fav:{...s.fav,[track.id]:!s.fav[track.id]}}))},
  {label:'Play next',icon:'bi bi-skip-end',run:()=>this.playNext(track)},
  {label:'Enqueue',icon:'bi bi-plus-square',run:()=>this.enqueue(track)},
  {label:'Add to playlist…',icon:'bi bi-music-note-list',run:()=>this.setState({plPick:track.id})},
  {label:'Track information',icon:'bi bi-info-circle',run:async()=>{const details=await api.details(track);this.setState({view:'track',trackId:track.id,fileDetails:details});}},
  ...(this.canEditTags(track)?[{label:'Edit tags…',icon:'bi bi-pencil',run:()=>this.openTagEditor(track)}]:[]),
  ...(this.canRepair(track)?[{label:'Repair audio…',icon:'bi bi-bandaid',run:()=>this.setState({dialog:{kind:'repair',track}})}]:[]),
  {label:track.kind==='youtube'?'Download to library':'Save original…',icon:'bi bi-download',run:()=>this.download(track)},
  {label:'Save as Opus 128',icon:'bi bi-arrow-clockwise',run:()=>this.saveAudio(track,'Opus 128')},
  {label:'Save as MP3 320',icon:'bi bi-arrow-clockwise',run:()=>this.saveAudio(track,'MP3 320')},
  ...(this.state.view==='playlist'&&this.state.plId!=='favourites'?[{label:'Remove from playlist',icon:'bi bi-x',run:()=>this.setState(s=>({pls:s.pls.map(p=>p.id===s.plId?{...p,ids:p.ids.filter(id=>id!==track.id)}:p)}))}]:[])
 ].map(a=>({...a,fg:'var(--color-text)',run:e=>{e.stopPropagation();this.setState({rowMenu:null});Promise.resolve(a.run()).catch(e=>this.say(e.message));}}))};}
 async loadHome(mood='All'){const version=(this.homeVersion||0)+1;this.homeVersion=version;this.setState({homeMood:mood,homeLoading:true,homeError:''});
  try{const seed=this.player.current?.kind==='youtube'?this.player.current:[...(this.known?.values()||[])].find(t=>t.kind==='youtube');const query=({All:'popular music',Chill:'chill music',Focus:'instrumental focus music',Workout:'workout music',Jazz:'jazz music',Indie:'indie music',Electronic:'electronic music'})[mood]||'popular music';
   const tracks=mood==='All'&&seed?await api.related(seed):await api.discover(query);if(version!==this.homeVersion)return;tracks.forEach(t=>this.known.set(t.id,t));this.setState({homeFeed:tracks.slice(0,30),homeLoading:false,homeSeed:mood==='All'&&seed?seed.artist:''});
  }catch(e){if(version===this.homeVersion)this.setState({homeLoading:false,homeError:'Recommendations are unavailable right now.'});}
 }
 songTap(event,track,play){play();}
 songPress(event,track){if(event.target.closest('button')&&event.target.closest('button')!==event.currentTarget)return;this.songHold.start(event,track);}
 homePlay(tracks,index=0){if(tracks.length){tracks.forEach(t=>this.known.set(t.id,t));void this.player.playQueue(tracks,index);}}
 openTrackMenu(event,track){if(!track)return;this.songHold.context();this.known?.set(track.id,track);event.preventDefault();event.stopPropagation();this.menuFocus=document.activeElement;this.setState({trackMenu:{track,x:Math.max(8,Math.min(event.clientX,window.innerWidth-228)),y:Math.max(8,Math.min(event.clientY,window.innerHeight-300))},rowMenu:null,searchOpen:false},()=>{const element=document.querySelector('.track-context-menu'),rect=element?.getBoundingClientRect();if(rect&&rect.bottom>window.innerHeight-8)this.setState(s=>s.trackMenu?{trackMenu:{...s.trackMenu,y:Math.max(8,window.innerHeight-rect.height-8)}}:null);[...element?.querySelectorAll('button')||[]].find(b=>b.getBoundingClientRect().height)?.focus();});}
 closeTrackMenu(){this.setState({trackMenu:null},()=>this.menuFocus?.isConnected&&this.menuFocus.focus());}
 renderTrackMenu(){const menu=this.state.trackMenu;if(!menu)return null;return <div data-menu className="track-context-menu" role="menu" aria-label={`Song actions: ${menu.track.title}`} style={{left:menu.x,top:menu.y}} onKeyDown={e=>{const buttons=[...e.currentTarget.querySelectorAll('button')].filter(b=>b.getBoundingClientRect().height),index=buttons.indexOf(document.activeElement);if(e.key==='Escape'){e.preventDefault();e.stopPropagation();this.closeTrackMenu();}else if(['ArrowDown','ArrowUp','Home','End'].includes(e.key)){e.preventDefault();buttons[e.key==='Home'?0:e.key==='End'?buttons.length-1:(index+(e.key==='ArrowDown'?1:-1)+buttons.length)%buttons.length]?.focus();}}}><div className="track-menu-title">{menu.track.title}</div>{api.deleteDownload&&menu.track.downloaded&&<button role="menuitem" onClick={()=>{this.closeTrackMenu();this.setState({dialog:{kind:'delete-download',title:'Delete download?',track:menu.track}});}}><i className="bi bi-trash"/>Delete download…</button>}<button className="mobile-menu-play" role="menuitem" onClick={()=>{this.homePlay([menu.track]);this.closeTrackMenu();}}><i className="bi bi-play-fill"/>Play now</button><button role="menuitem" onClick={()=>{this.setState(s=>({fav:{...s.fav,[menu.track.id]:!s.fav[menu.track.id]}}));this.closeTrackMenu();}}><i className={this.state.fav[menu.track.id]?"bi bi-heart-fill":"bi bi-heart"}/>{this.state.fav[menu.track.id]?"Remove favourite":"Favourite"}</button><button role="menuitem" onClick={()=>{this.playNext(menu.track);this.closeTrackMenu();}}><i className="bi bi-skip-end"/>Play next</button><button role="menuitem" onClick={()=>{this.enqueue(menu.track);this.closeTrackMenu();}}><i className="bi bi-plus-lg"/>Enqueue</button><button role="menuitem" onClick={()=>{this.closeTrackMenu();this.setState({plPick:menu.track.id});}}><i className="bi bi-music-note-list"/>Add to playlist…</button>{this.canEditTags(menu.track)&&<button role="menuitem" onClick={()=>{this.closeTrackMenu();this.openTagEditor(menu.track);}}><i className="bi bi-pencil"/>Edit tags…</button>}{menu.track.kind==='youtube'&&<button role="menuitem" disabled={!!this.state.jobs[menu.track.id]} onClick={()=>{this.download(menu.track);this.closeTrackMenu();}}><i className="bi bi-download"/>Download</button>}</div>;}
 renderQueueActions(track,compact=false,enqueueClass=''){return <span className={'track-queue-actions'+(compact?' compact':'')}><button className="queue-play-next" title={`Play next: ${track.title}`} aria-label={`Play next: ${track.title}`} onClick={()=>this.playNext(track)}><i className="bi bi-skip-end"/>{!compact&&'Play next'}</button><button className={enqueueClass} title={`Enqueue ${track.title}`} aria-label={`Enqueue ${track.title}`} onClick={()=>this.enqueue(track)}><i className="bi bi-plus-lg"/>{!compact&&'Enqueue'}</button></span>;}
 renderSearchQueue(row){return row.enqueue?<span className="track-queue-actions compact" onMouseDown={e=>e.preventDefault()} onClick={e=>e.stopPropagation()}>{row.playNext&&<button className="queue-play-next" title={`Play next: ${row.title}`} aria-label={`Play next: ${row.title}`} onClick={row.playNext}><i className="bi bi-skip-end"/></button>}<button className="search-queue-add" title={`Enqueue ${row.title}`} aria-label={`Enqueue ${row.title}`} onClick={row.enqueue}><i className="bi bi-plus-lg"/></button></span>:null;}
 renderNowDownload(compact=false){const track=this.player.current;if(track?.kind!=='youtube')return null;const job=this.state.jobs[track.id];const label=job?`${track.title} · ${job.label}`:`Download ${track.title}`;return <button className={`now-download${compact?' compact':''}`} title={label} aria-label={label} disabled={!!job} onClick={()=>this.download(track)}><i className={job?'bi bi-hourglass-split':'bi bi-download'}/>{!compact&&<span>{job?.label||'Download song'}</span>}</button>;}
 renderNowArtwork(style){return <div className="now-playing-art" style={style}><Artwork track={this.now()} large/></div>;}
 renderNowQueue(){const queue=this.player.queue,index=this.player.index;return <section className="now-playing-queue" aria-label="Playback queue"><div className="now-queue-heading"><h3>Queue</h3><span>{queue.length?`${index+1} of ${queue.length}`:'No songs queued'}</span></div><div className="now-queue-list">{queue.map((track,i)=><div className="now-queue-row" key={`${track.id}-${i}`} data-current={i===index} onContextMenu={e=>this.openTrackMenu(e,track)}><button className="now-queue-play" aria-current={i===index?'true':undefined} aria-label={`Play ${track.title}`} onPointerDown={e=>this.songPress(e,track)} onClick={()=>this.player.playAt(i)}><Artwork track={track}/><span className="now-queue-meta"><strong>{track.title}</strong><small>{i===index?'Now playing · ':''}{track.artist}</small></span><span className="now-queue-duration">{this.fmtTime(track.duration)}</span></button><button className="now-queue-remove" disabled={i===index} title={i===index?"The current song stays in the queue":"Remove from queue"} aria-label={`Remove ${track.title} from queue`} onClick={()=>this.player.remove(i)}><i className="bi bi-x-lg"/></button></div>)}</div></section>;}
 renderAllTrackRows(){
  const s=this.state;if(s.view!=='music'||!['Tracks','Downloads'].includes(s.musicTab))return [];
  const tracks=this.D.tracks,old=this.sortedTracks;
  if(!old||old.tracks!==tracks||old.sort!==s.sort||old.tab!==s.musicTab){const list=s.musicTab==='Downloads'?tracks.filter(t=>t.kind==='local'):[...tracks];if(s.musicTab!=='Downloads')list.sort((a,b)=>s.sort==='Title'?a.title.localeCompare(b.title):s.sort==='Artist'?a.artist.localeCompare(b.artist):(b.added||0)-(a.added||0));this.sortedTracks={tracks,sort:s.sort,tab:s.musicTab,list};}
  return this.sortedTracks.list.slice(0,s.trackWindow).map((t,i)=>this.row(t,i));
 }
 // Progress changes must not rebuild library rows; player revisions invalidate in-place queue edits.
 viewKeys(ignore=[]){return [this.D,this.playerRevision,this.player.loading,this.player.index,this.player.duration,...Object.keys(this.state).filter(k=>!ignore.includes(k)).flatMap(k=>[k,this.state[k]])];}
 cachedView(name,ignore,build){const keys=this.viewKeys(ignore),old=this[name];if(old&&keys.length===old.keys.length&&keys.every((key,i)=>key===old.keys[i]))return old.value;const value=build();this[name]={keys,value};return value;}
 renderStableMain(build){return this.cachedView('mainViewCache',['elapsed','sleepLeft'],build);}
 renderVals(){const values=this.cachedView('renderValuesCache',['elapsed'],()=>this.buildRenderVals()),duration=this.player.duration;return {...values,elapsedLabel:this.fmtTime(this.state.elapsed),totalLabel:duration?this.fmtTime(duration):'—',remainingLabel:duration?this.fmtTime(Math.max(0,duration-this.state.elapsed)):'—',progress:duration?Math.min(100,this.state.elapsed/duration*100):0};}
 buildRenderVals(){const v=super.renderVals(),D=this.D,t=this.now();
  v.searchPage=true;v.showTopSearch=api.platform!=='android'||['search','online'].includes(this.state.view);
  if(api.platform==='android'){v.phoneTabs=v.phoneTabs.filter(p=>p.id!=='artists').map(p=>p.id==='music'?{...p,fg:['music','artists','artist','album','playlist'].includes(this.state.view)?'var(--color-accent)':p.fg}:p.id==='search'?{...p,fg:['search','online'].includes(this.state.view)?'var(--color-accent)':p.fg,go:()=>this.focusSearch()}:p);}
  v.showDiscord=api.platform!=='android';v.showKeyboard=api.platform!=='android';if(!v.showDiscord)v.settingsJumps=v.settingsJumps.filter(j=>!['Discord','Keyboard'].includes(j.label));
  if(this.albumRefs.has(this.state.albumId))v.isAlbum=false;
  v.isMusic=this.state.view==='music'&&!['Home','Playlists'].includes(this.state.musicTab);v.isArtists=false;v.showPhonePlaylists=false;
  const artistNav={id:'artists',label:'Artists',icon:'bi bi-mic',hint:D.artists.length,...this.navFor('artists',['artists','artist'].includes(this.state.view)),brand:false,plain:true,go:()=>this.setState({view:'artists',searchOpen:false})};
  v.browseItems=v.browseItems.map(x=>x.id==='music'?{...x,...this.navFor('music',['music','album','playlist'].includes(this.state.view)),go:()=>this.setState({view:'music',musicTab:'Home',searchOpen:false})}:x);v.browseItems.splice(1,0,artistNav);v.browseTabs=v.browseItems;
  v.musicTabs=v.musicTabs.map(tab=>tab.label==='Tracks'?{...tab,label:'Playlists',go:()=>this.setState({view:'music',musicTab:'Playlists'})}:tab);
  v.musicTabs.push({label:'Downloads',bg:this.state.musicTab==='Downloads'?'var(--bezel)':'transparent',fg:'var(--color-text)',ring:'none',go:()=>this.setState({view:'music',musicTab:'Downloads'})});
  v.musicTabs.unshift({label:'Home',bg:'transparent',fg:'var(--color-neutral-500)',ring:'none',go:()=>this.setState({view:'music',musicTab:'Home'})});
  const rows=list=>list.map((t,i)=>this.row(t,i));const album=D.albums.find(a=>a.id===this.state.albumId)||emptyAlbum;const artist=D.artists.find(a=>a.id===this.state.artistId)||emptyArtist;
  v.artist.play=()=>this.homePlay(artist.tracks);v.artist.shuffle=()=>{this.setState({shuffle:true});this.homePlay(artist.tracks,Math.floor(Math.random()*artist.tracks.length));};
  v.albumRows=rows(album.tracks);v.artistRows=rows([...artist.tracks].sort((a,b)=>b.plays-a.plays).slice(0,5));
  if(this.state.musicTab==='Downloads'){const local=D.tracks.filter(t=>t.kind==='local');v.showTracks=true;v.showAlbums=false;v.trackCount=local.length;v.tracksMore=local.length>this.state.trackWindow;v.tracksMoreLabel='Show '+Math.min(400,local.length-this.state.trackWindow)+' more of '+(local.length-this.state.trackWindow)+' remaining';}
  v.nowArtwork=t?.artwork||'';
  const playlist=this.state.pls.find(p=>p.id===this.state.plId)||this.state.pls[0];v.playlist.rows=rows(playlist.ids.map(id=>D.all.get(id)||this.known?.get(id)).filter(Boolean));v.playlist.meta=v.playlist.rows.length+' tracks';v.playlist.empty=!v.playlist.rows.length;v.playlist.play=()=>{const tracks=playlist.ids.map(id=>D.all.get(id)||this.known?.get(id)).filter(Boolean);if(tracks.length)void this.player.playQueue(tracks);};
  v.settingsItems.push({label:'Add music files…',icon:'bi bi-plus',hint:'',bg:'transparent',fg:'var(--color-text)',go:()=>this.importMusic(false)}, {label:'Add a folder…',icon:'bi bi-folder',hint:'',bg:'transparent',fg:'var(--color-text)',go:()=>this.importMusic(true,this.state.view==='books')}, {label:'Import audiobooks…',icon:'bi bi-headphones',hint:'',bg:'transparent',fg:'var(--color-text)',go:()=>this.importMusic(false,true)});
  const selectedBook=D.books.find(b=>b.id===this.state.bookId)||D.books[0];if(selectedBook){v.book.meta=selectedBook.lengthLabel+' · '+selectedBook.chapters.length+' chapters · '+selectedBook.chapters[0].fmt;v.book.narrator=selectedBook.narrator||'Not provided';}else{v.current={...v.current,title:'Import an audiobook',author:'No audiobooks yet',narrator:'—',chapter:'',left:'',open:()=>this.importMusic(false,true),resume:()=>this.importMusic(false,true)};}
  v.newPlaylist=()=>this.newPlaylist();
  v.searchOpen=false;
  const suggestionRows=this.searchOptions().map((o,i)=>({title:o.label,sub:o.detail,meta:'',icon:'bi bi-search',badge:{label:'',icon:'',fg:'var(--color-neutral-500)'},selected:this.state.selected===i,open:o.run,track:o.track,enqueue:o.enqueue,playNext:o.playNext}));
  v.searchGroups=[...(suggestionRows.length?[{label:'Suggestions',rows:suggestionRows}]:[]),...v.searchGroups,...(this.state.online.length?[{label:'YouTube Music',rows:this.state.online.slice(0,15).map(t=>({title:t.title,sub:t.artist,meta:this.fmtTime(t.duration),track:t,icon:'bi bi-music-note',badge:{label:'Online',icon:'bi bi-cloud',fg:'var(--color-neutral-500)'},enqueue:()=>this.enqueue(t),playNext:()=>this.playNext(t),open:()=>{this.setState({searchOpen:false});void this.player.playQueue([t]);}}))}]:[])];
  v.searchGroups=v.searchGroups.map(g=>({...g,rows:g.rows.map(r=>({...r,open:e=>r.track&&e?this.songTap(e,r.track,()=>r.open(e)):r.open(e)}))}));
  v.noResults=!v.searchGroups.length&&!v.hasTop;
  v.closeSearch=()=>this.setState({searchOpen:false});v.onSearch=e=>this.searchInput(e.target.value);v.onSearchFocus=()=>this.setState({view:'search',searchOpen:false});
  v.queueRows=this.player.queue.map((track,i)=>({track,title:track.title,artist:track.artist,dur:this.fmtTime(track.duration),fg:i===this.player.index?'var(--color-accent)':'var(--color-text)',play:()=>this.player.playAt(i),remove:()=>this.player.remove(i)}));
  v.toggle=()=>this.toggle();v.next=()=>this.next();v.prev=()=>this.prev();
  v.nowTitle=this.player.loading?'Loading…':t?.title||'Nothing playing';v.nowArtist=t?`${t.artist}${t.album?' — '+t.album:''}`:'';
  v.nowKv=t?[{k:'Format',v:t.fmt},{k:'Duration',v:this.fmtTime(t.dur)},{k:'Delivery',v:t.kind==='local'?'Local file':'YouTube Music'},{k:'Bitrate',v:t.bitrate?Math.round(t.bitrate/1000)+' kbps':'Not reported'},{k:'Size',v:t.size?mb(t.size):'Not reported'}]:[];
  v.seek=e=>{if(this.player.duration>0){const r=e.currentTarget.getBoundingClientRect();audio.currentTime=(this.player.current?.startTime||0)+Math.max(0,Math.min(1,(e.clientX-r.left)/r.width))*this.player.duration;this.playerChanged();}};
  v.applyCss=()=>this.setState({cssLive:this.state.cssDraft||''});v.resetCss=()=>this.setState({cssLive:'',cssDraft:''});
  v.outputs=[{deviceId:'',label:'System default'},...this.state.devices.filter(d=>d.deviceId!=='default')].map(d=>({on:(this.state.outputId||'')===d.deviceId,label:d.label||'Audio output',icon:this.state.outputId===d.deviceId?'bi bi-check':'bi bi-volume-up',bg:'transparent',fg:'var(--color-text)',go:async()=>{try{await audio.setSinkId(d.deviceId);this.setState({outputId:d.deviceId});}catch(e){this.say('Could not switch output: '+e.message);}}}));
  v.autoplayLabel=this.state.autoplayOn!==false?'Adds similar music when the queue ends':'Stops when the queue ends';
  v.lastfmState=this.state.connections.lastfm?`Connected as ${this.state.connections.lastfmName}${this.state.connections.lastfmError?' · '+this.state.connections.lastfmError:''}${this.state.connections.lastfmWaiting?` · ${this.state.connections.lastfmWaiting} ${this.state.connections.lastfmWaiting===1?'play':'plays'} waiting to be sent`:''}`:this.state.connections.lastfmPending?'Approve in your browser':'Not connected';
  v.lastfmIconFg=this.state.connections.lastfm?'var(--color-accent)':'var(--color-neutral-500)';
  v.lastfmBtn=this.state.connections.lastfm?'Disconnect':this.state.connections.lastfmPending?'Finish connection':'Connect';
  v.toggleLastfm=async()=>{try{if(this.state.connections.lastfm)await api.lastfmDisconnect();else if(this.state.connections.lastfmPending)await api.lastfmFinish();else return this.setState({dialog:{kind:'lastfm',title:'Connect Last.fm'}});await this.refreshAux();}catch(e){this.say(e.message);}};
  v.discordState=this.state.connections.discordStatus||'Not connected';v.discordPreview=this.state.connections.discord?(this.state.discordHideBooks&&t?.book?'Listening to an audiobook':t&&!audio.paused?'Listening to '+t.title+' — '+t.artist:'Timbre is paused'):'Nothing is shared';
  v.discordKnob=this.state.connections.discordOn?'flex-end':'flex-start';v.discordTrack=this.state.connections.discordOn?'var(--color-accent)':'var(--color-neutral-700)';
  v.toggleDiscord=async()=>{if(this.state.connections.discordOn){await api.discordDisconnect();await this.refreshAux();}else if(this.state.connections.discordConfigured){await api.discordConnect();await this.refreshAux();}else this.setState({dialog:{kind:'discord',title:'Connect Discord'}});};
  v.cacheHeld=`${mb(this.state.cache.bytes)} held · ${this.state.cache.tracks} tracks`;v.cachePct=Math.min(100,this.state.cache.bytes/(this.state.cacheMb*1048576)*100);
  v.setCacheMb=e=>{const cacheMb=+e.target.value;this.setState({cacheMb});clearTimeout(this.cacheTimer);this.cacheTimer=setTimeout(()=>api.cacheLimit(cacheMb).then(cache=>this.setState({cache})),300);};
  v.createExport=()=>this.exportLibrary();v.chooseFolder=()=>this.importMusic(true);v.addFolder=()=>this.importMusic(false);
  const folders=[...new Set(this.state.tree.map(x=>x.file.slice(0,x.file.lastIndexOf('/'))))].sort(),current=folders.includes(this.state.localPath)?this.state.localPath:folders[0];
  v.localFolders=folders.map(p=>({label:p.split('/').pop(),n:this.state.tree.filter(x=>x.file.startsWith(p+'/')).length,indent:'7px',...this.navFor(p,p===current),icoFg:'var(--color-accent)',nFg:'var(--color-neutral-500)',go:()=>this.setState({localPath:p})}));v.localPathLabel=current||'No folders imported';v.localCrumbs=[{label:current||'Local files',sep:false,fg:'var(--color-text)',go:()=>{}}];
  const local=this.state.tree.filter(x=>x.file.slice(0,x.file.lastIndexOf('/'))===current);v.localRows=local.map(x=>{const t=D.all.get(x.id);return{track:t,name:x.file.split('/').pop(),size:t?.size?mb(t.size):'—',kind:t?.fmt||'Audio',icon:'bi bi-music-note',ico:'var(--color-neutral-400)',fg:'var(--color-text)',chev:'',open:()=>this.play(x.id)};});v.localCount=local.length+' tracks';v.localEmpty=!local.length;
  const info=this.state.fileDetails;if(info&&this.state.view==='track'){v.tp={title:info.title,sub:info.artist+' · '+(info.album||''),cards:[{k:'Plays',v:String(this.state.playCounts[info.id]||0),sub:'since it was added'},{k:'Length',v:this.fmtTime(info.duration),sub:info.format},{k:'Format',v:info.format,sub:info.sampleRate?info.sampleRate+' Hz':''},{k:'Size',v:info.size?mb(info.size):'—',sub:''}],fields:Object.entries({Path:info.path||'Online stream',Album:info.album||'—',Artist:info.artist,Format:info.format,Bitrate:info.bitrate?Math.round(info.bitrate/1000)+' kbps':'Not reported',Channels:info.channels||'Not reported'}).map(([k,v])=>({k,v}))};}
  // Values for the GNOME HIG layout in ui/shell.html.
  const s=this.state,plural=(n,w)=>n+' '+w+(n===1?'':'s'),localCount=D.tracks.filter(x=>x.kind==='local').length;
  v.navModelFlag=v.topNav?'top':'side';
  v.browseItems=v.browseItems.map(x=>({...x,on:!!x.current}));v.browseTabs=v.browseItems;
  v.showBack=['album','artist','book','track','settings'].includes(s.view)||(s.view==='playlist'&&!v.sideNav);v.goBack=()=>this.goBack();
  // Phones: the app name on the left of top-level pages, search and menu on the right.
  const phone=api.platform==='android';v.phoneHeaderFlag=phone?'1':'0';v.headerSearch=phone&&!v.showTopSearch;v.showBrand=v.headerSearch&&['music','artists','books','local'].includes(s.view);v.openSearch=()=>this.focusSearch();
  v.headerTitle=v.showTopSearch||v.showBrand?'':this.pageTitle();v.headerMenu=!v.sideNav;
  v.musicSummary=s.musicTab==='Downloads'?plural(localCount,'song')+' saved on this device':s.musicTab==='Tracks'?plural(D.tracks.length,'track'):plural(D.albums.length,'album')+' · '+plural(D.tracks.length,'track');
  // Phones keep albums on the Playlists page, under the playlists.
  v.albumsHeading=phone&&s.view==='music'&&s.musicTab==='Playlists'&&D.albums.length>0;v.showSummary=!v.albumsHeading;if(v.albumsHeading)v.isMusic=v.showAlbums=true;
  v.showSort=v.albumsHeading||['Albums','Tracks'].includes(s.musicTab);v.sorts=v.sorts.map(x=>({...x,on:s.sort===x.label}));
  this.showMusicEmpty=!!this.musicEmpty()&&!v.showPhonePlaylists;if(this.showMusicEmpty)v.isMusic=false;
  const nowAlbum=t&&t.ai!=null&&!t.book?D.albums[t.ai]?.id:null;
  v.albums=v.albums.map(a=>({...a,current:a.id===nowAlbum,noArtwork:!a.artwork,yearLabel:a.year?' · '+a.year:''}));
  if(s.sort==='Recent')v.albums.sort((a,b)=>(a.addedDays||0)-(b.addedDays||0));
  v.album={...v.album,noArtwork:!v.album.artwork,meta:[album.year,plural(album.n||0,'track'),album.fmt].filter(Boolean).join(' · ')};
  v.playlist={...v.playlist,meta:plural(v.playlist.rows.length,'song')+(playlist.virtual?' · updated automatically':''),hasRows:!v.playlist.empty,emptyTitle:playlist.virtual?'No Favourites Yet':'Playlist Is Empty',emptyText:playlist.virtual?'Tap the heart on a song to add it.':'Add songs from a song’s menu.',askRemove:()=>this.setState({dialog:{kind:'delete-playlist',title:'Delete Playlist?',id:playlist.id,name:playlist.name}})};
  v.hasBooks=D.books.length>0;v.noBooks=!v.hasBooks;
  const reading=D.books.find(b=>b.pct>0&&b.pct<100)||D.books.find(b=>b.pct<100);v.showContinue=!!reading;
  if(reading){const ch=reading.chapters[reading.atChapter]||reading.chapters[0];v.current={title:reading.title,author:reading.author,artwork:reading.artwork,noArtwork:!reading.artwork,byline:reading.author+(reading.narrator?' · read by '+reading.narrator:''),pct:reading.pct,left:reading.leftLabel,chapter:'Chapter '+(reading.atChapter+1)+' of '+reading.chapters.length,resumeLabel:reading.pct>0?'Resume':'Start',resume:()=>this.play(ch.id),open:()=>this.setState({view:'book',bookId:reading.id})};}
  else v.current={...v.current,noArtwork:!v.current.artwork,byline:v.current.author};
  v.bookCards=v.bookCards.map(b=>({...b,noArtwork:!b.artwork,done:b.pct>=100}));
  v.book={...v.book,noArtwork:!v.book.artwork,byline:[selectedBook?.narrator?'Read by '+selectedBook.narrator:'',v.book.meta].filter(Boolean).join(' · '),chapters:v.book.chapters.map(c=>({...c,current:c.bg!=='transparent',past:c.bg==='transparent'&&c.fg==='var(--color-neutral-500)'}))};
  v.artist={...v.artist,noArtwork:!v.artist.artwork,hasAlbums:v.artist.albums.length>0,meta:plural(artist.plays||0,'play')+' · '+plural(artist.tracks.length,'track'),albums:v.artist.albums.map(a=>({...a,noArtwork:!a.artwork,meta:[a.year,a.meta].filter(Boolean).join(' · ')}))};
  v.hasLocalFolders=folders.length>0;v.noLocalFolders=!folders.length;v.localFolders=v.localFolders.map((f,i)=>({...f,path:folders[i]}));v.localCols=v.narrow?'1fr':'220px 1fr';v.localCount=folders.length?plural(local.length,'file'):'';
  v.themeChoices=v.themeChoices.map(c=>({...c,on:c.bg!=='transparent'}));
  v.autoplayOn=s.autoplayOn!==false;v.lastfmBtnClass=s.connections.lastfm?'':'suggested';
  v.discordOn=!!s.connections.discordOn;v.discordHideOn=!!s.discordHideBooks;
  v.backgroundNote=api.platform==='android'?'Music keeps playing when you leave Timbre.':'Music keeps playing when you close the window. To stop, choose Quit Timbre in the menu.';
  v.shortcuts=[{k:'Ctrl+K or /',v:'Search'},{k:'Space',v:'Play or pause'},{k:'← →',v:'Previous or next song'},{k:'↑ ↓',v:'Volume up or down'},{k:'S',v:'Shuffle'},{k:'R',v:'Repeat'},{k:'F',v:'Favourite the current song'},{k:'Q',v:'Queue'},{k:'N',v:'Now playing'},{k:'F10',v:'Main menu'},{k:'Ctrl+,',v:'Preferences'},{k:'Ctrl+Q',v:'Quit Timbre'},{k:'Esc',v:'Close menus and overlays'}];
  v.favOn=!!(t&&s.fav[t.id]);v.shuffleOn=!!s.shuffle;v.repeatOn=s.repeat!=='off';v.playLabel=s.playing?'Pause':'Play';
  v.repeatTitle=({off:'Repeat off',all:'Repeat all',one:'Repeat one'})[s.repeat]||'Repeat';
  v.sleepActive=!!(s.sleepLeft||s.sleepChapter);v.sleepOptions=v.sleepOptions.map(o=>({...o,on:o.bg!=='transparent'}));
  v.queueHeading=this.player.queue.length?`Up Next · ${this.player.index+1} of ${this.player.queue.length}`:'The queue is empty';
  v.queueRows=v.queueRows.map((r,i)=>({...r,current:i===this.player.index}));
  v.phoneTabs=v.phoneTabs.map(p=>({...p,current:p.fg==='var(--color-accent)'?'page':undefined}));
  v.hasNowKv=v.nowKv.length>0;v.stopClick=e=>e.stopPropagation();
  v.exportModes=v.exportModes.map(m=>({...m,on:m.bg!=='transparent'}));v.exportFmts=v.exportFmts.map(m=>({...m,on:m.bg!=='transparent'}));v.exportEmpty=v.exportSummary==='Nothing chosen yet';v.hasExportAlbums=D.albums.length>0;v.hasExportBooks=D.books.length>0;
  v.exportAlbumRows=v.exportAlbumRows.map((r,i)=>({...r,meta:plural(r.items,'track'),sub:[D.albums[i]?.artist,D.albums[i]?.year].filter(Boolean).join(' · ')}));
  v.exportBookRows=v.exportBookRows.map((r,i)=>({...r,meta:plural(r.items,'chapter'),sub:[D.books[i]?.author,D.books[i]?.narrator?'read by '+D.books[i].narrator:''].filter(Boolean).join(' · ')}));
  return v;
 }
 async loadBookArtwork(book){if(!book||this.state.bookArtworkBusy)return;this.setState({bookArtworkBusy:true});try{const artwork=await api.bookArtwork(book.chapters[0]);if(!artwork)return this.say('No embedded cover found in this file');const ids=new Set(book.chapters.map(t=>t.id));this.setState(s=>({library:s.library.map(t=>ids.has(t.id)?{...t,artwork,hasArtwork:true}:t)}));this.say('Embedded book artwork loaded');}catch(e){this.say(e.message);}finally{this.setState({bookArtworkBusy:false});}}
 metadataTrack(track){return track.kind==='youtube'?track:track.sourceId?{...track,id:track.sourceId,kind:'youtube'}:null;}
 async loadAlbumArtwork(album){const track=album.tracks.find(t=>t.kind==='local');if(!track||!api.bookArtwork)return;try{const artwork=await api.bookArtwork(track);if(artwork)this.setState(s=>({library:s.library.map(t=>t.id===track.id?{...t,artwork,hasArtwork:true}:t)}));}catch{}}
 owns(track){return this.D.tracks.some(t=>t.id===track.id||t.sourceId===track.id);}
 openArtist({id='',name='',track,artwork}){const own=this.D.artists.find(a=>a.name.toLowerCase()===name.toLowerCase()),key=own?own.id:'web:'+(id||name.toLowerCase());this.artistRefs.set(key,{id,name,track,artwork});this.setState({view:'artist',artistId:key,npOpen:false});}
 openAlbum(album){const key='web:'+album.id;this.albumRefs.set(key,album);this.setState({view:'album',albumId:key,npOpen:false});}
 // Fetches an artist's or album's YouTube Music page once per session. An artist known only from local files is never looked up.
 async loadPage(key){
  if(this.state.pages[key]?.busy||this.state.pages[key]?.data)return;
  const album=this.albumRefs.get(key),own=this.D.artists.find(a=>a.id===key);let ref=this.artistRefs.get(key);
  if(!album&&!ref){ref={id:this.state.artistMetadata[key]?.artistId,track:own?.tracks.map(t=>this.metadataTrack(t)).find(Boolean)};if(!ref.id&&!ref.track)return;}
  const put=page=>this.setState(s=>({pages:{...s.pages,[key]:page}}));put({busy:true});
  try{const data=album?await api.albumPage(album.id):await api.artistPage(ref);data.songs.forEach(t=>this.known.set(t.id,t));put({data});
   if(own&&!album)this.setState(s=>({artistMetadata:{...s.artistMetadata,[key]:{artistId:data.artistId,name:data.name,description:data.description,artwork:data.artwork}}}));
  }catch(e){put({error:e.message||'Could not load this page.'});}
 }
 async loadArtistCards(){for(const artist of this.D.artists.slice(0,12)){if(this.state.view!=='artists')break;if(this.state.artistMetadata[artist.id]?.artwork||(this.artistAttempts.get(artist.id)||0)>Date.now()-300000)continue;this.artistAttempts.set(artist.id,Date.now());await this.loadArtistMetadata(artist,true);}}
 async loadArtistMetadata(artist,quiet=false){
  if(!artist||!api.artistMetadata||this.artistMetadataJobs.has(artist.id))return;const track=artist.tracks.map(t=>this.metadataTrack(t)).find(Boolean);if(!track)return;
  this.artistMetadataJobs.add(artist.id);this.setState({artistMetadataBusy:artist.id});try{const data=await api.artistMetadata(track);this.setState(s=>({artistMetadata:{...s.artistMetadata,[artist.id]:data}}));}catch(e){if(!quiet)this.say(e.message);}finally{this.artistMetadataJobs.delete(artist.id);this.setState(s=>s.artistMetadataBusy===artist.id?{artistMetadataBusy:null}:{});}
 }

 renderSearchClear(){return <button className="search-clear" title="Clear search" aria-label="Clear search" style={{visibility:this.state.q?'visible':'hidden'}} onClick={()=>{this.searchInput('');this.searchRef.current?.focus();}}><i className="bi bi-x-lg"/></button>;}
 rememberSearch(q){if(q)this.setState(s=>({history:[q,...s.history.filter(x=>x.toLowerCase()!==q.toLowerCase())].slice(0,20)}));}
 renderPlaylistLibrary(){
  const D=this.D;
  return <section className="playlist-library page" aria-label="Playlists"><div className="page-heading"><h1 className="title-2">Playlists</h1><button className="btn" onClick={()=>this.newPlaylist()}><i className="bi bi-plus-lg"/>New Playlist…</button></div><div className="boxed-list playlist-library-list">{this.state.pls.map(p=>{const count=p.ids.filter(id=>D.all.has(id)||this.known?.has(id)).length;return <button className="row activatable" key={p.id} onClick={()=>this.setState({view:'playlist',plId:p.id,searchOpen:false})}><i className={(p.virtual?'bi bi-heart-fill':'bi bi-music-note-list')+' row-icon'}/><span className="row-text"><span className="row-title">{p.name}</span><span className="row-subtitle">{count} {count===1?'song':'songs'}</span></span><i className="bi bi-chevron-right dim-label"/></button>;})}</div></section>;
 }
 renderBrand(){return <span className="brand"><svg viewBox="0 0 256 256" aria-hidden="true"><defs><linearGradient id="tone" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#18a0ff"/><stop offset="1" stopColor="#5b3df5"/></linearGradient></defs><rect width="256" height="256" rx="58" fill="url(#tone)"/><path d="M48 73v18M88 73v44M128 73v110M168 73v44M208 73v18" fill="none" stroke="#fff" strokeWidth="28" strokeLinecap="round"/></svg>Timbre</span>;}
 // Bring the chosen pill into view once, so re-renders never fight a finger scrolling the row.
 revealPill(el){if(!el||el===this.shownPill)return;this.shownPill=el;const row=el.parentElement;row.scrollLeft=el.offsetLeft-(row.clientWidth-el.offsetWidth)/2;}
 openAlbums(){if(api.platform!=='android')return this.setState({musicTab:'Albums'});this.setState({view:'music',musicTab:'Playlists'},()=>document.getElementById('library-albums')?.scrollIntoView({block:'start'}));}
 renderMusicNav(){
  const s=this.state,android=api.platform==='android';if(!['music','artists','artist','album','playlist'].includes(s.view))return null;
  // Desktop lists Artists in the sidebar; Playlists has the tab Albums used to have.
  if(!android&&['artists','artist','album','playlist'].includes(s.view))return null;
  const selected=['artists','artist'].includes(s.view)?'Artists':s.view==='album'?'Playlists':s.view==='playlist'?'Playlists':s.musicTab;
  const labels=android?['Home','Downloads','Playlists','Artists']:['Home','Downloads','Playlists','Tracks'];
  return <nav className="music-section-tabs" aria-label="Music sections"><div className="toggle-group">{labels.map(label=><button key={label} ref={android&&selected===label?el=>this.revealPill(el):undefined} aria-current={selected===label?'page':undefined} aria-pressed={selected===label} onClick={()=>this.setState({view:label==='Artists'?'artists':'music',musicTab:label==='Artists'?'Artists':label,searchOpen:false,sortOpen:false,rowMenu:null})}>{label}</button>)}</div></nav>;
 }
 musicEmpty(){const s=this.state,D=this.D;if(s.view!=='music'||['Home','Playlists'].includes(s.musicTab))return null;const n=s.musicTab==='Downloads'?D.tracks.filter(t=>t.kind==='local').length:s.musicTab==='Tracks'?D.tracks.length:D.albums.length;return n?null:s.musicTab;}
 renderMainExtras(){const s=this.state,downloads=s.musicTab==='Downloads';return <>
  {s.importBusy&&<div className="extra-bar" role="status"><span>Reading audio metadata…</span></div>}
  {Object.entries(s.jobs).map(([id,job])=><div className="extra-bar" key={id} role="status"><span>{job.track?.title} · {job.label}</span><button onClick={()=>api.cancelDownload(id)}>Cancel</button></div>)}
  {s.task&&<div className="extra-bar" role="status"><span>{taskText(s.task)}</span><button onClick={()=>api.cancelTask()}>Cancel</button></div>}
  {s.exportBusy&&<div className="extra-bar" role="status"><span>{s.exportBusy}</span><button onClick={()=>api.cancelExport()}>Cancel</button></div>}
  {s.view==='music'&&s.musicTab==='Playlists'&&this.renderPlaylistLibrary()}
  {s.view==='music'&&s.musicTab==='Home'&&<MusicHome app={this}/>}{s.view==='artists'&&<ArtistsHome app={this}/>}
  {s.view==='artist'&&<ArtistPage app={this} api={api}/>}{s.view==='album'&&this.albumRefs.has(s.albumId)&&<AlbumPage app={this}/>}
  {['search','online'].includes(s.view)&&<SearchPage app={this} api={api}/>}
  {this.showMusicEmpty&&s.view==='music'&&<div className="status-page"><i className={downloads?'bi bi-download':'bi bi-music-note-beamed'}/><h1 className="title-1">{downloads?'No Downloads':'No Music Yet'}</h1><p>{downloads?'Songs you download or import appear here.':'Import files or search online.'}</p><div className="button-row"><button className="btn pill suggested" onClick={()=>this.importMusic(false)}>Import Music…</button><button className="btn pill" onClick={()=>this.focusSearch()}>Search Online</button></div></div>}
 </>;}
 renderBookArtworkButton(){const s=this.state;if(!api.bookArtwork)return null;return <button className="btn pill" disabled={!!s.bookArtworkBusy} onClick={()=>this.loadBookArtwork(this.D.books.find(b=>b.id===s.bookId)||this.D.books[0])}>{s.bookArtworkBusy?'Reading Artwork…':'Load Cover from File'}</button>;}
 renderMainMenuButton(){const s=this.state,close=run=>()=>{this.setState({settingsOpen:false});run();};
  const items=[[['Import Music Files…',()=>this.importMusic(false)],['Import Folder…',()=>this.importMusic(true,s.view==='books')],['Import Audiobooks…',()=>this.importMusic(false,true)]],[['Export Library…',()=>this.setState({exportOpen:true})],...(api.copyLibrary?[['Save a Copy of the Library…',()=>this.copyLibrary()]]:[])],[['Preferences',()=>this.go('settings')],...(api.platform!=='android'?[['Keyboard Shortcuts',()=>this.setState({view:'settings',npOpen:false},()=>{const el=document.getElementById('settings-keyboard');el?.scrollIntoView({block:'start'});el?.focus({preventScroll:true});})]]:[]),['Quit Timbre',()=>void api.quit()]]];
  return <div className="popover-anchor" data-menu="1"><button className="btn flat icon" title="Main menu" aria-label="Main menu" aria-haspopup="menu" aria-expanded={!!s.settingsOpen} onClick={()=>this.setState(st=>({settingsOpen:!st.settingsOpen,queueOpen:false,sleepOpen:false}))}><i className="bi bi-list"/></button>{s.settingsOpen&&<div className="popover menu main-menu" role="menu" aria-label="Main menu">{items.map((group,g)=><React.Fragment key={g}>{g>0&&<div className="menu-separator" role="separator"/>}{group.map(([label,run])=><button key={label} className="menu-item" role="menuitem" onClick={close(run)}><span>{label}</span></button>)}</React.Fragment>)}</div>}</div>;}
 renderNavigationRow(){if(api.platform==='android')return null;const s=this.state;return <div className="row"><label className="row-text"><span className="row-title">Navigation</span><span className="row-subtitle">Sidebar or top bar</span></label><div className="toggle-group" role="group" aria-label="Navigation">{['Sidebar','Top bar'].map(m=><button key={m} aria-pressed={s.navModel===m} onClick={()=>this.setState({navModel:m})}>{m}</button>)}</div></div>;}
 renderRefreshDevices(){return <button className="btn flat icon small" title="Refresh devices and connections" aria-label="Refresh devices and connections" onClick={()=>this.refreshAux()}><i className="bi bi-arrow-clockwise"/></button>;}
 renderDiscordAppRow(){if(!this.state.connections.discordConfigured)return null;return <div className="row"><span className="row-text"><span className="row-title">Discord Application</span><span className="row-subtitle">Used for rich presence</span></span><button className="btn" onClick={()=>this.setState({dialog:{kind:'discord',title:'Change Discord Application'}})}>Change…</button></div>;}
 renderClearCache(){return <button className="btn" disabled={!this.state.cache.tracks} onClick={()=>api.cacheClear().then(cache=>{this.setState({cache});this.say('Offline cache cleared');})}>Clear</button>;}
 renderSavedStorageRow(){const s=this.state,u=s.savedStorage;return <section className="row stacked saved-song-storage" aria-label="Saved song storage"><div className="row-line"><span className="row-text"><span className="row-title">Saved Songs</span><span className="row-subtitle">{u?[`${mb(u.bytes)} · ${u.tracks} ${u.tracks===1?'song':'songs'}`,u.freeBytes!=null?mb(u.freeBytes)+' free on device':'',u.unknown>0?`size unavailable for ${u.unknown} files`:''].filter(Boolean).join(' · '):'Size unavailable'}</span></span><button className="btn flat icon small" title="Refresh storage" aria-label="Refresh storage" onClick={()=>this.refreshSavedStorage()}><i className="bi bi-arrow-clockwise"/></button></div>{u&&<meter min="0" max={Math.max(1,u.totalBytes||u.bytes)} value={u.bytes} aria-label="Storage used by saved songs"/>}</section>;}
 renderHistoryRow(){const n=this.state.history.length;return <div className="row"><span className="row-text"><span className="row-title">Search History</span><span className="row-subtitle">{n?`${n} recent ${n===1?'search':'searches'}`:'No recent searches'}</span></span><button className="btn" disabled={!n} onClick={()=>this.setState({history:[]})}>Clear</button></div>;}
 renderUpdatesGroup(){const u=this.state.update;return <div className="pref-group"><h2 id="settings-updates" tabIndex={-1} className="group-title">Updates</h2><div className="boxed-list"><div className="row"><span className="row-text"><span className="row-title">Automatic Updates</span><span className="row-subtitle">{u?.message||'Update status unavailable'}</span></span><button className="btn" onClick={()=>api.checkUpdates().then(update=>this.setState({update}))} disabled={['unavailable','checking','downloading','ready'].includes(u?.status)}>Check for Updates</button></div></div></div>;}
 renderFooterArt(){const t=this.now();return <div className="player-art" onClick={()=>this.setState({npOpen:true,queueOpen:false})}>{t?.artwork?<img src={t.artwork} alt="" className="art-real"/>:<i className="bi bi-music-note-beamed"/>}</div>;}
 renderRetryButton(){return this.player.current?<button className="btn flat icon" title="Reload song" aria-label="Reload song" onClick={()=>this.player.playAt(this.player.index,true)}><i className="bi bi-arrow-clockwise"/></button>:null;}
 renderMobileSleep(inNowPlaying=false){
  if(!!this.state.npOpen!==inNowPlaying)return null;
  const v=this.sleepValues;
  return <div className="mobile-sleep" data-menu="1"><button className="mobile-sleep-toggle" aria-label="Sleep timer" title={v.sleepLabel?`Sleep timer · ${v.sleepLabel}`:"Sleep timer"} data-active={!!v.sleepLabel} aria-expanded={v.sleepOpen} onClick={v.toggleSleep}><i className="bi bi-moon"/><span className="mobile-sleep-label"> Sleep timer{v.sleepLabel?' · '+v.sleepLabel:''}</span></button>{v.sleepOpen&&<div className="mobile-sleep-options" aria-label="Sleep timer options">{v.sleepOptions.map(o=><button key={o.label} onClick={o.go}>{o.label}</button>)}{v.sleepCustomOn&&<form onSubmit={v.setSleepCustom}><input aria-label="Minutes" type="number" min="1" max="600" value={v.sleepCustomVal} onChange={v.onSleepCustom}/><button type="submit">Set timer</button></form>}</div>}</div>;
 }
 renderDialog(){const dialog=this.state.dialog;if(!dialog)return null;const close=()=>this.setState({dialog:null});
  if(['duplicates','problems','missing','stats','repair'].includes(dialog.kind))return <CareDialog app={this} dialog={dialog} close={close}/>;
  if(dialog.kind==='tags')return <TagDialog key={dialog.track.id} app={this} api={api} track={dialog.track} close={close}/>;
  const submit=e=>{e.preventDefault();const data=Object.fromEntries(new FormData(e.currentTarget));
   if(dialog.kind==='delete-download'){void this.deleteDownload(dialog.track);return;}
   if(dialog.kind==='playlist'){const id=crypto.randomUUID();this.setState(s=>({pls:[...s.pls,{id,name:data.name.trim()||'New playlist',ids:dialog.trackId?[dialog.trackId]:[],virtual:false}],view:'playlist',plId:id,dialog:null}));}
   else if(dialog.kind==='delete-playlist'){this.setState(s=>({pls:s.pls.filter(p=>p.id!==dialog.id),view:s.plId===dialog.id&&s.view==='playlist'?'music':s.view,dialog:null}));this.say('Playlist deleted. Its songs are kept.');}
   else void this.connect(dialog.kind,data);};
  const body=dialog.kind==='delete-download'?<p>Delete “{dialog.track.title}” from this device? This removes the downloaded file and its library, playlist and queue entries. You can download it again later.</p>
   :dialog.kind==='playlist'?<label>Name<input name="name" autoFocus required maxLength="100" placeholder="My playlist"/></label>
   :dialog.kind==='delete-playlist'?<p>“{dialog.name}” will be removed. The songs stay in your library and no files are deleted.</p>
   :dialog.kind==='lastfm'?<><p>Enter your Last.fm API details, then approve in your browser.</p><label>API key<input name="key" required autoComplete="off"/></label><label>Shared secret<input name="secret" type="password" required autoComplete="off"/></label></>
   :<><p>Open Discord, then enter your application ID.</p><label>Application ID<input name="id" required pattern="[0-9]{16,22}" inputMode="numeric"/></label></>;
  const destructive=['delete-playlist','delete-download'].includes(dialog.kind);
  const action=dialog.kind==='delete-download'?(this.state.deleteBusy?'Deleting…':'Delete Download'):dialog.kind==='playlist'?'Create':dialog.kind==='delete-playlist'?'Delete':'Connect';
  return <div className="timbre-dialog" role="dialog" aria-modal="true" aria-label={dialog.title} onClick={e=>{if(e.target===e.currentTarget)close();}}><form onSubmit={submit}><h2>{dialog.title}</h2>{body}<div className="actions"><button type="button" onClick={close} autoFocus={destructive}>Cancel</button><button type="submit" className={destructive?'danger':''} disabled={!!this.state.deleteBusy}>{action}</button></div></form></div>;}
 render(){let values;try{values=this.renderVals();this.sleepValues=values;}catch(e){console.error(e);throw e;}return <>{renderTemplate.call(this,values)}{this.renderDialog()}{this.renderTrackMenu()}</>;}
}
createRoot(document.getElementById('app')).render(<Timbre theme="Dark" autoplay={false}/>);
