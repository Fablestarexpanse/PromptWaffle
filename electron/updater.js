const { app, ipcMain } = require('electron');

const appWindows = require('./app-windows');

let autoUpdater = null;

// Auto-updater will be initialized after app is ready
function initAutoUpdater() {
  console.log('[Main] Initializing auto-updater...');
  try {
    const { autoUpdater: updater } = require('electron-updater');
    autoUpdater = updater;

    autoUpdater.autoDownload = false; // Don't auto-download, let user choose
    autoUpdater.logger = require('electron-log');
    autoUpdater.logger.transports.file.level = 'info';

    // Auto-updater events
    autoUpdater.on('checking-for-update', () => {
      console.log('Checking for updates...');
      if (appWindows.main) {
        appWindows.main.webContents.send('update-checking');
      }
    });

    autoUpdater.on('update-available', info => {
      console.log('Update available:', info);
      if (appWindows.main) {
        appWindows.main.webContents.send('update-available', info);
      }
    });

    autoUpdater.on('update-not-available', info => {
      console.log('Update not available:', info);
      if (appWindows.main) {
        appWindows.main.webContents.send('update-not-available', info);
      }
    });

    autoUpdater.on('error', err => {
      // The newest release has no latest.yml: it predates the installer build
      // (portable releases ship none). Nothing to update to, so no error toast.
      if (err.code === 'ERR_UPDATER_CHANNEL_FILE_NOT_FOUND') {
        console.warn('[Main] No installer update published yet:', err.message);
        return;
      }
      console.error('Auto-updater error:', err);
      if (appWindows.main) {
        appWindows.main.webContents.send('update-error', err.message);
      }
    });

    autoUpdater.on('download-progress', progressObj => {
      if (appWindows.main) {
        appWindows.main.webContents.send('download-progress', progressObj);
      }
    });

    autoUpdater.on('update-downloaded', info => {
      console.log('Update downloaded:', info);
      if (appWindows.main) {
        appWindows.main.webContents.send('update-downloaded', info);
      }
    });

    console.log('[Main] Auto-updater initialized successfully');
  } catch (error) {
    console.error('[Main] Failed to initialize auto-updater:', error);
  }
}

// Auto-updater IPC handlers
ipcMain.handle('check-for-updates', async () => {
  try {
    const result = await autoUpdater.checkForUpdates();
    return { success: true, result };
  } catch (error) {
    return { success: false, error: error.message };
  }
});

ipcMain.handle('download-update', async () => {
  try {
    await autoUpdater.downloadUpdate();
    return { success: true };
  } catch (error) {
    return { success: false, error: error.message };
  }
});

ipcMain.handle('install-update', () => {
  autoUpdater.quitAndInstall();
});

ipcMain.handle('get-app-version', () => {
  return app.getVersion();
});

// GitHub API handler for version checking (fallback)
ipcMain.handle('fetchLatestRelease', async (event, repoOwner, repoName) => {
  try {
    const https = require('https');

    // Validate inputs to prevent injection
    const safePattern = /^[a-zA-Z0-9-_.]+$/;
    if (!safePattern.test(repoOwner) || !safePattern.test(repoName)) {
      throw new Error('Invalid repository owner or name');
    }

    const url = `https://api.github.com/repos/${repoOwner}/${repoName}/releases/latest`;

    return new Promise((resolve, reject) => {
      const request = https.get(
        url,
        {
          headers: {
            Accept: 'application/vnd.github.v3+json',
            'User-Agent': 'PromptWaffle-App'
          }
        },
        response => {
          let data = '';

          response.on('data', chunk => {
            data += chunk;
          });

          response.on('end', () => {
            try {
              if (response.statusCode === 200) {
                const release = JSON.parse(data);
                const version = release.tag_name.replace(/^v/, '');

                resolve({
                  version,
                  name: release.name,
                  body: release.body,
                  html_url: release.html_url,
                  published_at: release.published_at,
                  prerelease: release.prerelease
                });
              } else {
                reject(
                  new Error(
                    `GitHub API responded with status: ${response.statusCode}`
                  )
                );
              }
            } catch (error) {
              reject(new Error('Failed to parse GitHub API response'));
            }
          });
        }
      );

      request.on('error', error => {
        reject(error);
      });

      request.setTimeout(10000, () => {
        request.destroy();
        reject(new Error('Request timeout'));
      });
    });
  } catch (error) {
    console.error('Error fetching latest release:', error);
    throw error;
  }
});

module.exports = { initAutoUpdater };
