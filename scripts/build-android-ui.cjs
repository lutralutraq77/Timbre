const fs=require('node:fs'),path=require('node:path'),{build}=require('esbuild');
const root=path.resolve(__dirname,'..'),out=path.join(root,'android/ComposeN-Zik/src/androidMain/assets/timbre');
fs.mkdirSync(path.join(out,'fonts'),{recursive:true});
for(const file of ['timbre.js','timbre.css','icons.css','player.js','fonts/bootstrap-icons.woff2'])fs.copyFileSync(path.join(root,'src',file),path.join(out,file));
const html=fs.readFileSync(path.join(root,'src/index.html'),'utf8').replace("object-src 'none';","object-src 'none'; frame-src 'none';").replace('<script src="player.js">','<script src="preload.js"></script><script src="player.js">');
fs.writeFileSync(path.join(out,'index.html'),html);
build({entryPoints:[path.join(root,'android/desktop/preload.js')],bundle:true,minify:true,outfile:path.join(out,'preload.js'),plugins:[{name:'video-id-only',setup(b){b.onResolve({filter:/backend\.cjs$/},()=>({path:'video-id',namespace:'constant'}));b.onLoad({filter:/.*/,namespace:'constant'},()=>({contents:'exports.VIDEO_ID=/^[\\w-]{11}$/;'}));}}]}).catch(error=>{console.error(error);process.exitCode=1;});
