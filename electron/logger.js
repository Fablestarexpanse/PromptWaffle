const electronLog = require('electron-log');

// Production logging setup
const isDev = process.argv.includes('--dev');

// Configure electron-log for production
if (!isDev) {
  electronLog.transports.file.level = 'info';
  electronLog.transports.console.level = false; // Disable console in production
}

// Create logger helper - use console in dev, electron-log in production
const logger = isDev
  ? {
      log: console.log,
      error: console.error,
      warn: console.warn,
      info: console.info,
      debug: console.debug
    }
  : electronLog;

module.exports = logger;
