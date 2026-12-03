const { app } = require('electron');
const path = require('path');
const fs = require('fs').promises;
const fsSync = require('fs');
const logger = require('./logger');

// The app's own folder (main.js, preload.js, src/, bundled data).
const APP_ROOT = path.join(__dirname, '..');

// User data (snippets, boards, profiles, wildcards, comfyui, exports) lives in
// <userData>/data/prompt-waffle, never in the app folder: that folder is
// read-only inside a packaged app.asar, and in a source checkout it is the git
// working tree. An earlier build already stored data at this exact path, so
// existing installs keep their data.
const DATA_DIR = path.join(app.getPath('userData'), 'data', 'prompt-waffle');
const SEED_FOLDERS = ['snippets', 'boards', 'profiles', 'wildcards'];

// First run: copy each bundled folder into DATA_DIR if it is not there yet.
// Existing user data is never overwritten. Run from source, the "bundled"
// folders are the checkout's, so data saved by older versions comes along.
async function seedDataDir() {
  await fs.mkdir(DATA_DIR, { recursive: true });
  for (const folder of SEED_FOLDERS) {
    const dest = path.join(DATA_DIR, folder);
    if (fsSync.existsSync(dest)) continue;
    const src = path.join(APP_ROOT, folder);
    if (fsSync.existsSync(src)) {
      await copyDirectory(src, dest);
      logger.info(`[Main] Seeded ${folder}/ into ${DATA_DIR}`);
    } else {
      await fs.mkdir(dest, { recursive: true });
    }
  }
  // Read on every start; packaged builds drop the .gitkeep that holds it in git.
  await fs.mkdir(path.join(DATA_DIR, 'snippets', 'characters'), {
    recursive: true
  });
}

// Helper function to copy directory recursively
async function copyDirectory(src, dest) {
  try {
    await fs.mkdir(dest, { recursive: true });
    const entries = await fs.readdir(src, { withFileTypes: true });

    for (const entry of entries) {
      const srcPath = path.join(src, entry.name);
      const destPath = path.join(dest, entry.name);

      if (entry.isDirectory()) {
        await copyDirectory(srcPath, destPath);
      } else {
        await fs.copyFile(srcPath, destPath);
      }
    }
  } catch (error) {
    logger.error(`[Main] Error copying directory ${src} to ${dest}:`, error);
    throw error;
  }
}

module.exports = { APP_ROOT, DATA_DIR, seedDataDir, copyDirectory };
