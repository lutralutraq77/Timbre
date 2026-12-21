const fs = require('node:fs');
const path = require('node:path');
const { parseDocument } = require('htmlparser2');
const { buildSync } = require('esbuild');
const root = path.resolve(__dirname, '..');
const html = fs.readFileSync(path.join(root, 'ui/reference.html'), 'utf8');
let template;
const component = html.match(/<script type="text\/x-dc"[^>]*>([\s\S]*?)<\/script>/)[1];
fs.writeFileSync(path.join(root, 'ui/reference.js'), "import React from 'react';\nconst DCLogic = React.Component;\n" + component.replace('class Component extends', 'export class Reference extends').replaceAll('|| D.albums[0]', '|| this.emptyAlbum').replaceAll('|| D.artists[0]', '|| this.emptyArtist').replaceAll('|| D.books[0]', '|| this.emptyBook').replaceAll('|| D.tracks[0]', '|| this.emptyTrack').replace("      noResults: !!s.q.trim() && !searchGroups.length, isAlbum: s.view === 'album', isSettings: s.view === 'settings',\n",'').replace("isArtists: s.view === 'artists', isArtist: s.view === 'artist',","isArtists: s.view === 'artists',").replace('D.albums[0].tracks).map', '(D.albums[0] || this.emptyAlbum).tracks).map').replaceAll(': D.albums[t.ai].tracks', ': (D.albums[t.ai] || this.emptyAlbum).tracks').replace("(this.props.navModel || 'Sidebar')","(s.navModel || this.props.navModel || 'Sidebar')"));
// The window layout lives in ui/shell.html (GNOME HIG); ui/reference.html keeps the
// original design and supplies the component logic above.
template = fs.readFileSync(path.join(root, 'ui/shell.html'), 'utf8');
const variables = new Set();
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
const casing = { class:'className', tabindex:'tabIndex', spellcheck:'spellCheck', onclick:'onClick', oncontextmenu:'onContextMenu', oninput:'onInput', onchange:'onChange', onfocus:'onFocus', onsubmit:'onSubmit', onkeydown:'onKeyDown', onpointerdown:'onPointerDown' };
function compile(node, index = 0) {
  if (node.type === 'text') return /^\s*$/.test(node.data) ? 'null' : value(node.data);
  if (!node.name) return 'null';
  const attrs = node.attribs || {}, children = () => (node.children || []).map(compile).join(',');
  if (node.name === 'sc-if') return `(${value(attrs.value)} ? React.createElement(React.Fragment,null,${children()}) : null)`;
  if (node.name === 'sc-for') return `(${value(attrs.list)} || []).map((${attrs.as},_index)=>React.createElement(React.Fragment,{key:_index},${children()}))`;
  // <x-slot call="renderThing" args="true"> inserts a Timbre render method.
  if (node.name === 'x-slot') return `this.${attrs.call}(${attrs.args || ''})`;
  const props = [`key:${index}`];
  if (attrs.onclick === '{{ qr.play }}') props.push('onPointerDown:e=>this.songPress(e,qr.track)');
  if (attrs.onclick === '{{ r.play }}') props.push('onPointerDown:e=>this.songPress(e,r.track)', '"data-song-press":!!r.track');
  if (node.name === 'main') return `this.renderStableMain(()=>React.createElement('div',{className:'music-content'},this.renderMusicNav(),React.createElement('main',{className:${value(attrs.class)}},this.renderMainExtras(),${children()})))`;
  for (const [key, val] of Object.entries(attrs)) {
    props.push(JSON.stringify(casing[key] || key) + ':' + (key === 'style' ? `style(${value(val)})` : value(val)));
  }
  if (node.name === 'input' && attrs.type === 'search') props.push('onKeyDown:this.searchKey, enterKeyHint:"search", autoComplete:"off", onCompositionStart:()=>this.compositionStart(), onCompositionEnd:e=>{this.composing=false;this.searchInput(e.target.value)}, id:"search", "aria-label":"Search music", role:values.searchPage?"searchbox":"combobox", "aria-expanded":values.searchPage?undefined:!!searchOpen');
  const element = `React.createElement(${JSON.stringify(node.name)},{${props.join(',')}},${children()})`;
  return node.name === 'input' && attrs.type === 'search' ? `React.createElement(React.Fragment,null,${element},this.renderSearchClear())` : element;
}
variables.add('searchOpen');
const nodes = parseDocument(template).children;
const result = nodes.map(compile).join(',');
fs.writeFileSync(path.join(root, 'ui/template.js'), `import React from 'react';\nfunction style(text){return Object.fromEntries(text.split(';').map(s=>s.split(/:(.*)/s)).filter(p=>p[0]&&p[1]).map(([k,v])=>[k.trim().startsWith('--')?k.trim():k.trim().replace(/-([a-z])/g,(_,c)=>c.toUpperCase()),v.trim()]));}\nexport function renderTemplate(values){const {${[...variables].join(',')}}=values;return React.createElement(React.Fragment,null,${result});}\n`);
fs.writeFileSync(path.join(root,'src/timbre.css'), fs.readFileSync(path.join(root,'ui/hig.css'),'utf8'));
fs.mkdirSync(path.join(root,'src/fonts'),{recursive:true});
fs.copyFileSync(path.join(root,'node_modules/bootstrap-icons/font/fonts/bootstrap-icons.woff2'),path.join(root,'src/fonts/bootstrap-icons.woff2'));
fs.copyFileSync(path.join(root,'node_modules/bootstrap-icons/font/bootstrap-icons.css'),path.join(root,'src/icons.css'));
buildSync({entryPoints:[path.join(root,'ui/timbre.jsx')],bundle:true,minify:true,outfile:path.join(root,'src/timbre.js'),define:{'process.env.NODE_ENV':'"production"'}});
