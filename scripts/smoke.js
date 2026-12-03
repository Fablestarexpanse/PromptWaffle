#!/usr/bin/env node
// Smoke test: boot the real Electron app against a throwaway profile, read the
// renderer over the Chrome DevTools Protocol, and fail on any startup error.
//
//   npm run smoke
//
// It never touches your real data: Electron gets a fresh --user-data-dir in the
// OS temp folder, so the app seeds its bundled defaults there and writes only
// there. Needs Node 22+ (global fetch and WebSocket).

const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const electronPath = require('electron'); // from plain Node this is the binary's path

const ROOT = path.join(__dirname, '..');
const TIMEOUT_MS = 60000;
const SETTLE_MS = 5000; // let async startup (data load, sidebar render) finish
const WRITE_TEST = 'snippets/smoke_write_test.json';

const sleep = ms => new Promise(r => setTimeout(r, ms));

async function main() {
  const userDataDir = fs.mkdtempSync(
    path.join(os.tmpdir(), 'promptwaffle-smoke-')
  );
  // SMOKE_APP=<path to a packaged executable> tests a build instead of the source.
  const packaged = process.env.SMOKE_APP;
  const app = spawn(
    packaged || electronPath,
    [
      ...(packaged ? [] : ['.']),
      '--remote-debugging-port=0',
      `--user-data-dir=${userDataDir}`
    ],
    { cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe'] }
  );
  const mainLog = [];
  app.stdout.on('data', d => mainLog.push(String(d)));

  const failures = [];
  try {
    const browserWsUrl = await new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => reject(new Error('Electron did not open a DevTools port')),
        TIMEOUT_MS
      );
      app.stderr.on('data', d => {
        const text = String(d);
        mainLog.push(text);
        const m = text.match(/DevTools listening on (ws:\/\/\S+)/);
        if (m) {
          clearTimeout(timer);
          resolve(m[1]);
        }
      });
      app.on('exit', code =>
        reject(new Error(`Electron exited early (code ${code})`))
      );
    });
    const httpBase = browserWsUrl.replace(/^ws:\/\/([^/]+)\/.*$/, 'http://$1');

    let page;
    for (
      const start = Date.now();
      !page && Date.now() - start < TIMEOUT_MS;
      await sleep(250)
    ) {
      const targets = await (await fetch(`${httpBase}/json`)).json();
      page = targets.find(
        t => t.type === 'page' && t.url.endsWith('/src/index.html')
      );
    }
    if (!page) throw new Error('index.html never opened');

    const cdp = await connect(page.webSocketDebuggerUrl);
    const errors = [];
    cdp.on('Runtime.exceptionThrown', p =>
      errors.push(
        `exception: ${(p.exceptionDetails.exception?.description || p.exceptionDetails.text).split('\n')[0]}`
      )
    );
    cdp.on('Runtime.consoleAPICalled', p => {
      if (p.type === 'error')
        errors.push(
          `console.error: ${p.args.map(a => a.value ?? a.description).join(' ')}`
        );
    });
    cdp.on('Log.entryAdded', p => {
      if (p.entry.level === 'error')
        errors.push(`log: ${p.entry.text} ${p.entry.url || ''}`.trim());
    });
    await cdp.send('Runtime.enable');
    await cdp.send('Log.enable');
    await cdp.send('Page.enable');
    // Reload so errors thrown during startup are captured too.
    await cdp.send('Page.reload', { ignoreCache: true });
    await sleep(SETTLE_MS);

    const state = await cdp.eval(`({
      electronAPI: typeof window.electronAPI === 'object',
      feather: typeof feather !== 'undefined',
      notyf: typeof Notyf !== 'undefined',
      exifReader: typeof ExifReader !== 'undefined',
      featherIcons: document.querySelectorAll('svg.feather').length,
      boardOptions: document.querySelectorAll('#boardSelect option, .board-selector option').length,
      sidebarItems: document.querySelectorAll('.snippet-item, .folder-item, .board-element, [data-path]').length
    })`);
    const written = await cdp.eval(
      `window.electronAPI.writeFile(${JSON.stringify(WRITE_TEST)}, '{"smoke":true}')`
    );
    cdp.close();

    const check = (ok, msg) => {
      if (!ok) failures.push(msg);
    };
    for (const e of errors) failures.push(e);
    check(
      state.electronAPI,
      'window.electronAPI missing (preload did not run)'
    );
    check(
      state.feather && state.featherIcons > 0,
      'feather icons did not load or render'
    );
    check(state.notyf, 'Notyf did not load');
    check(state.exifReader, 'ExifReader did not load');
    check(state.boardOptions > 0, 'board selector is empty');
    check(state.sidebarItems > 0, 'sidebar rendered no items');
    const dataDir = path.join(userDataDir, 'data', 'prompt-waffle');
    for (const folder of ['snippets', 'boards', 'profiles', 'wildcards']) {
      check(
        fs.existsSync(path.join(dataDir, folder)),
        `first run did not seed ${folder}/`
      );
    }
    check(
      written && fs.existsSync(path.join(dataDir, WRITE_TEST)),
      'writeFile did not land in the user data folder'
    );
    check(
      !fs.existsSync(path.join(ROOT, WRITE_TEST)),
      'writeFile wrote into the app folder'
    );
    const missingDir = mainLog.join('').match(/Error reading directory: .*/);
    check(!missingDir, `main process: ${missingDir && missingDir[0]}`);

    console.log('state', JSON.stringify(state));
  } catch (error) {
    failures.push(error.message);
  } finally {
    app.kill();
    await sleep(1000);
    fs.rmSync(userDataDir, {
      recursive: true,
      force: true,
      maxRetries: 5,
      retryDelay: 500
    });
  }

  if (failures.length) {
    console.error(
      `SMOKE FAILED (${failures.length}):\n  ${failures.join('\n  ')}`
    );
    if (process.env.SMOKE_VERBOSE)
      console.error('--- main process output ---\n' + mainLog.join(''));
    process.exit(1);
  }
  console.log('SMOKE OK');
}

// Minimal CDP client over Node's global WebSocket.
async function connect(url) {
  const ws = new WebSocket(url);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });
  let nextId = 0;
  const pending = new Map();
  const listeners = new Map();
  ws.onmessage = event => {
    const msg = JSON.parse(event.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      msg.error ? reject(new Error(msg.error.message)) : resolve(msg.result);
    } else if (listeners.has(msg.method)) {
      listeners.get(msg.method)(msg.params);
    }
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++nextId;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  return {
    send,
    on: (method, fn) => listeners.set(method, fn),
    close: () => ws.close(),
    async eval(expression) {
      const r = await send('Runtime.evaluate', {
        expression,
        awaitPromise: true,
        returnByValue: true
      });
      if (r.exceptionDetails)
        throw new Error(
          `eval failed: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text}`
        );
      return r.result.value;
    }
  };
}

main();
