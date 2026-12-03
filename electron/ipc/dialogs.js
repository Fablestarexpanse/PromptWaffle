const { ipcMain, dialog, shell } = require('electron');

const { URL } = require('url');

const logger = require('../logger');

const { logSecurityEvent } = require('../security');

ipcMain.handle('open-image-dialog', async () => {
  const result = await dialog.showOpenDialog({
    properties: ['openFile', 'multiSelections'],
    filters: [
      {
        name: 'Images',
        extensions: ['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp']
      }
    ]
  });
  return result;
});

ipcMain.handle('select-folder', async () => {
  try {
    const result = await dialog.showOpenDialog({
      properties: ['openDirectory'],
      title: 'Select ComfyUI folder (e.g., ComfyUI/input/)'
    });

    if (result.canceled || !result.filePaths || result.filePaths.length === 0) {
      return { cancelled: true };
    }

    return {
      cancelled: false,
      folderPath: result.filePaths[0]
    };
  } catch (error) {
    console.error('[Main] Error in select-folder:', error);
    return {
      cancelled: true,
      error: error.message
    };
  }
});

ipcMain.handle('open-folder-dialog', async () => {
  const result = await dialog.showOpenDialog({
    properties: ['openDirectory']
  });
  return result;
});

// Open external URL handler
ipcMain.handle('openExternal', async (event, url) => {
  try {
    // Security validation - only allow http/https URLs
    if (!url || typeof url !== 'string') {
      logSecurityEvent('invalid_url', { url, operation: 'openExternal' });
      throw new Error('Invalid URL');
    }

    // Check for dangerous protocols
    if (
      url.startsWith('data:') ||
      url.startsWith('javascript:') ||
      url.startsWith('file:')
    ) {
      logSecurityEvent('dangerous_url_protocol', {
        url,
        operation: 'openExternal'
      });
      throw new Error('Dangerous URL protocol not allowed');
    }

    // Basic URL validation
    try {
      const urlObj = new URL(url);
      if (!['http:', 'https:'].includes(urlObj.protocol)) {
        logSecurityEvent('unsupported_url_protocol', {
          url,
          protocol: urlObj.protocol
        });
        throw new Error('Unsupported URL protocol');
      }
    } catch (urlError) {
      logSecurityEvent('malformed_url', { url, error: urlError.message });
      throw new Error('Malformed URL');
    }

    await shell.openExternal(url);
    return true;
  } catch (error) {
    console.error('Error opening external URL:', error);
    throw error;
  }
});

ipcMain.handle('show-save-dialog', async (event, options) => {
  try {
    const result = await dialog.showSaveDialog({
      title: options.title || 'Save File',
      defaultPath: options.defaultPath || 'untitled',
      filters: options.filters || [{ name: 'All Files', extensions: ['*'] }]
    });

    return result;
  } catch (error) {
    logger.error('[Main] Error showing save dialog:', error);
    return { canceled: true, error: error.message };
  }
});
