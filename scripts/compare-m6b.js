#!/usr/bin/env node
// Rust port check (M6b): Check for Updates and self-update, over the same
// release feed electron-updater reads.
//
// A local server plays GitHub: `<repo>/releases/latest` (JSON tag_name, what
// the Rust app reads), `<repo>/releases/download/<tag>/latest.yml` and the
// installer it names (what both read; Electron's updater is pointed there
// over its main-process inspector with forceDevUpdateConfig, since it is
// not packaged). The installer is rust/target/debug/examples/fake_installer
// (cargo build --example fake_installer), which logs its arguments.
// LOCALAPPDATA is a temp folder, so downloads stay out of the real one.
//
// Steps, both apps: check with an older release, with a release that has no
// latest.yml, with the server failing, with a newer release (Update
// Available box), Skip; a newer release with a wrong sha512 (download
// fails); a newer release downloaded to "Update Ready"; Install Later; then
// a normal close, which runs the installer silently (`--updated /S`). A
// second run per app: download, Install & Restart (`--updated`, the app
// quits). Rust only: the startup check shows a newer release by itself.
//
// node scripts/compare-m6b.js [dataDir]
//
// Needs the Rust app and the fake installer built first. Exits 1 on any
// difference.

const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const crypto = require('crypto');
const { execFileSync } = require('child_process');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const m5 = require('./compare-m5');

const ROOT = path.join(__dirname, '..');
const INSTALLER = path.join(ROOT, 'rust', 'target', 'debug', 'examples', 'fake_installer.exe');
if (!fs.existsSync(INSTALLER)) throw new Error('cargo build --example fake_installer first');
const BYTES = fs.readFileSync(INSTALLER);
const SHA = crypto.createHash('sha512').update(BYTES).digest('base64');
const TAG = 'v-test';
const NAME = 'PromptWaffle-Setup-9.0.0.exe';

// What the server answers: 'older', 'noyml', 'down', 'newer', 'badsha'.
let state = 'older';
const yml = (version, sha) =>
  `version: ${version}\nfiles:\n  - url: ${NAME}\n    sha512: ${sha}\n    size: ${BYTES.length}\npath: ${NAME}\nsha512: ${sha}\nreleaseDate: '2026-12-03T10:00:00.000Z'\n`;
const server = http.createServer((req, res) => {
  const url = req.url.split('?')[0];
  if (state === 'down') {
    res.writeHead(503);
    return res.end('down');
  }
  if (url === '/o/r/releases/latest') {
    res.writeHead(200, { 'content-type': 'application/json' });
    return res.end(JSON.stringify({ tag_name: TAG }));
  }
  if (url === `/o/r/releases/download/${TAG}/latest.yml` && state !== 'noyml') {
    res.writeHead(200, { 'content-type': 'text/yaml' });
    const version = state === 'older' ? '0.0.1' : '9.0.0';
    return res.end(yml(version, state === 'badsha' ? 'AAAA' + SHA.slice(4) : SHA));
  }
  if (url === `/o/r/releases/download/${TAG}/${NAME}`) {
    res.writeHead(200, { 'content-type': 'application/octet-stream', 'content-length': BYTES.length });
    return res.end(BYTES);
  }
  res.writeHead(404);
  res.end('not found');
});

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'pw-m6b-'));
const LOG = which => path.join(tmp, `${which}-installer.log`);
const installs = which => (fs.existsSync(LOG(which)) ? fs.readFileSync(LOG(which), 'utf8').trim().split('\n').filter(Boolean).map(JSON.parse) : []);

let BASE;
const electronUpdater = () => `(() => {
  const fs = require('fs');
  const { autoUpdater } = require('electron-updater');
  const cfg = ${JSON.stringify(path.join(tmp, 'dev-app-update.yml'))};
  fs.writeFileSync(cfg, 'provider: generic\\nurl: ${BASE}/o/r/releases/download/${TAG}/\\nupdaterCacheDirName: pw-test-updater\\n');
  autoUpdater.updateConfigPath = cfg;
  autoUpdater.forceDevUpdateConfig = true;
  // Its GitHub API fallback (used when the updater fails) would reach the
  // real GitHub. Answer as GitHub does now (1.5.1, not newer), or fail
  // with the rest of the server.
  const http = require('http');
  const { ipcMain } = require('electron');
  ipcMain.removeHandler('fetchLatestRelease');
  ipcMain.handle('fetchLatestRelease', () => new Promise((resolve, reject) => {
    http.get('${BASE}/o/r/releases/latest', res => {
      if (res.statusCode !== 200) return reject(new Error('GitHub API responded with status: ' + res.statusCode));
      res.resume();
      resolve({ version: '1.5.1', name: '1.5.1', body: '', html_url: '${BASE}', published_at: '2025-12-24T05:36:22Z', prerelease: false });
    }).on('error', reject);
  }));
  return true;
})()`;

// Visible update boxes, icons reduced to a marker (Electron's never get
// drawn: feather.replace is not called on them).
const boxes = async a => {
  const ids = await a.eval(`[...document.querySelectorAll('[id^=autoUpdate].modal')]
    .filter(m => getComputedStyle(m).display !== 'none').map(m => m.id)`);
  const out = {};
  for (const id of ids) {
    const icons = n => {
      if (!n || typeof n !== 'object') return n;
      if (n.tag === 'svg' || n.tag === 'i') return { icon: true };
      const c = { ...n };
      if (c.children) c.children = c.children.map(icons);
      // Inline handlers (Electron's close buttons; blocked by its CSP).
      delete c.onclick;
      return c;
    };
    out[id] = icons(await dom(a, `#${id}`, [...KEEP, 'disabled']));
  }
  return out;
};

const button = a => a.eval(`(() => { const b = document.getElementById('checkForUpdatesBtn'); return { cls: b.className, disabled: b.disabled }; })()`);

async function waitFor(a, expr, ms = 20000) {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(300)) if (await a.eval(expr)) return true;
  return false;
}

// Electron's known differences, evened out where they happen (logged in
// RUST_PORT_LOG.md): Update Available stays open under the download box,
// and the download box stays open under Update Ready.
const hideElectron = (a, id) =>
  a.which === 'electron' && a.eval(`(() => { const m = document.getElementById('${id}'); if (m) m.style.display = 'none'; })()`);

const check = async a => {
  await m5.click(a, '#checkForUpdatesBtn');
  await sleep(2500);
};
const download = async a => {
  await m5.click(a, '#autoUpdateDownloadBtn');
  await hideElectron(a, 'autoUpdateModal');
};

const STEPS = [
  ['older release', async a => { state = 'older'; await check(a); }],
  ['no latest.yml', async a => { state = 'noyml'; await check(a); }],
  ['server failing', async a => { state = 'down'; await check(a); }],
  ['newer release', async a => { state = 'newer'; await check(a); }],
  ['skip', a => m5.click(a, '#autoUpdateSkipBtn')],
  ['wrong sha512', async a => {
    state = 'badsha';
    await check(a);
    await download(a);
    await sleep(3000);
  }],
  ['newer, downloaded', async a => {
    state = 'newer';
    await check(a);
    await download(a);
    if (!(await waitFor(a, `getComputedStyle(document.getElementById('autoUpdateInstallModal') || document.body).display === 'flex'`)))
      throw new Error(`${a.which}: no Update Ready`);
    await hideElectron(a, 'autoUpdateDownloadModal');
  }],
  ['install later', a => m5.click(a, '#autoUpdateLaterBtn')]
];

// Second run: up to Update Ready; Install & Restart is clicked after the
// run's snapshots (the app quits).
const INSTALL_STEPS = [['newer, downloaded', STEPS[6][1]]];

// A close the app sees (WM_CLOSE), not a kill.
function closeWindow(pid) {
  try {
    execFileSync('taskkill', ['/PID', String(pid)], { stdio: 'ignore' });
  } catch {
    // already gone
  }
}
const alive = pid => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

function opts(which) {
  const env = { LOCALAPPDATA: path.join(tmp, `${which}-localappdata`), PW_FAKE_INSTALLER_LOG: LOG(which) };
  fs.mkdirSync(env.LOCALAPPDATA, { recursive: true });
  if (which === 'rust') env.PW_UPDATE_BASE = `${BASE}/o/r`;
  return which === 'electron' ? { inspectMain: true, env } : { env };
}

// Run steps; snapshot toasts, boxes and the button. `end` runs after.
const trace = m => process.env.M6B_DEBUG && console.error(`[m6b ${new Date().toISOString().slice(11, 19)}] ${m}`);

async function go(which, fixture, steps, end) {
  let pid;
  trace(`${which}: boot`);
  const r = await cards.run(which, fixture, {
    steps: steps.map(([n, f]) => [n, async a => { trace(`${which}: ${n}`); await f(a); trace(`${which}: ${n} done`); }]),
    boot: opts(which),
    setup: async a => {
      pid = a.pid;
      if (a.which === 'electron') await a.main(electronUpdater());
    },
    snap: async a => (alive(a.pid) ? { boxes: await boxes(a).catch(() => 'gone'), button: await button(a).catch(() => 'gone') } : { boxes: 'gone' }),
    files: () => null
  }).catch(e => {
    throw e;
  });
  await end?.(pid, r.app);
  await Promise.race([r.close(), sleep(5000)]);
  return r;
}

// Electron's toasts, evened out: the button also says "You are running the
// latest version!" whatever the check found, the updater's own events add
// "Update error: …" next to the button's message, and error texts are its
// own. Rust shows one toast per outcome.
function toastsE(name, t) {
  let out = t.filter(x => !x.startsWith('Update error:'));
  if (name !== 'older release' && name !== 'no latest.yml') out = out.filter(x => x !== 'You are running the latest version!');
  out = [...new Set(out)];
  return out;
}
const mask = t => t.map(x => x.replace(/^(Update check failed|Download failed): .*/, '$1: <message>'));

(async () => {
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  BASE = `http://127.0.0.1:${server.address().port}`;
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const out = [];
  try {
    const runs = {};
    for (const which of ['electron', 'rust']) {
      state = 'older';
      runs[which] = await go(which, fixture, STEPS, async pid => {
        closeWindow(pid);
        for (let i = 0; i < 30 && alive(pid); i++) await sleep(300);
        await sleep(2000);
      });
      runs[which].onQuit = installs(which);
      fs.rmSync(LOG(which), { force: true });
      state = 'older';
      runs[which].install = await go(which, fixture, INSTALL_STEPS, async (pid, app) => {
        // The app quits during the click: its CDP calls may never answer.
        await Promise.race([m5.click(app, '#autoUpdateInstallBtn').catch(() => {}), sleep(5000)]);
        for (let i = 0; i < 30 && alive(pid); i++) await sleep(300);
        runs[which].exited = !alive(pid);
      });
      await sleep(1500);
      runs[which].installNow = installs(which);
    }
    const { electron: e, rust: r } = runs;
    for (let i = 0; i < STEPS.length; i++) {
      const name = STEPS[i][0];
      const [es, rs] = [e.snaps[i], r.snaps[i]];
      const parts = {
        toasts: [mask(toastsE(name, es.toasts)), mask(rs.toasts)],
        boxes: [es.boxes, rs.boxes],
        button: [es.button, rs.button]
      };
      for (const [part, [a, b]] of Object.entries(parts)) {
        const d = diff({ v: a }, { v: b }, part);
        if (d.length) {
          out.push(`${name} / ${part}: DIFFERS`);
          out.push(...d.map(x => `  ${x}`));
        }
      }
      out.push(`${name}: done`);
    }
    const same = (label, a, b) => out.push(`${label}: ${JSON.stringify(a) === JSON.stringify(b) ? 'same' : 'DIFFERS'} (electron ${JSON.stringify(a)}, rust ${JSON.stringify(b)})`);
    same('installer run on close after Install Later', e.onQuit, r.onQuit);
    same('Update Ready box (second run)', e.install.snaps[0].boxes, r.install.snaps[0].boxes);
    same('installer run by Install & Restart', e.installNow, r.installNow);
    out.push(`rust quit for the install: ${r.exited ? 'yes' : 'NO'}`);
    if (JSON.stringify(r.onQuit) !== '[["--updated","/S"]]') out.push(`rust Install Later: WRONG ${JSON.stringify(r.onQuit)}`);
    if (JSON.stringify(r.installNow) !== '[["--updated","--force-run"]]') out.push(`rust Install & Restart: WRONG ${JSON.stringify(r.installNow)}`);

    // Rust only: the startup check finds a newer release by itself.
    state = 'newer';
    const s = await go('rust', fixture, [['startup', async a => {
      const shown = await waitFor(a, `!!document.getElementById('autoUpdateModal')`, 10000);
      out.push(`rust startup check shows a newer release: ${shown ? 'yes' : 'MISSING'}`);
    }]]);
    if (s.snaps[0].toasts.length) out.push(`rust startup check toasts: UNEXPECTED ${JSON.stringify(s.snaps[0].toasts)}`);
  } finally {
    server.close();
    removeDir(fixture);
    removeDir(tmp);
  }
  console.log(out.join('\n'));
  const bad = out.some(l => /DIFFER|MISSING|WRONG|UNEXPECTED|: NO/.test(l));
  console.log(bad ? 'M6B DIFFERENT' : 'M6B IDENTICAL');
  process.exit(bad ? 1 : 0);
})().catch(err => {
  console.error(err);
  server.close();
  process.exit(1);
});
