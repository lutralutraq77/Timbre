const fs = require('node:fs');
const path = require('node:path');
const { parseDocument } = require('htmlparser2');
const { buildSync } = require('esbuild');
const root = path.resolve(__dirname, '..');
const html = fs.readFileSync(path.join(root, 'ui/reference.html'), 'utf8');
let template = html.slice(html.indexOf('<div id="shell"'), html.indexOf('<script type="text/x-dc"'));
const component = html.match(/<script type="text\/x-dc"[^>]*>([\s\S]*?)<\/script>/)[1];
fs.writeFileSync(path.join(root, 'ui/reference.js'), "import React from 'react';\nconst DCLogic = React.Component;\n" + component.replace('class Component extends', 'export class Reference extends').replaceAll('|| D.albums[0]', '|| this.emptyAlbum').replaceAll('|| D.artists[0]', '|| this.emptyArtist').replaceAll('|| D.books[0]', '|| this.emptyBook').replaceAll('|| D.tracks[0]', '|| this.emptyTrack').replace("      noResults: !!s.q.trim() && !searchGroups.length, isAlbum: s.view === 'album', isSettings: s.view === 'settings',\n",'').replace("isArtists: s.view === 'artists', isArtist: s.view === 'artist',","isArtists: s.view === 'artists',").replace('D.albums[0].tracks).map', '(D.albums[0] || this.emptyAlbum).tracks).map').replaceAll(': D.albums[t.ai].tracks', ': (D.albums[t.ai] || this.emptyAlbum).tracks').replace("(this.props.navModel || 'Sidebar')","(s.navModel || this.props.navModel || 'Sidebar')"));
let css = html.match(/<style>([\s\S]*?)<\/style>/)[1].replaceAll('#shell[data-theme="Paper"]', '#shell[data-theme="Paper"],body[data-theme="Paper"]').replaceAll('#shell[data-theme="Dark"]', '#shell[data-theme="Dark"],body[data-theme="Dark"]');
const variables = new Set(); let hoverId = 0;
function value(text) {
  const parts = String(text || '').split(/({{[\s\S]*?}})/).filter(Boolean);
  return parts.map(part => {
    if (part.startsWith('{{')) {
      const expr = part.slice(2, -2).trim(); const id = expr.match(/^[a-zA-Z_$][\w$]*/)?.[0];
      if (id && !['true','false','null'].includes(id)) variables.add(id);
      return '(' + expr + ')';
    }
    return JSON.stringify(part);
  }).join(' + ') || '""';
}
function compile(node, index = 0) {
  if (node.type === 'text') return /^\s*$/.test(node.data) ? 'null' : value(node.data);
  if (!node.name) return 'null';
  const attrs = node.attribs || {}, children = () => (node.children || []).map(compile).join(',');
  if (node.name === 'sc-if') return `(${value(attrs.value)} ? React.createElement(React.Fragment,null,${children()}) : null)`;
  if (node.name === 'sc-for' && attrs.as === 'qr') return `(${value(attrs.list)} || []).map((qr,_index)=>React.createElement('div',{key:_index,style:{display:'flex',alignItems:'center'}},React.createElement('div',{style:{flex:1,minWidth:0}},${children()}),React.createElement('button',{title:'Remove from queue',onClick:qr.remove,style:{border:0,background:'none',color:'var(--color-neutral-500)',cursor:'pointer'}},'×')))`;
  if (node.name === 'sc-for') return `(${value(attrs.list)} || []).map((${attrs.as},_index)=>React.createElement(React.Fragment,{key:_index},${children()}))`;
  if (node.name === 'details') return 'null'; // Prototype implementation notes do not belong in the player.
  if (node.name === 'x-dc') return `React.createElement(React.Fragment,null,${children()})`;
  const props = [`key:${index}`];
  if(node.name==='div' && attrs.style==='max-width:640px;margin-top:30px')return `React.createElement('div',{'data-now-controls':true,style:style(${value(attrs.style)})},${children()},this.renderMobileSleep(true),this.renderNowDownload(),this.renderNowQueue())`;
  if(node.name==='div' && (attrs.style||'').includes('max-height:calc(100vh - 190px)'))return `this.renderNowArtwork(style(${value(attrs.style)}))`;
  if(attrs.onclick==='{{ openNp }}' && (attrs.style||'').includes('width:44px')){ variables.add('nowArtwork'); variables.add('openNp'); return `React.createElement('div',{onClick:openNp,style:style(${value(attrs.style)})},nowArtwork?React.createElement('img',{src:nowArtwork,alt:'',className:'art-real'}):React.createElement('i',{className:'bi bi-music-note-beamed',style:{color:'var(--art-ink)'}}))`; }
  if(attrs.onclick==='{{ topResult.open }}')props.push('onPointerDown:e=>this.songPress(e,topResult.track)');
  if(attrs.onclick==='{{ qr.play }}')props.push('onPointerDown:e=>this.songPress(e,qr.track)');
  if(['{{ r.play }}','{{ r.open }}'].includes(attrs.onclick))props.push('onPointerDown:e=>this.songPress(e,r.track)', '"data-song-press":!!r.track');
  if(attrs.onclick==='{{ r.open }}'){props.push('onContextMenu:e=>r.track&&this.openTrackMenu(e,r.track)', 'role:"option"', '"aria-selected":!!r.selected', 'onMouseDown:e=>e.preventDefault()');}
  if (node.name === 'button' && attrs.title === 'Now playing') return `React.createElement(React.Fragment,null,this.renderNowDownload(true),React.createElement('button',{title:'Now playing',onClick:()=>this.setState({npOpen:true,queueOpen:false}),style:style(${value(attrs.style)})},${children()}))`;
  if (node.name === 'main') { const old = children; return `this.renderStableMain(()=>React.createElement('div',{className:'music-content',style:{flex:1,minWidth:0,minHeight:0,display:'flex',flexDirection:'column'}},this.renderMusicNav(),React.createElement('main',{style:style(${value(attrs.style)})},this.renderMainExtras(),${old()},this.renderSettingsExtras())))`; }
  const casing = { class:'className', tabindex:'tabIndex', spellcheck:'spellCheck', onclick:'onClick', oncontextmenu:'onContextMenu', oninput:'onInput', onchange:'onChange', onfocus:'onFocus', onsubmit:'onSubmit', onkeydown:'onKeyDown', onpointerdown:'onPointerDown' };
  for (const [key, val] of Object.entries(attrs)) {
    if (key.startsWith('hint-')) continue;
    if (key === 'style-hover') { const id = `hover${++hoverId}`; props.push(`"data-hover":${JSON.stringify(id)}`); css += `\n[data-hover="${id}"]:hover{${val}}`; continue; }
    props.push(JSON.stringify(casing[key] || key) + ':' + (key === 'style' ? `style(${value(val)})` : value(val)));
  }
  if (node.name === 'input' && attrs.type === 'search') props.push('onKeyDown:this.searchKey, enterKeyHint:"search", autoComplete:"off", onCompositionStart:()=>this.compositionStart(), onCompositionEnd:e=>{this.composing=false;this.searchInput(e.target.value)}, id:"search", "aria-label":"Search music", role:values.mobileSearch?"searchbox":"combobox", "aria-expanded":values.mobileSearch?undefined:!!searchOpen');
  const element = `React.createElement(${JSON.stringify(node.name)},{${props.join(',')}},${children()}${node.name==='div'&&attrs.onclick==='{{ r.open }}'?',this.renderSearchQueue(r)':''})`;
  if(node.name==='input'&&attrs.type==='search')return `React.createElement(React.Fragment,null,${element},this.renderSearchClear())`;
  return node.name==='button'&&attrs.title==='Favourite'&&attrs.onclick==='{{ toggleFav }}'?`React.createElement(React.Fragment,null,${element},this.renderMobileSleep())`:element;
}
const nodes = parseDocument(template).children;
const result = nodes.map(compile).join(',');
fs.writeFileSync(path.join(root, 'ui/template.js'), `import React from 'react';\nfunction style(text){return Object.fromEntries(text.split(';').map(s=>s.split(/:(.*)/s)).filter(p=>p[0]&&p[1]).map(([k,v])=>[k.trim().startsWith('--')?k.trim():k.trim().replace(/-([a-z])/g,(_,c)=>c.toUpperCase()),v.trim()]));}\nexport function renderTemplate(values){const {${[...variables].join(',')}}=values;return React.createElement(React.Fragment,null,${result});}\n`);
fs.writeFileSync(path.join(root,'src/timbre.css'), css + '\n' + fs.readFileSync(path.join(root,'ui/additions.css'),'utf8'));
fs.mkdirSync(path.join(root,'src/fonts'),{recursive:true});
fs.copyFileSync(path.join(root,'node_modules/bootstrap-icons/font/fonts/bootstrap-icons.woff2'),path.join(root,'src/fonts/bootstrap-icons.woff2'));
fs.copyFileSync(path.join(root,'node_modules/bootstrap-icons/font/bootstrap-icons.css'),path.join(root,'src/icons.css'));
buildSync({entryPoints:[path.join(root,'ui/timbre.jsx')],bundle:true,minify:true,outfile:path.join(root,'src/timbre.js'),define:{'process.env.NODE_ENV':'"production"'}});
