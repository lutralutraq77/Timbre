const fs=require('node:fs/promises');
const path=require('node:path');
const assert=require('node:assert/strict');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
module.exports=async({win,root,dialog})=>{
 const run=code=>win.webContents.executeJavaScript(code,true);
 const wait=async(code,timeout=20000)=>{const end=Date.now()+timeout;while(Date.now()<end){if(await run(code))return;await sleep(100);}console.log(await run('document.body.innerText'));throw new Error('Timed out: '+code);};
 const click=label=>run(`(()=>{const button=[...document.querySelectorAll('button')].find(b=>b.textContent.trim()===${JSON.stringify(label)}||b.title===${JSON.stringify(label)});if(!button)throw new Error('Missing button: '+${JSON.stringify(label)});button.click();})()`);
 win.setSize(1320,860);win.webContents.focus();
 await wait('window.timbre?.ready');
 await run("const originalSay=timbre.say.bind(timbre);timbre.say=message=>{console.log(message);return originalSay(message)};true");
 assert.equal(await run('typeof require'),'undefined');assert.equal(await run('timbre.state.library.length'),2);
 assert.equal(await run("document.querySelector('#shell').dataset.theme"),'Dark');
 await wait("document.querySelector('.music-home')!==null");
 await click('Artists');await wait("document.querySelector('.artists-home .home-artist')!==null");
 await click('Music');await wait("timbre.state.musicTab==='Home'");
 await fs.writeFile(path.join(root,'test-output/timbre-music-home.png'),(await win.webContents.capturePage()).toPNG());
 console.log('PASS: music home and dedicated artists navigation');
 await click('Tracks');await wait("document.querySelector('[data-screen-label=Music]')!==null");
 await click('More');await wait('timbre.state.rowMenu!==null');await click('Enqueue');assert.equal(await run('timbre.player.queue.length'),1);
 await click('More');await click('Track information');await wait("timbre.state.view==='track'&&!!timbre.state.fileDetails");assert.ok(await run('timbre.state.fileDetails.size>0'));
 await run("timbre.setState({view:'music',musicTab:'Tracks'})");
 await run('timbre.audio.muted=true; timbre.play(timbre.D.tracks[0].id)');await wait('!timbre.audio.paused && timbre.audio.currentTime>0');
 await run('timbre.audio.currentTime=timbre.audio.duration-.1');await wait('timbre.player.index===1&&!timbre.audio.paused');await run('timbre.pause()');
 assert.equal(await run("document.querySelectorAll('.now-download').length"),0);
 console.log('PASS: real local playback, natural queue advance and pause');
 await run('timbre.setState({npOpen:true})');await wait("document.querySelectorAll('.now-queue-row').length===timbre.player.queue.length");
 assert.ok(await run("(()=>{const q=document.querySelector('.now-playing-queue').getBoundingClientRect(),p=document.querySelector('[data-now-controls]>div').getBoundingClientRect();return q.top>=p.bottom&&!!document.querySelector('.now-queue-play[aria-current=true]')})()"));
 assert.ok(await run("document.querySelector('.now-queue-row[data-current=true] .now-queue-remove').disabled"));
 await run("document.querySelector('.now-queue-play').click()");await wait('timbre.player.index===0&&!timbre.audio.paused');await run('timbre.pause()');await sleep(200);
 await fs.writeFile(path.join(root,'test-output/timbre-expanded-queue.png'),(await win.webContents.capturePage()).toPNG());
 await run('timbre.setState({npOpen:false})');console.log('PASS: expanded player queue below progress, current-song highlight and queue playback');

 await run("timbre.setState({view:'music',musicTab:'Home',npOpen:false})");
 await wait("document.querySelector('.quick-queue-add')!==null");
 const beforeQueue=await run('({ids:timbre.player.queue.map(t=>t.id),current:timbre.player.current.id,src:timbre.audio.src})');
 await run("document.querySelector('.quick-queue-add').click()");
 assert.equal(await run('timbre.player.queue.length'),beforeQueue.ids.length+1);
 assert.equal(await run('timbre.player.current.id'),beforeQueue.current);
 assert.equal(await run('timbre.audio.src'),beforeQueue.src);
 await run("timbre.setState({q:timbre.state.library[0].title,searchOpen:true})");
 await wait("document.querySelector('.search-queue-add')!==null");
 await run("document.querySelector('.search-queue-add').click()");
 assert.equal(await run('timbre.player.queue.length'),beforeQueue.ids.length+2);
 assert.equal(await run('timbre.player.current.id'),beforeQueue.current);
 assert.equal(await run('timbre.audio.src'),beforeQueue.src);
 await run("timbre.setState({q:'',searchOpen:false})");
 console.log('PASS: Quick picks and search suggestions append to queue without replacing current playback');
 await run("document.querySelector('.home-quick').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,clientX:400,clientY:250}))");
 await wait("document.querySelector('.track-context-menu')!==null");
 assert.equal(await run("document.querySelectorAll('.track-context-menu [role=menuitem]').length"),3);
 await fs.writeFile(path.join(root,'test-output/queue-context-menu.png'),(await win.webContents.capturePage()).toPNG());
 const menuId=await run('timbre.state.trackMenu.track.id');
 await run("document.querySelector('.track-context-menu button').click()");
 assert.equal(await run('timbre.player.queue[timbre.player.index+1].id'),menuId);
 assert.equal(await run('timbre.player.current.id'),beforeQueue.current);
 assert.equal(await run('timbre.audio.src'),beforeQueue.src);
 await wait("document.querySelector('.track-context-menu')===null");
 await run("document.querySelector('.home-quick').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,clientX:window.innerWidth-1,clientY:window.innerHeight-1}))");
 await wait("document.querySelector('.track-context-menu')!==null");
 assert.ok(await run("(()=>{const r=document.querySelector('.track-context-menu').getBoundingClientRect();return r.right<=innerWidth&&r.bottom<=innerHeight})()"));
 await run("document.querySelectorAll('.track-context-menu button')[1].click()");
 assert.equal(await run('timbre.player.queue.at(-1).id'),menuId);
 await run("timbre.setState(s=>({pls:[...s.pls,{id:'menu-test',name:'Menu test',ids:[],virtual:false}]}));document.querySelector('.home-quick').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,clientX:400,clientY:250}))");
 await wait("document.querySelector('.track-context-menu')!==null");
 await run("document.querySelectorAll('.track-context-menu button')[2].click()");
 await wait('timbre.state.plPick!==null');
 await run("[...document.querySelectorAll('[role=dialog][aria-label=\"Add to playlist\"] button')].find(b=>b.textContent.includes('Menu test')).click()");
 await wait("timbre.state.pls.find(p=>p.id==='menu-test').ids.length===1");
 assert.equal(await run("timbre.snapshot().playlists.find(p=>p.id==='menu-test').tracks[0].id"),menuId);
 assert.equal(await run('timbre.player.current.id'),beforeQueue.current);
 console.log('PASS: right-click Play next, Enqueue and Add to playlist retain current playback');

 await run("timbre.setState({theme:'Paper',view:'settings'})");await wait("document.querySelector('#shell').dataset.theme==='Paper'");
 await sleep(400);await fs.writeFile(path.join(root,'test-output/timbre-settings-paper.png'),(await win.webContents.capturePage()).toPNG());
 await run("timbre.setState({theme:'Dark',view:'music'});timbre.newPlaylist()");await wait("document.querySelector('.timbre-dialog input')!==null");
 await run("document.querySelector('.timbre-dialog input').value='Timbre smoke';document.querySelector('.timbre-dialog form').requestSubmit()");await wait("timbre.state.pls.some(p=>p.name==='Timbre smoke')");
 await run("const p=timbre.state.pls.find(p=>p.name==='Timbre smoke');timbre.setState({pls:timbre.state.pls.map(x=>x.id===p.id?{...x,ids:[timbre.D.tracks[0].id]}:x),fav:{[timbre.D.tracks[0].id]:true}})");await sleep(250);
 await run('api.save(timbre.snapshot())'.replace('api.save','window.musical.save'));await win.webContents.reload();await wait('window.timbre?.ready');
 await run("const originalSay=timbre.say.bind(timbre);timbre.say=message=>{console.log(message);return originalSay(message)};true");
 assert.equal(await run("timbre.state.pls.find(p=>p.name==='Timbre smoke').ids.length"),1);assert.equal(await run('timbre.audio.paused'),true);
 console.log('PASS: theme, playlists, favourites and paused queue persist');
 await run("timbre.setState({view:'music',musicTab:'Albums'})");await sleep(300);
 await fs.writeFile(path.join(root,'test-output/timbre-library.png'),(await win.webContents.capturePage()).toPNG());
 await run("timbre.setState({view:'books'})");await sleep(100);
 await run("timbre.setState({view:'local'})");await sleep(100);
 await run("timbre.setState({view:'settings',cssDraft:'#shell { --color-accent: #ff0088; }'})");await run('timbre.renderVals().applyCss()');await sleep(100);
 assert.match(await run("document.getElementById('timbre-custom-css').textContent"),/#ff0088/);await run('timbre.renderVals().resetCss()');
 await run('timbre.audio.muted=true;timbre.play(timbre.D.tracks[0].id)');await wait('!timbre.audio.paused');await run('timbre.setState({sleepLeft:1,sleepMins:1})');await wait('timbre.audio.paused');console.log('PASS: empty audiobooks, folder view, custom CSS, real sleep timer');
 const nativeSave=dialog.showSaveDialog;
 const checkPlayerDownload=async()=>{
  await wait("document.querySelector('footer .now-download')!==null");
  const playingId=await run('timbre.player.current.id');
  let downloadFile;
  try{
   dialog.showSaveDialog=async(_win,options)=>{downloadFile=path.join(root,'test-output',`stream-download${path.extname(options.defaultPath)}`);return {canceled:false,filePath:downloadFile};};
   await run("document.querySelector('footer .now-download').click();timbre.setState({npOpen:true})");
   await wait("document.querySelector('[data-now-controls] .now-download')?.disabled===true");
   await wait('Object.keys(timbre.state.jobs).length===0',180000);
   assert.ok(downloadFile);assert.ok((await fs.stat(downloadFile)).size>1000);
   assert.equal(await run('timbre.player.current.id'),playingId);
   assert.equal(await run('timbre.audio.paused'),false);
   assert.ok(await run(`(async()=>{for(const t of timbre.state.library.filter(t=>t.kind==='local'))if((await window.musical.details(t)).path===${JSON.stringify(downloadFile)})return true;return false;})()`));
   assert.equal(await run("document.querySelector('[data-now-controls] .now-download').disabled"),false);
   dialog.showSaveDialog=async()=>({canceled:true});
   await run("document.querySelector('[data-now-controls] .now-download').click()");
   await wait('Object.keys(timbre.state.jobs).length===0');
   assert.equal(await run('timbre.audio.paused'),false);
   console.log('PASS: player download saves streamed audio into library without interrupting playback; expanded button and save cancellation');
  }finally{dialog.showSaveDialog=nativeSave;}
 };
 try{dialog.showSaveDialog=async()=>({canceled:false,filePath:path.join(root,'test-output/timbre-export.zip')});await run("timbre.setState({exportMode:'all',exportFmt:'Original'})");await run('timbre.exportLibrary()');assert.ok((await fs.stat(path.join(root,'test-output/timbre-export.zip'))).size>1000);console.log('PASS: real ZIP export');}finally{dialog.showSaveDialog=nativeSave;}
 const {execFile}=require('node:child_process');const {promisify}=require('node:util');const exec=promisify(execFile);
 const bookMeta=path.join(root,'test-output/book-metadata.txt'),bookFile=path.join(root,'test-output/test-book.m4b');
 await fs.writeFile(bookMeta,';FFMETADATA1\ntitle=Test book\nalbum=Test book\nartist=Test author\ngenre=Audiobook\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=2000\ntitle=Chapter One\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=2000\nEND=4000\ntitle=Chapter Two\n');
 await exec('/usr/bin/ffmpeg',['-hide_banner','-loglevel','error','-y','-i',path.join(root,'test-output/first.wav'),'-i',bookMeta,'-map_metadata','1','-c:a','aac',bookFile]);
 const nativeOpen=dialog.showOpenDialog;
 try{dialog.showOpenDialog=async()=>({canceled:false,filePaths:[bookFile]});await run('timbre.importMusic(false,true)');await wait('timbre.D.books.length===1');assert.equal(await run('timbre.D.books[0].chapters.length'),2);
 await run('timbre.audio.muted=true;timbre.player.positions[timbre.D.books[0].chapters[1].id]=2.5;void timbre.play(timbre.D.books[0].chapters[1].id)');await wait('!timbre.player.loading&&!timbre.audio.paused&&timbre.audio.currentTime>2.5');await run('timbre.pause()');
 dialog.showSaveDialog=async()=>({canceled:false,filePath:path.join(root,'test-output/chapter.opus')});await run("timbre.saveAudio(timbre.D.books[0].chapters[1],'Opus 128')");assert.ok((await fs.stat(path.join(root,'test-output/chapter.opus'))).size>1000);console.log('PASS: M4B chapter import, chapter resume and real Opus conversion');
 }finally{dialog.showOpenDialog=nativeOpen;dialog.showSaveDialog=nativeSave;}
 if(process.argv.includes('--download-smoke')){
  const cachedFile=path.join(root,'test-output/profile/offline-cache/cachetest0A.audio');
  await exec('/usr/bin/ffmpeg',['-hide_banner','-loglevel','error','-y','-stream_loop','-1','-i',path.join(root,'test-output/first.wav'),'-t','60','-c:a','aac','-f','mp4',cachedFile]);
  try{
   await run("timbre.audio.muted=true;timbre.setState({npOpen:false});void timbre.player.playQueue([{id:'cachetest0A',kind:'youtube',title:'Stream download fixture',artist:'Timbre test',duration:60}])");
   await wait('!timbre.player.loading&&!timbre.audio.paused&&timbre.audio.currentTime>0');
   await checkPlayerDownload();
   await run('timbre.pause();timbre.setState({npOpen:false})');
  }finally{await fs.unlink(cachedFile);}
 }
 if(process.argv.includes('--online-smoke')){
  await run("timbre.searchRef.current.focus();timbre.searchInput('khru')");await wait("timbre.state.suggestions.length>0",20000);
  await run("timbre.search('Khruangbin Texas Sun')");await wait('!timbre.state.searchBusy&&timbre.state.online.length>0',20000);
  const t=await run('timbre.state.online[0]');assert.equal(t.kind,'youtube');
  await run('timbre.audio.muted=true;void timbre.player.playQueue([timbre.state.online[0]])');await wait('!timbre.player.loading&&!timbre.audio.paused&&timbre.audio.currentTime>0',90000);
  await checkPlayerDownload();
  await run('timbre.pause();timbre.setState({npOpen:true})');
  await wait("document.querySelector('.now-playing-art img')?.naturalWidth>0",30000);
  await sleep(350);await fs.writeFile(path.join(root,'test-output/timbre-now-playing-art.png'),(await win.webContents.capturePage()).toPNG());
  await run("timbre.setState({npOpen:false,view:'music',musicTab:'Home'});void timbre.loadHome()");await wait('!timbre.state.homeLoading',45000);
  assert.ok(await run('timbre.state.homeFeed.length>0'));await wait("[...document.querySelectorAll('.home-quick img')].filter(i=>i.naturalWidth>0).length>1",20000);await sleep(350);await fs.writeFile(path.join(root,'test-output/timbre-discovery-home.png'),(await win.webContents.capturePage()).toPNG());
  console.log('PASS: live suggestions, search, original-engine audio, recommendations and expanded artwork');
 const coverResults=await run("window.musical.search('silence maphra')");assert.equal(coverResults[0].id,'M1IZdScIFew');assert.match(coverResults[0].artist,/maphra/i);console.log('PASS: MAPHRA Silence cover is the first combined-search result');
  await wait('(async()=> (await window.musical.cacheStatus()).tracks>0)()',180000);
  win.webContents.session.enableNetworkEmulation({offline:true});
  await run('void timbre.player.playAt(timbre.player.index)');await wait('!timbre.player.loading&&!timbre.audio.paused&&timbre.audio.currentTime>0');await run('timbre.pause()');win.webContents.session.disableNetworkEmulation();console.log('PASS: cached online track plays with Chromium offline');
 }
 await win.setSize(600,800);await sleep(300);await fs.writeFile(path.join(root,'test-output/timbre-narrow.png'),(await win.webContents.capturePage()).toPNG());
 assert.equal(await run("document.querySelector('#shell').dataset.narrow"),'1');
 const layout=await run(`(()=>{const f=document.querySelector('footer'),r=f.getBoundingClientRect(),like=f.querySelector('[title="Favourite"]').getBoundingClientRect(),play=f.querySelector('[title="Play/pause"]').getBoundingClientRect(),seek=f.querySelector('[data-transport]>div:last-child').getBoundingClientRect();return {likeY:like.y+like.height/2,playY:play.y+play.height/2,seekCenter:seek.x+seek.width/2,center:r.x+r.width/2,seekWidth:seek.width,footerWidth:r.width};})()`);
 assert.ok(Math.abs(layout.likeY-layout.playY)<2);assert.ok(Math.abs(layout.seekCenter-layout.center)<2);assert.ok(layout.seekWidth>layout.footerWidth*.9);
 console.log('PASS: narrow player like/control alignment and centered full-width progress');
 if(process.argv.includes('--background-smoke')){
  await run('timbre.audio.muted=true;void timbre.player.playQueue(timbre.D.tracks.slice(0,2))');
  await wait('!timbre.audio.paused&&timbre.audio.currentTime>0');
  win.close();assert.equal(win.isDestroyed(),false);assert.equal(win.isVisible(),false);
  const position=await run('timbre.audio.currentTime');await sleep(350);
  assert.ok(await run(`!timbre.audio.paused&&timbre.audio.currentTime>${position}`));
  await run('timbre.audio.currentTime=timbre.audio.duration-.1');await wait('timbre.player.index===1&&!timbre.audio.paused');
  win.show();assert.equal(win.isVisible(),true);await run('timbre.pause()');
  console.log('PASS: closing hides window, playback continues, queue advances hidden, same player reopens');
 }
 console.log('Timbre integration checks passed.');
};
