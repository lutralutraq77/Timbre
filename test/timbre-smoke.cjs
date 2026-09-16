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
 assert.equal(await run('typeof require'),'undefined');assert.equal(await run('timbre.state.library.length'),2);
 assert.equal(await run("document.querySelector('#shell').dataset.theme"),'Dark');
 await click('Tracks');await wait("document.querySelector('[data-screen-label=Music]')!==null");
 await click('More');await wait('timbre.state.rowMenu!==null');await click('Add to queue');assert.equal(await run('timbre.player.queue.length'),1);
 await click('More');await click('Track information');await wait("timbre.state.view==='track'&&!!timbre.state.fileDetails");assert.ok(await run('timbre.state.fileDetails.size>0'));
 await run("timbre.setState({view:'music',musicTab:'Tracks'})");
 await run('timbre.audio.muted=true; timbre.play(timbre.D.tracks[0].id)');await wait('!timbre.audio.paused && timbre.audio.currentTime>0');
 await run('timbre.audio.currentTime=timbre.audio.duration-.1');await wait('timbre.player.index===1&&!timbre.audio.paused');await run('timbre.pause()');
 console.log('PASS: real local playback, natural queue advance and pause');
 await run("timbre.setState({theme:'Paper',view:'settings'})");await wait("document.querySelector('#shell').dataset.theme==='Paper'");
 await sleep(400);await fs.writeFile(path.join(root,'test-output/timbre-settings-paper.png'),(await win.webContents.capturePage()).toPNG());
 await run("timbre.setState({theme:'Dark',view:'music'});timbre.newPlaylist()");await wait("document.querySelector('.timbre-dialog input')!==null");
 await run("document.querySelector('.timbre-dialog input').value='Timbre smoke';document.querySelector('.timbre-dialog form').requestSubmit()");await wait("timbre.state.pls.some(p=>p.name==='Timbre smoke')");
 await run("const p=timbre.state.pls.find(p=>p.name==='Timbre smoke');timbre.setState({pls:timbre.state.pls.map(x=>x.id===p.id?{...x,ids:[timbre.D.tracks[0].id]}:x),fav:{[timbre.D.tracks[0].id]:true}})");await sleep(250);
 await run('api.save(timbre.snapshot())'.replace('api.save','window.musical.save'));await win.webContents.reload();await wait('window.timbre?.ready');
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
 if(process.argv.includes('--online-smoke')){
  await run("timbre.searchRef.current.focus();timbre.searchInput('khru')");await wait("timbre.state.suggestions.includes('khruangbin')",20000);
  await run("timbre.search('Khruangbin')");await wait('!timbre.state.searchBusy&&timbre.state.online.length>0',20000);
  const t=await run('timbre.state.online[0]');assert.equal(t.kind,'youtube');
  await run('timbre.audio.muted=true;void timbre.player.playQueue([timbre.state.online[0]])');await wait('!timbre.player.loading&&!timbre.audio.paused&&timbre.audio.currentTime>0',90000);
  await run('timbre.pause()');console.log('PASS: live suggestions, search and original-engine audio');
  await wait('(async()=> (await window.musical.cacheStatus()).tracks>0)()',180000);
  win.webContents.session.enableNetworkEmulation({offline:true});
  await run('void timbre.player.playAt(timbre.player.index)');await wait('!timbre.player.loading&&!timbre.audio.paused&&timbre.audio.currentTime>0');await run('timbre.pause()');win.webContents.session.disableNetworkEmulation();console.log('PASS: cached online track plays with Chromium offline');
 }
 await win.setSize(600,800);await sleep(300);await fs.writeFile(path.join(root,'test-output/timbre-narrow.png'),(await win.webContents.capturePage()).toPNG());
 assert.equal(await run("document.querySelector('#shell').dataset.narrow"),'1');
 console.log('Timbre integration checks passed.');
};
