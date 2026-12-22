const { contextBridge, ipcRenderer } = require('electron');
async function call(channel, ...args) {
  const result = await ipcRenderer.invoke(channel, ...args);
  if (!result.ok) throw new Error(result.error);
  return result.value;
}
contextBridge.exposeInMainWorld('musical', {
  quit: () => call('quit'),
  updateStatus: () => call('update-status'), checkUpdates: () => call('check-updates'),
  onUpdateStatus: listener => {
    const handler = (_event, data) => listener(data);
    ipcRenderer.on('update-status', handler);
    return () => ipcRenderer.removeListener('update-status', handler);
  },
  bookArtwork:track=>call('book-artwork',track),
  artistMetadata:track=>call('artist-metadata',track),
  searchCollections: query => call('search-collections', query), artistPage: ref => call('artist-page', ref), artistSongs: id => call('artist-songs', id), albumPage: id => call('album-page', id),
  cacheStatus:()=>call('cache-status'),cacheLimit:mb=>call('cache-limit',mb),cacheClear:()=>call('cache-clear'),cacheTrack:track=>call('cache-track',track),
  details:track=>call('file-details',track),reveal:track=>call('reveal-file',track),localTree:()=>call('local-tree'),
  connections:()=>call('connections-state'),lastfmConnect:(key,secret)=>call('lastfm-connect',key,secret),lastfmFinish:()=>call('lastfm-finish'),lastfmDisconnect:()=>call('lastfm-disconnect'),discordConnect:id=>call('discord-connect',id||''),discordDisconnect:()=>call('discord-disconnect'),presence:data=>call('presence',data),
  tagSearch: (track, query) => call('tag-search', track, query), tagDetails: id => call('tag-details', id), tagWrite: (track, values) => call('tag-write', track, values),
  folders: () => call('folders'), removeFolder: folder => call('folder-remove', folder), scanFolders: (quiet = false) => call('folders-scan', quiet === true),
  forgetSongs: ids => call('songs-forget', ids), trashSong: track => call('song-trash', track),
  findDuplicates: () => call('duplicates'), checkFiles: () => call('check-files'), repair: (track, kind, format) => call('repair', track, kind, format),
  sourceSearch: (provider, query) => call('source-search', provider, query), sourceSongs: id => call('source-songs', id), sourceSave: (provider, id, names) => call('source-save', provider, id, names),
  cancelTask: () => call('task-cancel'),
  onTask: listener => {
    const handler = (_event, data) => listener(data);
    ipcRenderer.on('task-progress', handler);
    return () => ipcRenderer.removeListener('task-progress', handler);
  },
  exportLibrary:(ids,format)=>call('export-library',ids,format),cancelExport:()=>call('cancel-export'),saveAudio:(track,format)=>call('save-audio',track,format),
  onConnections:listener=>{const handler=(_event,data)=>listener(data);ipcRenderer.on('connections-state',handler);return()=>ipcRenderer.removeListener('connections-state',handler);},
  onExportProgress:listener=>{const handler=(_event,data)=>listener(data);ipcRenderer.on('export-progress',handler);return()=>ipcRenderer.removeListener('export-progress',handler);},
  load: () => call('load'), save: state => call('save', state),
  search: query => call('search', query), related: track => call('related', track),
  discover: query => call('discover', query),
  suggest: query => call('suggest', query), cancelSearch: () => call('cancel-search'),
  download: track => call('download', track), cancelDownload: id => call('cancel-download', id),
  onDownloadProgress: listener => {
    const handler = (_event, data) => listener(data);
    ipcRenderer.on('download-progress', handler);
    return () => ipcRenderer.removeListener('download-progress', handler);
  },
  stream: (track, refresh = false) => call('stream', track, refresh === true),
  warm: track => call('warm', track), import: (folder,books=false) => call('import', Boolean(folder),books===true)
});
