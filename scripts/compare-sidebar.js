#!/usr/bin/env node
// Rust port check: boot the Electron app and the Rust app on two copies of the
// same data folder, serialise each one's rendered sidebar, and diff them.
//
//   node scripts/compare-sidebar.js [dataDir]
//
// dataDir defaults to the real %APPDATA%\promptwaffle\data\prompt-waffle; it
// is only copied, never opened in place. Needs the Rust app built first:
//   cargo build --manifest-path rust/Cargo.toml
// Exits 1 on any difference.

const { boot, sidebar, diff, count, DEFAULT_DATA } = require('./lib/pw-cdp');

async function dump(which, data) {
  const app = await boot(which, data);
  try {
    return await sidebar(app);
  } finally {
    await app.close();
  }
}

(async () => {
  const data = process.argv[2] || DEFAULT_DATA;
  const e = await dump('electron', data);
  const r = await dump('rust', data);
  console.log(`electron: ${count(e)} nodes, rust: ${count(r)} nodes`);
  const out = diff(e, r, '#foldersContainer');
  if (out.length) {
    console.error(
      `SIDEBAR DIFFERS (${out.length}${out.length >= 20 ? '+' : ''}):\n  ${out.join('\n  ')}`
    );
    process.exit(1);
  }
  console.log('SIDEBAR IDENTICAL');
})().catch(err => {
  console.error(err.message);
  process.exit(1);
});
