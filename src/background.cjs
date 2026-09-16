// Keep the renderer and audio engine alive when the user closes the window.
// Quitting remains explicit so updates and desktop-session shutdown can finish.
function createBackgroundPlayer({ app, win, Tray, Menu, icon, enabled = true, trayEnabled = true }) {
  let quitting = false;
  let tray;
  const show = () => {
    if (win.isDestroyed()) return;
    if (win.isMinimized()) win.restore();
    win.show();
    win.focus();
  };
  const quit = () => app.quit();
  const control = method => {
    if (!win.isDestroyed()) void win.webContents.executeJavaScript(`window.timbre?.${method}()`).catch(() => {});
  };
  app.on('before-quit', () => { quitting = true; });
  app.on('activate', show);
  if (enabled && trayEnabled) {
    try {
      tray = new Tray(icon);
      tray.setToolTip('Timbre — music keeps playing when the window is closed');
      tray.setContextMenu(Menu.buildFromTemplate([
        { label: 'Open Timbre', click: show },
        { type: 'separator' },
        { label: 'Play / Pause', click: () => control('toggle') },
        { label: 'Next track', click: () => control('next') },
        { label: 'Previous track', click: () => control('prev') },
        { type: 'separator' },
        { label: 'Quit Timbre', click: quit }
      ]));
      tray.on('click', show);
      tray.on('double-click', show);
    } catch (error) {
      // Some Linux desktops have no tray host. The launcher and Settings still work.
      console.warn('Timbre tray unavailable:', error.message);
    }
  }
  win.webContents.on('before-input-event', (event, input) => {
    if (input.type === 'keyDown' && (input.control || input.meta) && input.key.toLowerCase() === 'q') {
      event.preventDefault();
      quit();
    }
  });
  return {
    tray, show, quit,
    hideOnClose(event) {
      if (!enabled || quitting) return false;
      event.preventDefault();
      win.hide();
      return true;
    }
  };
}
module.exports = { createBackgroundPlayer };
