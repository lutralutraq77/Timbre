const { test } = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { createBackgroundPlayer } = require('../src/background.cjs');
function setup() {
 const app = new EventEmitter();
 let quitCalls=0, hidden=false, restored=false, focused=false, command;
 app.quit=()=>{quitCalls++;app.emit('before-quit');};
 const win={isDestroyed:()=>false,isMinimized:()=>true,restore:()=>{restored=true;},show:()=>{hidden=false;},hide:()=>{hidden=true;},focus:()=>{focused=true;},webContents:new EventEmitter()};
 win.webContents.executeJavaScript=async code=>{command=code;};
 let tray;
 class Tray extends EventEmitter {constructor(){super();tray=this;}setToolTip(){}setContextMenu(menu){this.menu=menu;}}
 const player=createBackgroundPlayer({app,win,Tray,Menu:{buildFromTemplate:x=>x},icon:'test.png'});
 return {app,win,player,tray,state:()=>({quitCalls,hidden,restored,focused,command})};
}
test('close hides without quitting; reopening restores the same player',()=>{
 const s=setup();let prevented=false;
 assert.equal(s.player.hideOnClose({preventDefault:()=>{prevented=true;}}),true);
 assert.equal(prevented,true);assert.equal(s.state().hidden,true);assert.equal(s.state().quitCalls,0);
 s.tray.emit('click');assert.equal(s.state().hidden,false);assert.equal(s.state().restored,true);assert.equal(s.state().focused,true);
});
test('explicit Quit and OS quit allow the window to close',()=>{
 for(const viaTray of [true,false]){const s=setup();if(viaTray)s.tray.menu.find(x=>x.label==='Quit Timbre').click();else s.app.emit('before-quit');
 assert.equal(s.player.hideOnClose({preventDefault:()=>assert.fail('Quit must not hide')}),false);}
});
test('tray controls existing player and Ctrl Q quits explicitly',()=>{
 const s=setup();s.tray.menu.find(x=>x.label==='Next track').click();assert.equal(s.state().command,'window.timbre?.next()');
 let prevented=false;s.win.webContents.emit('before-input-event',{preventDefault:()=>{prevented=true;}},{type:'keyDown',control:true,key:'q'});
 assert.equal(prevented,true);assert.equal(s.state().quitCalls,1);
});
