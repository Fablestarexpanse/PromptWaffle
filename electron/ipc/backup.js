const { app, ipcMain, dialog } = require('electron');

const path = require('path');
const fs = require('fs').promises;

const logger = require('../logger');

const { DATA_DIR, copyDirectory } = require('../data-dir');

// Export/Import handlers
ipcMain.handle('export-data', async () => {
  try {
    const AdmZip = require('adm-zip');
    const zip = new AdmZip();

    const appDir = DATA_DIR;
    const timestamp = new Date().toISOString().split('T')[0].replace(/-/g, '');
    const zipFilename = `PromptWaffle_Backup_${timestamp}.zip`;

    // Add folders to ZIP
    const foldersToExport = ['snippets', 'boards', 'profiles', 'wildcards'];

    for (const folder of foldersToExport) {
      const folderPath = path.join(appDir, folder);
      try {
        await fs.access(folderPath);
        zip.addLocalFolder(folderPath, folder);
        logger.info(`[Export] Added folder: ${folder}`);
      } catch (error) {
        // Folder doesn't exist, skip it
        logger.info(`[Export] Skipping non-existent folder: ${folder}`);
      }
    }

    // Create export manifest
    const manifest = {
      version: '1.0',
      exportDate: new Date().toISOString(),
      appVersion: app.getVersion(),
      folders: foldersToExport.filter(async f => {
        try {
          await fs.access(path.join(appDir, f));
          return true;
        } catch {
          return false;
        }
      })
    };

    zip.addFile(
      'export_manifest.json',
      Buffer.from(JSON.stringify(manifest, null, 2))
    );

    // Show save dialog
    const result = await dialog.showSaveDialog({
      title: 'Export PromptWaffle Data',
      defaultPath: zipFilename,
      filters: [{ name: 'ZIP Archive', extensions: ['zip'] }]
    });

    if (result.canceled) {
      return { success: false, cancelled: true };
    }

    // Write ZIP file
    zip.writeZip(result.filePath);
    logger.info(`[Export] Data exported to: ${result.filePath}`);

    return {
      success: true,
      filePath: result.filePath,
      filename: path.basename(result.filePath)
    };
  } catch (error) {
    logger.error('[Export] Error exporting data:', error);
    return { success: false, error: error.message || 'Failed to export data' };
  }
});

ipcMain.handle('import-data', async () => {
  try {
    const AdmZip = require('adm-zip');

    // Show open dialog
    const result = await dialog.showOpenDialog({
      title: 'Import PromptWaffle Data',
      filters: [{ name: 'ZIP Archive', extensions: ['zip'] }],
      properties: ['openFile']
    });

    if (result.canceled || !result.filePaths || result.filePaths.length === 0) {
      return { success: false, cancelled: true };
    }

    const zipPath = result.filePaths[0];
    const zip = new AdmZip(zipPath);
    const appDir = DATA_DIR;

    // Extract ZIP entries
    const zipEntries = zip.getEntries();

    // Validate manifest if present
    const manifestEntry = zipEntries.find(
      e => e.entryName === 'export_manifest.json'
    );
    if (manifestEntry) {
      try {
        const manifest = JSON.parse(manifestEntry.getData().toString('utf8'));
        logger.info('[Import] Importing backup from:', manifest.exportDate);
      } catch (e) {
        logger.warn('[Import] Could not parse manifest:', e);
      }
    }

    // Backup current data before import
    const backupDir = path.join(appDir, 'backup_before_import_' + Date.now());
    try {
      await fs.mkdir(backupDir, { recursive: true });
      const foldersToBackup = ['snippets', 'boards', 'profiles', 'wildcards'];
      for (const folder of foldersToBackup) {
        const folderPath = path.join(appDir, folder);
        try {
          await fs.access(folderPath);
          // Copy folder recursively
          await copyDirectory(folderPath, path.join(backupDir, folder));
          logger.info(`[Import] Backed up: ${folder}`);
        } catch (e) {
          // Folder doesn't exist, skip
          logger.info(`[Import] Skipping non-existent folder: ${folder}`);
        }
      }
      logger.info(`[Import] Current data backed up to: ${backupDir}`);
    } catch (backupError) {
      logger.warn('[Import] Failed to backup current data:', backupError);
    }

    // Extract ZIP to app directory
    zip.extractAllTo(appDir, true); // Overwrite existing files

    logger.info('[Import] Data imported successfully');

    return {
      success: true,
      backupLocation: backupDir
    };
  } catch (error) {
    logger.error('[Import] Error importing data:', error);
    return { success: false, error: error.message || 'Failed to import data' };
  }
});

ipcMain.handle('open-backup-file-dialog', async () => {
  try {
    const result = await dialog.showOpenDialog({
      title: 'Select Backup ZIP File to Verify',
      filters: [{ name: 'ZIP Archive', extensions: ['zip'] }],
      properties: ['openFile']
    });

    if (result.canceled || !result.filePaths || result.filePaths.length === 0) {
      return { cancelled: true };
    }

    return { cancelled: false, filePath: result.filePaths[0] };
  } catch (error) {
    logger.error('[Main] Error opening backup file dialog:', error);
    return { cancelled: true, error: error.message };
  }
});

ipcMain.handle('verify-backup', async (event, zipPath) => {
  try {
    const AdmZip = require('adm-zip');
    const zip = new AdmZip(zipPath);
    const zipEntries = zip.getEntries();

    const issues = [];
    const warnings = [];
    const summary = {
      snippets: 0,
      boards: 0,
      characters: 0,
      characterImages: 0,
      boardImages: 0,
      profiles: 0,
      wildcards: 0
    };

    // Check for required folders
    const requiredFolders = ['snippets', 'boards'];
    const foundFolders = new Set();

    for (const entry of zipEntries) {
      const entryPath = entry.entryName.split('/');
      if (entryPath.length > 0) {
        foundFolders.add(entryPath[0]);
      }

      // Count files by type
      if (
        entry.entryName.startsWith('snippets/') &&
        entry.entryName.endsWith('.json')
      ) {
        summary.snippets++;
        if (
          entry.entryName.includes('characters/') &&
          !entry.entryName.includes('images/')
        ) {
          summary.characters++;
        }
      }
      if (entry.entryName.startsWith('snippets/characters/images/')) {
        summary.characterImages++;
      }
      if (entry.entryName.startsWith('snippets/boards/images/')) {
        summary.boardImages++;
      }
      if (
        entry.entryName.startsWith('boards/') &&
        entry.entryName.endsWith('.json')
      ) {
        summary.boards++;
      }
      if (
        entry.entryName.startsWith('profiles/') &&
        entry.entryName.endsWith('.json')
      ) {
        summary.profiles++;
      }
      if (
        entry.entryName.startsWith('wildcards/') &&
        entry.entryName.endsWith('.txt')
      ) {
        summary.wildcards++;
      }

      // Validate JSON files
      if (entry.entryName.endsWith('.json') && !entry.isDirectory) {
        try {
          const content = entry.getData().toString('utf8');
          JSON.parse(content);
        } catch (e) {
          issues.push(`Invalid JSON: ${entry.entryName}`);
        }
      }
    }

    // Check for required folders
    for (const folder of requiredFolders) {
      if (!foundFolders.has(folder)) {
        issues.push(`Missing required folder: ${folder}`);
      }
    }

    // Check manifest
    const manifestEntry = zipEntries.find(
      e => e.entryName === 'export_manifest.json'
    );
    if (!manifestEntry) {
      warnings.push('No export manifest found (may be from older version)');
    }

    return {
      valid: issues.length === 0,
      issues,
      warnings,
      summary
    };
  } catch (error) {
    logger.error('[Verify] Error verifying backup:', error);
    return {
      valid: false,
      issues: [`Verification error: ${error.message}`],
      warnings: [],
      summary: {}
    };
  }
});
