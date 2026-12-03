const { ipcMain, dialog } = require('electron');

const path = require('path');
const fs = require('fs').promises;

// ComfyUI Integration Handler - File-based approach
// Saves prompt to a text file that ComfyUI node can read
ipcMain.handle('select-folder-and-save-prompt', async (event, prompt) => {
  try {
    if (!prompt || typeof prompt !== 'string') {
      return {
        success: false,
        error: 'Invalid prompt: must be a non-empty string'
      };
    }

    // Open folder selection dialog
    const result = await dialog.showOpenDialog({
      properties: ['openDirectory'],
      title: 'Select folder to save prompt file (e.g., ComfyUI input folder)'
    });

    if (result.canceled || !result.filePaths || result.filePaths.length === 0) {
      return { success: false, cancelled: true };
    }

    const folderPath = result.filePaths[0];
    const filename = 'promptwaffle_prompt.txt';
    const filePath = path.join(folderPath, filename);

    // Write the prompt to the file
    await fs.writeFile(filePath, prompt, 'utf8');
    console.log('[Main] Prompt saved to:', filePath);

    return {
      success: true,
      filePath: filePath,
      folderPath: folderPath,
      filename: filename
    };
  } catch (error) {
    console.error('[Main] Error saving prompt to file:', error);
    return {
      success: false,
      error: error.message || 'Failed to save prompt file'
    };
  }
});

ipcMain.handle(
  'save-prompt-to-file',
  async (event, prompt, folderPath, filename = 'promptwaffle_prompt.txt') => {
    try {
      if (!prompt || typeof prompt !== 'string') {
        return {
          success: false,
          error: 'Invalid prompt: must be a non-empty string'
        };
      }

      if (!folderPath || typeof folderPath !== 'string') {
        return { success: false, error: 'Invalid folder path' };
      }

      const filePath = path.join(folderPath, filename);

      // Ensure directory exists
      try {
        await fs.mkdir(folderPath, { recursive: true });
      } catch (mkdirError) {
        // Directory might already exist, that's okay
        console.log('[Main] Directory creation note:', mkdirError.message);
      }

      // Write the prompt to the file
      await fs.writeFile(filePath, prompt, 'utf8');
      console.log('[Main] Prompt saved to:', filePath);

      return {
        success: true,
        filePath: filePath,
        folderPath: folderPath,
        filename: filename
      };
    } catch (error) {
      console.error('[Main] Error saving prompt to file:', error);
      return {
        success: false,
        error: error.message || 'Failed to save prompt file'
      };
    }
  }
);
