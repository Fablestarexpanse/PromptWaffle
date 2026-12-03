const { ipcMain } = require('electron');

const path = require('path');
const fs = require('fs').promises;

const logger = require('../logger');

const { DATA_DIR } = require('../data-dir');

// Image handling handlers
ipcMain.handle('save-image', async (event, imageId, imageBuffer, filename) => {
  try {
    console.log('[Main] save-image called with:', {
      imageId,
      filename,
      bufferSize: imageBuffer.byteLength
    });

    // Create the images directory if it doesn't exist
    const imagesDir = path.join(DATA_DIR, 'snippets', 'characters', 'images');
    console.log('[Main] Images directory path:', imagesDir);

    await fs.mkdir(imagesDir, { recursive: true });
    console.log('[Main] Images directory created/verified');

    // Create the full file path
    const fullPath = path.join(imagesDir, filename);
    console.log('[Main] Full file path:', fullPath);

    // Write the image buffer to file
    await fs.writeFile(fullPath, Buffer.from(imageBuffer));
    console.log('[Main] Image saved successfully:', fullPath);

    return true;
  } catch (error) {
    console.error('[Main] Error saving image:', error);
    throw error;
  }
});

ipcMain.handle(
  'save-thumbnail',
  (event, imageId, thumbnailBuffer, filename) => {
    return true;
  }
);

// Board image handling - save to app directory for portability
ipcMain.handle(
  'save-board-image',
  async (event, boardId, imageBuffer, filename) => {
    try {
      // imageBuffer is an array from renderer, convert to Buffer
      const buffer = Buffer.from(imageBuffer);
      logger.info('[Main] save-board-image called with:', {
        boardId,
        filename,
        bufferSize: buffer.length
      });

      // Create the board images directory if it doesn't exist
      const imagesDir = path.join(
        DATA_DIR,
        'snippets',
        'boards',
        'images',
        boardId
      );
      logger.info('[Main] Board images directory path:', imagesDir);

      await fs.mkdir(imagesDir, { recursive: true });
      logger.info('[Main] Board images directory created/verified');

      // Create the full file path
      const fullPath = path.join(imagesDir, filename);
      logger.info('[Main] Full file path:', fullPath);

      // Write the image buffer to file
      await fs.writeFile(fullPath, buffer);
      logger.info('[Main] Board image saved successfully:', fullPath);

      // Return relative path for storage in board JSON
      const relativePath = `snippets/boards/images/${boardId}/${filename}`;
      return { success: true, relativePath: relativePath, fullPath: fullPath };
    } catch (error) {
      logger.error('[Main] Error saving board image:', error);
      throw error;
    }
  }
);

// Delete board image from app directory
ipcMain.handle('delete-board-image', async (event, imagePath) => {
  try {
    // Handle both relative and absolute paths
    const fullPath = path.isAbsolute(imagePath)
      ? imagePath
      : path.join(DATA_DIR, imagePath);

    await fs.unlink(fullPath);
    logger.info('[Main] Board image deleted successfully:', fullPath);

    // Try to remove empty parent directory
    try {
      const parentDir = path.dirname(fullPath);
      const files = await fs.readdir(parentDir);
      if (files.length === 0) {
        await fs.rmdir(parentDir);
        logger.info('[Main] Removed empty board images directory:', parentDir);
      }
    } catch (dirError) {
      // Ignore errors when removing directory (may not be empty or may not exist)
    }

    return true;
  } catch (error) {
    logger.error('[Main] Error deleting board image:', error);
    return false;
  }
});

ipcMain.handle('load-image', async (event, imagePath) => {
  try {
    // Create full path by joining with DATA_DIR
    const fullPath = path.join(DATA_DIR, imagePath);

    // Read the image file
    const imageBuffer = await fs.readFile(fullPath);
    return imageBuffer;
  } catch (error) {
    console.error('[Main] Error loading image:', error);
    return null;
  }
});

// Handle delete image
ipcMain.handle('delete-image', async (event, imagePath) => {
  try {
    const fullPath = path.join(DATA_DIR, imagePath);
    await fs.unlink(fullPath);
    console.log('[Main] Image deleted successfully:', fullPath);
    return true;
  } catch (error) {
    console.error('[Main] Error deleting image:', error);
    return false;
  }
});

ipcMain.handle('load-image-file', async (event, imagePath) => {
  try {
    const imageBuffer = await fs.readFile(imagePath);

    return imageBuffer;
  } catch (error) {
    console.error('[Main] Error loading image file:', error);
    return null;
  }
});

ipcMain.handle('load-thumbnail', (event, thumbnailPath) => {
  return null;
});

// delete-image handler already registered above

ipcMain.handle('delete-thumbnail', (event, thumbnailPath) => {
  return true;
});

ipcMain.handle('image-exists', async (event, imagePath) => {
  try {
    console.log('[Main] image-exists called with path:', imagePath);

    // Create full path by joining with DATA_DIR
    const fullPath = path.join(DATA_DIR, imagePath);
    console.log('[Main] Full path for image-exists:', fullPath);

    // Check if file exists
    await fs.access(fullPath);
    console.log('[Main] Image exists:', fullPath);
    return true;
  } catch (error) {
    // File doesn't exist or other error
    console.log('[Main] Image does not exist:', imagePath, error.message);
    return false;
  }
});
