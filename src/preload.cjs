const { contextBridge, ipcRenderer } = require('electron');
async function call(channel, ...args) {
  const result = await ipcRenderer.invoke(channel, ...args);
  if (!result.ok) throw new Error(result.error);
  return result.value;
}
contextBridge.exposeInMainWorld('musical', {
  load: () => call('load'), save: state => call('save', state),
  search: query => call('search', query), related: track => call('related', track),
  suggest: query => call('suggest', query), cancelSearch: () => call('cancel-search'),
  download: track => call('download', track), cancelDownload: id => call('cancel-download', id),
  onDownloadProgress: listener => {
    const handler = (_event, data) => listener(data);
    ipcRenderer.on('download-progress', handler);
    return () => ipcRenderer.removeListener('download-progress', handler);
  },
  stream: (track, refresh = false) => call('stream', track, refresh === true),
  warm: track => call('warm', track), import: folder => call('import', Boolean(folder))
});
