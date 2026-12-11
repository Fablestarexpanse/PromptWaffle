#!/usr/bin/env node
// Build the Rust app's Windows installer with electron-builder's own NSIS
// template (--prepackaged), so it matches the Electron 1.x installer: same
// appId (com.promptwaffle.app), install folder, uninstaller, shortcuts and
// artifact name, and a latest.yml the 1.x (Electron) updater reads. The Rust
// app has no updater since 2.1.0. Installing it over 1.x replaces 1.x in
// place; user data in
// %APPDATA%\promptwaffle stays.
//
// node scripts/build-rust-installer.js
//
// Output: dist-rust\PromptWaffle-Setup-<version>.exe and latest.yml (also
// for a pre-release version). A 1.x install finds the release through
// GitHub's /releases/latest and offers it when latest.yml is among the
// release's files: leave latest.yml out of the release to stop that. That
// address skips releases marked pre-release: mark an alpha or beta as
// pre-release on GitHub, or 1.x installs will update to it.

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const ROOT = path.join(__dirname, '..');
const RUST = path.join(ROOT, 'rust');
const OUT = path.join(ROOT, 'dist-rust');
const STAGE = path.join(OUT, 'win-unpacked');
const SEED = ['boards', 'snippets', 'profiles', 'wildcards'];

const version = fs
  .readFileSync(path.join(RUST, 'Cargo.toml'), 'utf8')
  .match(/\[workspace\.package\][^[]*?version\s*=\s*"([^"]+)"/)[1];

console.log(`PromptWaffle ${version}: cargo build --release`);
execFileSync('cargo', ['build', '--release', '-p', 'promptwaffle'], { cwd: RUST, stdio: 'inherit' });

fs.rmSync(OUT, { recursive: true, force: true });
fs.mkdirSync(path.join(STAGE, 'resources'), { recursive: true });
// electron-builder's NSIS script starts and closes "<productName>.exe".
fs.copyFileSync(path.join(RUST, 'target', 'release', 'promptwaffle.exe'), path.join(STAGE, 'PromptWaffle.exe'));
// The first-run seed data (see bundled_dir in rust/app/src/main.rs).
// boards/app-state.json is the builder's own UI state (git ignores it): shipped,
// it marks the tour as seen and restores their open board for every new user.
for (const folder of SEED)
  fs.cpSync(path.join(ROOT, folder), path.join(STAGE, 'resources', folder), {
    recursive: true,
    filter: (source) => path.basename(source) !== 'app-state.json',
  });

console.log('electron-builder --prepackaged (NSIS)');
execFileSync(
  process.execPath,
  [
    path.join(ROOT, 'node_modules', 'electron-builder', 'cli.js'),
    '--win',
    'nsis',
    '--x64',
    '--prepackaged',
    STAGE,
    '--publish',
    'never',
    `-c.directories.output=${OUT}`,
    `-c.extraMetadata.version=${version}`,
    // electron-builder asks for an Electron version even with
    // --prepackaged, and no Electron is installed since 2.0.0. Nothing of
    // Electron goes into the installer; any version satisfies the check.
    '-c.electronVersion=33.2.1'
  ],
  { cwd: ROOT, stdio: 'inherit' }
);

for (const f of fs.readdirSync(OUT)) if (/\.(exe|yml|blockmap)$/.test(f)) console.log(`  ${path.join(OUT, f)}`);
