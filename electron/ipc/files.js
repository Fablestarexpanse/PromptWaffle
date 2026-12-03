const { ipcMain } = require('electron');

const path = require('path');
const fs = require('fs').promises;

const { DATA_DIR } = require('../data-dir');

const {
  validateAndSanitizePath,
  validateFileSize,
  logSecurityEvent
} = require('../security');

// Ensure snippets directory exists
async function ensureSnippetsDir() {
  const snippetsDir = path.join(DATA_DIR, 'snippets');
  try {
    await fs.access(snippetsDir);
  } catch {
    await fs.mkdir(snippetsDir, { recursive: true });
  }
}

// IPC Handlers
console.log('[Main] Registering IPC handlers...');

ipcMain.handle('fs-rm', async (event, filePath, options = {}) => {
  try {
    const sanitizedPath = validateAndSanitizePath(filePath);
    if (!sanitizedPath) {
      logSecurityEvent('invalid_file_path', { filePath, operation: 'fs-rm' });
      throw new Error('Invalid file path');
    }

    const fullPath = path.join(DATA_DIR, filePath);

    // Ensure path is within app directory
    const appDir = DATA_DIR;
    if (!fullPath.startsWith(appDir)) {
      logSecurityEvent('path_traversal_attempt', {
        filePath: filePath,
        operation: 'fs-rm'
      });
      throw new Error('Access denied: Path outside application directory');
    }

    // Use fs.rm for both files and folders, with options for recursive deletion
    await fs.rm(fullPath, { recursive: true, force: true, ...options });
    return true;
  } catch (error) {
    console.error('Error deleting file or folder:', {
      filePath,
      options,
      error: error.stack || error
    });
    throw error;
  }
});

ipcMain.handle('fs-rename', async (event, oldPath, newPath) => {
  try {
    await ensureSnippetsDir();

    // Sanitize paths using security utility
    const sanitizedOldPath = validateAndSanitizePath(oldPath);
    const sanitizedNewPath = validateAndSanitizePath(newPath);

    if (!sanitizedOldPath || !sanitizedNewPath) {
      logSecurityEvent('invalid_file_path', {
        oldPath,
        newPath,
        operation: 'fs-rename'
      });
      throw new Error('Invalid file path');
    }

    const fullOldPath = path.join(DATA_DIR, sanitizedOldPath);
    const fullNewPath = path.join(DATA_DIR, sanitizedNewPath);

    // Ensure paths are within app directory
    const appDir = DATA_DIR;
    if (!fullOldPath.startsWith(appDir) || !fullNewPath.startsWith(appDir)) {
      throw new Error('Access denied: Path outside application directory');
    }

    const newDir = path.dirname(fullNewPath);
    await fs.mkdir(newDir, { recursive: true });
    await fs.rename(fullOldPath, fullNewPath);
    return true;
  } catch (error) {
    console.error('Error renaming file:', error);
    throw error;
  }
});

ipcMain.handle('fs-listFiles', async (event, dirPath) => {
  try {
    const sanitizedPath = validateAndSanitizePath(dirPath, []);
    if (!sanitizedPath) {
      logSecurityEvent('invalid_file_path', {
        dirPath,
        operation: 'fs-listFiles'
      });
      return [];
    }
    const fullPath = path.join(DATA_DIR, sanitizedPath);
    const items = await fs.readdir(fullPath, { withFileTypes: true });
    return items.map(item => ({
      name: item.name,
      isDirectory: item.isDirectory(),
      isFile: item.isFile()
    }));
  } catch (error) {
    console.error('Error listing files:', error);
    return [];
  }
});

ipcMain.handle('fs-exists', async (event, filePath) => {
  try {
    const sanitizedPath = validateAndSanitizePath(filePath);
    if (!sanitizedPath) {
      return false;
    }
    const fullPath = path.join(DATA_DIR, sanitizedPath);
    await fs.access(fullPath);
    return true;
  } catch {
    return false;
  }
});

ipcMain.handle('fs-mkdir', async (event, dirPath) => {
  try {
    const sanitizedPath = validateAndSanitizePath(dirPath, []);
    if (!sanitizedPath) {
      logSecurityEvent('invalid_file_path', { dirPath, operation: 'fs-mkdir' });
      throw new Error('Invalid directory path');
    }
    const fullPath = path.join(DATA_DIR, sanitizedPath);
    await fs.mkdir(fullPath, { recursive: true });
    return true;
  } catch (error) {
    console.error('Error creating directory:', error);
    throw error;
  }
});

ipcMain.handle('fs-readdir', async (event, dirPath) => {
  try {
    // Handle absolute paths correctly
    const fullPath = path.isAbsolute(dirPath)
      ? dirPath
      : path.join(DATA_DIR, dirPath);
    const items = await fs.readdir(fullPath, { withFileTypes: true });
    return items.map(item => ({
      name: item.name,
      isDirectory: item.isDirectory(),
      isFile: item.isFile()
    }));
  } catch (error) {
    console.error('Error reading directory:', error);
    return [];
  }
});

ipcMain.handle('fs-stat', async (event, filePath) => {
  try {
    // Handle absolute paths correctly
    const fullPath = path.isAbsolute(filePath)
      ? filePath
      : path.join(DATA_DIR, filePath);
    const stats = await fs.stat(fullPath);
    return {
      isFile: stats.isFile(),
      isDirectory: stats.isDirectory(),
      size: stats.size,
      mtime: stats.mtime,
      ctime: stats.ctime
    };
  } catch (error) {
    console.error('Error getting file stats:', error);
    return null;
  }
});

ipcMain.handle('open-data-path', async () => {
  try {
    const dataPath = path.join(DATA_DIR, 'snippets');
    await ensureSnippetsDir();
    return dataPath;
  } catch (error) {
    console.error('Error opening data path:', error);
    throw error;
  }
});

ipcMain.handle('get-comfyui-folder', async () => {
  try {
    // Return the comfyui folder in the PromptWaffle directory
    const comfyuiFolder = path.join(DATA_DIR, 'comfyui');
    // Ensure the folder exists
    await fs.mkdir(comfyuiFolder, { recursive: true });
    return comfyuiFolder;
  } catch (error) {
    console.error('Error getting ComfyUI folder:', error);
    throw error;
  }
});

// open-external handler moved to openExternal with security validation below

// Ensure boards directory exists
async function ensureBoardsDir() {
  const boardsDir = path.join(DATA_DIR, 'boards');
  try {
    await fs.access(boardsDir);
  } catch {
    await fs.mkdir(boardsDir, { recursive: true });
  }
}

// Ensure exports directory exists
async function ensureExportsDir() {
  const exportsDir = path.join(DATA_DIR, 'exports');
  try {
    await fs.access(exportsDir);
  } catch {
    await fs.mkdir(exportsDir, { recursive: true });
  }
}

// Ensure characters directory exists
async function ensureCharactersDir() {
  const charactersDir = path.join(DATA_DIR, 'snippets', 'characters');
  try {
    await fs.access(charactersDir);
  } catch {
    await fs.mkdir(charactersDir, { recursive: true });
  }
}

// Handle app state and boards file operations
ipcMain.handle('fs-readFile', async (event, filePath) => {
  try {
    const sanitizedPath = validateAndSanitizePath(filePath);
    if (!sanitizedPath) {
      logSecurityEvent('invalid_file_path', {
        filePath,
        operation: 'fs-readFile'
      });
      throw new Error('Invalid file path');
    }

    const fullPath = path.join(DATA_DIR, sanitizedPath);
    const content = await fs.readFile(fullPath, 'utf8');
    return content;
  } catch (error) {
    if (error.code === 'ENOENT') {
      // File doesn't exist, return null to indicate this
      return null;
    }
    console.error('Error reading file:', error);
    throw error;
  }
});

ipcMain.handle('fs-writeFile', async (event, filePath, content) => {
  try {
    console.log('[Main] fs-writeFile handler called with:', filePath);
    // Security validation - use appropriate extensions based on file path
    let allowedExtensions;
    if (filePath.startsWith('exports/')) {
      allowedExtensions = ['md', 'txt', 'json'];
    } else if (filePath.startsWith('snippets/characters/')) {
      allowedExtensions = ['json', 'png', 'jpg', 'jpeg', 'gif', 'bmp', 'webp'];
    } else {
      allowedExtensions = [
        'txt',
        'json',
        'png',
        'jpg',
        'jpeg',
        'gif',
        'bmp',
        'webp'
      ];
    }

    const sanitizedPath = validateAndSanitizePath(filePath, allowedExtensions);
    if (!sanitizedPath) {
      logSecurityEvent('invalid_file_path', {
        filePath,
        operation: 'fs-writeFile'
      });
      throw new Error('Invalid file path');
    }

    // Validate content size
    if (!validateFileSize(content)) {
      logSecurityEvent('file_too_large', {
        filePath: sanitizedPath,
        contentSize:
          typeof content === 'string' ? content.length : content.byteLength
      });
      throw new Error('File content too large');
    }

    // Ensure appropriate directory exists
    if (sanitizedPath.startsWith('snippets/')) {
      await ensureSnippetsDir();
      if (sanitizedPath.startsWith('snippets/characters/')) {
        await ensureCharactersDir();
      }
    } else if (sanitizedPath.startsWith('boards/')) {
      await ensureBoardsDir();
    } else if (sanitizedPath.startsWith('exports/')) {
      await ensureExportsDir();
    }

    const fullPath = path.join(DATA_DIR, sanitizedPath);
    const dir = path.dirname(fullPath);
    await fs.mkdir(dir, { recursive: true });
    await fs.writeFile(fullPath, content, 'utf8');
    return true;
  } catch (error) {
    console.error('Error writing file:', error);
    throw error;
  }
});

// Get initial data for the sidebar
ipcMain.handle('get-initial-data', async () => {
  try {
    console.log('[Main] get-initial-data handler called');
    await ensureSnippetsDir();

    const snippetsDir = path.join(DATA_DIR, 'snippets');
    const sidebarTree = await buildSidebarTree(snippetsDir);

    return {
      sidebarTree
    };
  } catch (error) {
    console.error('Error getting initial data:', error);
    return {
      sidebarTree: []
    };
  }
});

// Build sidebar tree structure
async function buildSidebarTree(dirPath, relativePath = '') {
  try {
    const items = await fs.readdir(dirPath, { withFileTypes: true });
    const tree = [];

    for (const item of items) {
      const itemPath = path.join(relativePath, item.name);
      const fullPath = path.join(dirPath, item.name);

      if (item.isDirectory()) {
        // Skip the images folder - it shouldn't appear in the sidebar
        if (item.name === 'images') {
          continue;
        }

        const children = await buildSidebarTree(fullPath, itemPath);
        tree.push({
          type: 'folder',
          name: item.name,
          path: itemPath,
          children
        });
      } else if (item.isFile()) {
        if (item.name.endsWith('.txt')) {
          // Handle text file snippets
          try {
            const content = await fs.readFile(fullPath, 'utf8');
            const snippet = parseSnippetTextFile(content);
            if (snippet) {
              tree.push({
                type: 'snippet',
                name: item.name,
                path: itemPath,
                content: snippet
              });
            }
          } catch (error) {
            console.error(`Error reading snippet file ${itemPath}: `, error);
          }
        } else if (item.name.endsWith('.json')) {
          // Try to detect if this is a board file (has id, name, cards, tags)
          try {
            const content = await fs.readFile(fullPath, 'utf8');
            const parsed = JSON.parse(content);
            if (
              parsed &&
              typeof parsed === 'object' &&
              parsed.id &&
              parsed.name &&
              Array.isArray(parsed.cards) &&
              Array.isArray(parsed.tags)
            ) {
              // Treat as board
              tree.push({
                type: 'board',
                name: parsed.name,
                path: itemPath,
                content: parsed,
                tags: parsed.tags || []
              });
            } else if (
              parsed &&
              typeof parsed === 'object' &&
              parsed.text &&
              typeof parsed.text === 'string'
            ) {
              // Treat as JSON snippet
              tree.push({
                type: 'snippet',
                name: item.name.replace('.json', ''),
                path: itemPath,
                content: parsed
              });
            } else {
              // Treat as legacy snippet JSON
              tree.push({
                type: 'snippet',
                name: item.name,
                path: itemPath,
                content: parsed
              });
            }
          } catch (error) {
            console.error(`Error reading JSON file ${itemPath}: `, error);
          }
        }
      }
    }

    // Ensure "Cut Snippets" folder is always at the top
    const cutSnippetsIndex = tree.findIndex(
      item => item.type === 'folder' && item.name === 'Cut Snippets'
    );
    if (cutSnippetsIndex > 0) {
      const cutSnippetsItem = tree.splice(cutSnippetsIndex, 1)[0];
      tree.unshift(cutSnippetsItem);
    }

    return tree;
  } catch (error) {
    console.error('Error building sidebar tree:', error);
    return [];
  }
}

// Simple snippet text file parser for main process
function parseSnippetTextFile(content) {
  try {
    const parts = content.split('---\n');

    if (parts.length < 2) {
      return {
        text: content.trim(),
        tags: [],
        created: Date.now()
      };
    }

    const headerText = parts[0].trim();
    const bodyText = parts.slice(1).join('---\n').trim();

    const metadata = {};
    const headerLines = headerText.split('\n');

    for (const line of headerLines) {
      const colonIndex = line.indexOf(':');
      if (colonIndex > 0) {
        const key = line.substring(0, colonIndex).trim();
        const value = line.substring(colonIndex + 1).trim();

        if (key === 'tags') {
          metadata[key] = value
            ? value
                .split(',')
                .map(tag => tag.trim())
                .filter(Boolean)
            : [];
        } else if (key === 'created') {
          metadata[key] = parseInt(value) || Date.now();
        } else {
          metadata[key] = value;
        }
      }
    }

    return {
      text: bodyText,
      tags: metadata.tags || [],
      created: metadata.created || Date.now(),
      title: metadata.title || ''
    };
  } catch (error) {
    console.error('Error parsing snippet text file:', error);
    return null;
  }
}
