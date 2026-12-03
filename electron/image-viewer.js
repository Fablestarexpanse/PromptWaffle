const { BrowserWindow, ipcMain } = require('electron');

const path = require('path');

const appWindows = require('./app-windows');
const { APP_ROOT } = require('./data-dir');

function createImageViewerWindow() {
  if (appWindows.imageViewer) {
    appWindows.imageViewer.focus();
    return;
  }

  try {
    appWindows.imageViewer = new BrowserWindow({
      width: 600,
      height: 500,
      minWidth: 300,
      minHeight: 200,
      webPreferences: {
        nodeIntegration: false,
        contextIsolation: true,
        preload: path.join(APP_ROOT, 'preload.js')
      },
      frame: false,
      resizable: true,
      movable: true,
      alwaysOnTop: false,
      show: false,
      icon: path.join(APP_ROOT, 'src/assets/800x800 logo prompt waffel.png')
    });
  } catch (error) {
    console.error('[Main] Error creating BrowserWindow:', error);
    return;
  }

  appWindows.imageViewer.loadFile(path.join(APP_ROOT, 'src/image-viewer.html'));

  // Open DevTools in development only
  if (process.argv.includes('--dev')) {
    appWindows.imageViewer.webContents.openDevTools();
  }

  appWindows.imageViewer.once('ready-to-show', () => {
    appWindows.imageViewer.show();
  });

  appWindows.imageViewer.on('closed', () => {
    appWindows.imageViewer = null;
  });
}

// Image viewer window handlers
ipcMain.handle('open-image-viewer', async (event, imageData) => {
  try {
    createImageViewerWindow();

    // Wait a bit for the window to be ready
    await new Promise(resolve => setTimeout(resolve, 100));

    if (appWindows.imageViewer) {
      appWindows.imageViewer.webContents.send('load-image', imageData);

      // Add a timeout to check if the window is still valid
      setTimeout(() => {
        if (appWindows.imageViewer && !appWindows.imageViewer.isDestroyed()) {
          // Window is valid, no action needed
        } else {
          console.error(
            '[Main] Image viewer window was destroyed or is invalid'
          );
        }
      }, 2000);
    } else {
      console.error('[Main] Image viewer window is null after creation');
    }

    return true;
  } catch (error) {
    console.error('[Main] Error opening image viewer:', error);
    throw error;
  }
});

ipcMain.handle('close-image-viewer', async () => {
  if (appWindows.imageViewer) {
    appWindows.imageViewer.close();
  }
  return true;
});

ipcMain.handle('minimize-image-viewer', async () => {
  if (appWindows.imageViewer) {
    appWindows.imageViewer.minimize();
  }
  return true;
});

ipcMain.handle('maximize-image-viewer', async () => {
  if (appWindows.imageViewer) {
    if (appWindows.imageViewer.isMaximized()) {
      appWindows.imageViewer.unmaximize();
    } else {
      appWindows.imageViewer.maximize();
    }
  }
  return true;
});

ipcMain.handle('set-image-viewer-position', async (event, x, y) => {
  if (appWindows.imageViewer) {
    appWindows.imageViewer.setPosition(x, y);
  }
  return true;
});

ipcMain.handle('set-image-viewer-size', async (event, width, height) => {
  if (appWindows.imageViewer) {
    appWindows.imageViewer.setSize(width, height);
  }
  return true;
});

ipcMain.handle('get-current-position', async () => {
  if (appWindows.imageViewer) {
    const position = appWindows.imageViewer.getPosition();
    return { x: position[0], y: position[1] };
  }
  return null;
});

ipcMain.handle('move-image-viewer', async (event, deltaX, deltaY) => {
  if (appWindows.imageViewer) {
    const position = appWindows.imageViewer.getPosition();
    const newX = position[0] + deltaX;
    const newY = position[1] + deltaY;
    appWindows.imageViewer.setPosition(newX, newY);
  }
  return true;
});

module.exports = { createImageViewerWindow };
