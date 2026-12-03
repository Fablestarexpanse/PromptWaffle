// Electron main process: app lifecycle and the main window.
// Everything else lives in electron/: data folder, updater, image viewer,
// and the IPC handlers in electron/ipc/, grouped by what they touch.
const { app, BrowserWindow, dialog } = require('electron');
const path = require('path');
const logger = require('./electron/logger');
const appWindows = require('./electron/app-windows');
const { DATA_DIR, seedDataDir } = require('./electron/data-dir');
const { initAutoUpdater } = require('./electron/updater');

logger.info('[Main] Starting application...');
logger.info('[Main] Electron version:', process.versions.electron);
logger.info('[Main] Node version:', process.versions.node);
logger.info('[Main] Platform:', process.platform);

// IPC handlers register when their module loads.
require('./electron/image-viewer');
require('./electron/ipc/files');
require('./electron/ipc/images');
require('./electron/ipc/dialogs');
require('./electron/ipc/comfyui');
require('./electron/ipc/backup');
console.log('[Main] IPC handlers registered successfully');

function createWindow() {
  console.log('[Main] Creating main window...');
  try {
    appWindows.main = new BrowserWindow({
      width: 1400,
      height: 900,
      webPreferences: {
        nodeIntegration: false,
        contextIsolation: true,
        preload: path.join(__dirname, 'preload.js')
      },
      icon: path.join(__dirname, 'src/assets/800x800 logo prompt waffel.png')
    });
    console.log('[Main] Main window created successfully');
  } catch (error) {
    console.error('[Main] Failed to create main window:', error);
    throw error;
  }

  console.log('[Main] Loading HTML file...');
  try {
    appWindows.main.loadFile(path.join(__dirname, 'src/index.html'));
    console.log('[Main] HTML file loaded successfully');
  } catch (error) {
    console.error('[Main] Failed to load HTML file:', error);
  }

  // Open DevTools in development
  if (process.argv.includes('--dev')) {
    console.log('[Main] Opening DevTools (development mode)');
    appWindows.main.webContents.openDevTools();
  }
}

console.log('[Main] Setting up app event listeners...');

app
  .whenReady()
  .then(async () => {
    console.log('[Main] App is ready, creating window...');
    try {
      try {
        await seedDataDir();
      } catch (error) {
        logger.error('[Main] Failed to set up data folder:', error);
        dialog.showErrorBox(
          'PromptWaffle could not set up its data folder',
          `${DATA_DIR}\n\n${error.message}`
        );
      }
      createWindow();
      console.log('[Main] Window created successfully');

      // Initialize auto-updater after app is ready
      initAutoUpdater();
    } catch (error) {
      console.error('[Main] Failed to create window:', error);
    }
  })
  .catch(error => {
    console.error('[Main] App ready failed:', error);
  });

app.on('window-all-closed', () => {
  console.log('[Main] All windows closed');
  if (process.platform !== 'darwin') {
    console.log('[Main] Quitting application');
    app.quit();
  }
});

app.on('activate', () => {
  console.log('[Main] App activated');
  if (BrowserWindow.getAllWindows().length === 0) {
    console.log('[Main] No windows open, creating new window');
    try {
      createWindow();
    } catch (error) {
      console.error('[Main] Failed to create window on activate:', error);
    }
  }
});

app.on('before-quit', () => {
  console.log('[Main] Application is about to quit');
});

app.on('will-quit', () => {
  console.log('[Main] Application will quit');
});
