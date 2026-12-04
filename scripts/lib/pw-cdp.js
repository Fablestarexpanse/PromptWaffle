// Shared by the Rust-port parity scripts: boot the Electron app or the Rust
// app on a fresh copy of a data folder and drive its page over CDP.

const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const ROOT = path.join(__dirname, '..', '..');
const RUST_EXE = path.join(
  ROOT,
  'rust',
  'target',
  'debug',
  `promptwaffle${process.platform === 'win32' ? '.exe' : ''}`
);
const DEFAULT_DATA = path.join(
  process.env.APPDATA || '',
  'promptwaffle',
  'data',
  'prompt-waffle'
);
const SETTLE_MS = 6000;
const sleep = ms => new Promise(r => setTimeout(r, ms));

// Runs in the page: the element at SELECTOR -> plain object with what the
// user sees (KEEP: attributes recorded besides inline style).
const SERIALISE = `((SELECTOR, keep) => {
  const walk = el => {
    if (el.nodeType === 3) {
      const t = el.textContent.trim();
      return t ? { text: t } : null;
    }
    if (el.nodeType !== 1) return null;
    const node = { tag: el.tagName.toLowerCase() };
    for (const a of keep) if (el.hasAttribute(a)) node[a] = el.getAttribute(a).trim();
    if (node.tag === 'svg') return node; // icon: name is in its class
    if (el.style && el.style.cssText) node.style = el.style.cssText;
    if (node.tag === 'select') node.value = el.value;
    if (node.tag === 'option' && el.selected) node.selected = true;
    const kids = [...el.childNodes].map(walk).filter(Boolean);
    if (kids.length) node.children = kids;
    return node;
  };
  const root = document.querySelector(SELECTOR);
  return root ? JSON.stringify(walk(root)) : null;
})`;
const SIDEBAR_KEEP = ['class', 'id', 'data-path', 'draggable', 'title'];

/**
 * Start `which` ('electron' | 'rust') on a copy of `data`. Resolves to
 * { eval(expr), dataDir, userData, close() }; eval returns the expression's
 * value (promises awaited). With `opts.userData` it reopens that folder
 * as it is (no copy); with `opts.keep`, close() leaves the folder behind.
 * `opts.env` adds environment variables. With `opts.inspectMain`
 * (Electron only) the result also has main(expr), which evaluates in
 * Electron's main process (to stand in for native dialogs).
 */
async function boot(which, data = DEFAULT_DATA, opts = {}) {
  let exe, args, env;
  if (which === 'electron') {
    exe = require('electron');
    args = ['.', '--remote-debugging-port=0'];
    if (opts.inspectMain) args.unshift('--inspect=0');
    env = {};
  } else {
    if (!fs.existsSync(RUST_EXE))
      throw new Error(`build the Rust app first: ${RUST_EXE}`);
    const p = String(9300 + Math.floor(Math.random() * 600));
    exe = RUST_EXE;
    args = [];
    env = {
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${p}`
    };
    env.PW_CDP_PORT = p;
  }
  const userData =
    opts.userData || fs.mkdtempSync(path.join(os.tmpdir(), `pw-${which}-`));
  const dataDir = path.join(userData, 'data', 'prompt-waffle');
  if (!opts.userData) fs.cpSync(data, dataDir, { recursive: true });
  // A WebView2 profile of its own: one shared with a running copy of the
  // app (the installed PromptWaffle uses the same folder) joins that copy's
  // browser, which has no debugging port.
  if (which === 'rust') env.WEBVIEW2_USER_DATA_FOLDER = path.join(userData, 'webview2');
  const app = spawn(exe, [...args, `--user-data-dir=${userData}`], {
    cwd: ROOT,
    env: { ...process.env, ...env, ...(opts.env || {}) },
    stdio: ['ignore', 'pipe', 'pipe']
  });
  const log = [];
  app.stdout.on('data', d => log.push(String(d)));
  app.stderr.on('data', d => log.push(String(d)));
  let ws;
  let close = async () => {
    if (ws) ws.close();
    app.kill();
    await sleep(1500);
    if (!opts.keep) removeDir(userData);
  };
  try {
    const port = await new Promise((resolve, reject) => {
      if (env.PW_CDP_PORT) return resolve(env.PW_CDP_PORT);
      const timer = setTimeout(
        () => reject(new Error(`${which}: no DevTools port`)),
        60000
      );
      const check = () => {
        const m = log
          .join('')
          .match(/DevTools listening on ws:\/\/[^:]+:(\d+)/);
        if (m) {
          clearTimeout(timer);
          resolve(m[1]);
        }
      };
      app.stdout.on('data', check);
      app.stderr.on('data', check);
      app.on('exit', code =>
        reject(new Error(`${which} exited (${code}):\n${log.join('')}`))
      );
    });
    let page;
    for (
      const start = Date.now();
      !page && Date.now() - start < 60000;
      await sleep(300)
    ) {
      try {
        const targets = await (
          await fetch(`http://127.0.0.1:${port}/json`)
        ).json();
        page = targets.find(t => t.type === 'page');
      } catch {
        // not listening yet
      }
    }
    if (!page) throw new Error(`${which}: no page target`);
    await sleep(SETTLE_MS);
    ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      ws.onopen = resolve;
      ws.onerror = reject;
    });
    let id = 0;
    const pending = new Map();
    ws.onmessage = e => {
      const m = JSON.parse(e.data);
      const p = pending.get(m.id);
      if (!p) return;
      pending.delete(m.id);
      if (p.raw) {
        if (m.error) p.reject(new Error(`${which}: ${JSON.stringify(m.error)}`));
        else p.resolve(m.result);
        return;
      }
      if (m.error || m.result.exceptionDetails)
        p.reject(
          new Error(
            `${which}: ${JSON.stringify(m.error || m.result.exceptionDetails)}`
          )
        );
      else p.resolve(m.result.result.value);
    };
    const evaluate = expression =>
      new Promise((resolve, reject) => {
        pending.set(++id, { resolve, reject });
        ws.send(
          JSON.stringify({
            id,
            method: 'Runtime.evaluate',
            params: { expression, returnByValue: true, awaitPromise: true }
          })
        );
      });
    const send = (method, params = {}) =>
      new Promise((resolve, reject) => {
        pending.set(++id, {
          resolve,
          reject,
          raw: true
        });
        ws.send(JSON.stringify({ id, method, params }));
      });
    let main;
    if (opts.inspectMain) {
      const m = log.join('').match(/Debugger listening on (ws:\/\/\S+)/);
      if (!m) throw new Error(`${which}: no main-process inspector`);
      const mws = new WebSocket(m[1]);
      await new Promise((resolve, reject) => {
        mws.onopen = resolve;
        mws.onerror = reject;
      });
      let mid = 0;
      const mpending = new Map();
      mws.onmessage = e => {
        const r = JSON.parse(e.data);
        const p = mpending.get(r.id);
        if (!p) return;
        mpending.delete(r.id);
        if (r.error || r.result.exceptionDetails)
          p.reject(new Error(`main: ${JSON.stringify(r.error || r.result.exceptionDetails)}`));
        else p.resolve(r.result.result.value);
      };
      main = expression =>
        new Promise((resolve, reject) => {
          mpending.set(++mid, { resolve, reject });
          mws.send(
            JSON.stringify({
              id: mid,
              method: 'Runtime.evaluate',
              params: { expression, returnByValue: true, awaitPromise: true, includeCommandLineAPI: true }
            })
          );
        });
      const closePage = close;
      close = async () => {
        mws.close();
        await closePage();
      };
    }
    return { which, port, pid: app.pid, eval: evaluate, send, main, dataDir, userData, close, log };
  } catch (err) {
    await close();
    throw err;
  }
}

function removeDir(dir) {
  fs.rmSync(dir, {
    recursive: true,
    force: true,
    maxRetries: 5,
    retryDelay: 500
  });
}

/** The element at `selector`, serialised (see SERIALISE). */
async function dom(app, selector, keep = SIDEBAR_KEEP) {
  const s = await app.eval(
    `${SERIALISE}(${JSON.stringify(selector)}, ${JSON.stringify(keep)})`
  );
  if (!s) throw new Error(`${selector} not found`);
  return JSON.parse(s);
}

const sidebar = app => dom(app, '#foldersContainer');

/** PNG of the page at a fixed viewport, so both apps are shot the same size. */
async function screenshot(app, file, width = 1400, height = 900) {
  await app.send('Emulation.setDeviceMetricsOverride', {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false
  });
  await sleep(500);
  const { data } = await app.send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(file, Buffer.from(data, 'base64'));
}

const DIFF_MAX = Number(process.env.PW_DIFF_MAX) || 20;

/** Up to DIFF_MAX (20) differences between two serialised trees, as text lines. */
function diff(a, b, where, out = []) {
  if (out.length >= DIFF_MAX) return out;
  const keys = new Set([...Object.keys(a || {}), ...Object.keys(b || {})]);
  for (const k of keys) {
    if (k === 'children') continue;
    if (JSON.stringify(a?.[k]) !== JSON.stringify(b?.[k])) {
      out.push(
        `${where} ${k}:\n    electron: ${JSON.stringify(a?.[k])}\n    rust:     ${JSON.stringify(b?.[k])}`
      );
    }
  }
  const ac = a?.children || [];
  const bc = b?.children || [];
  for (let i = 0; i < Math.max(ac.length, bc.length); i++) {
    const n = ac[i] || bc[i];
    const tag = n.tag || '#text';
    const id = n.id ? `#${n.id}` : '';
    diff(ac[i], bc[i], `${where} > ${tag}${id}[${i}]`, out);
  }
  return out;
}

const count = n => 1 + (n.children || []).reduce((s, c) => s + count(c), 0);

module.exports = {
  boot,
  sidebar,
  dom,
  screenshot,
  diff,
  count,
  sleep,
  removeDir,
  ROOT,
  DEFAULT_DATA
};
