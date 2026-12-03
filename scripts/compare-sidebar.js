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

const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const ROOT = path.join(__dirname, '..');
const RUST_EXE = path.join(
  ROOT,
  'rust',
  'target',
  'debug',
  `promptwaffle${process.platform === 'win32' ? '.exe' : ''}`
);
const DATA =
  process.argv[2] ||
  path.join(process.env.APPDATA || '', 'promptwaffle', 'data', 'prompt-waffle');
const SETTLE_MS = 6000;
const sleep = ms => new Promise(r => setTimeout(r, ms));

// Runs in the page: element -> plain object with what the user sees.
const SERIALISE = `(() => {
  const keep = ['class', 'id', 'data-path', 'draggable', 'title'];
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
    const kids = [...el.childNodes].map(walk).filter(Boolean);
    if (kids.length) node.children = kids;
    return node;
  };
  const root = document.querySelector('#foldersContainer');
  return root ? JSON.stringify(walk(root)) : null;
})()`;

async function dump(label, exe, args, env) {
  const userData = fs.mkdtempSync(
    path.join(os.tmpdir(), `pw-compare-${label}-`)
  );
  fs.cpSync(DATA, path.join(userData, 'data', 'prompt-waffle'), {
    recursive: true
  });
  const app = spawn(exe, [...args, `--user-data-dir=${userData}`], {
    cwd: ROOT,
    env: { ...process.env, ...env },
    stdio: ['ignore', 'pipe', 'pipe']
  });
  const log = [];
  app.stdout.on('data', d => log.push(String(d)));
  app.stderr.on('data', d => log.push(String(d)));
  try {
    const port = await new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => reject(new Error(`${label}: no DevTools port`)),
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
      if (env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS) {
        clearTimeout(timer);
        resolve(env.PW_CDP_PORT);
      }
      app.on('exit', code =>
        reject(new Error(`${label} exited (${code}):\n${log.join('')}`))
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
    if (!page) throw new Error(`${label}: no page target`);
    await sleep(SETTLE_MS);
    const ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      ws.onopen = resolve;
      ws.onerror = reject;
    });
    const result = await new Promise(resolve => {
      ws.onmessage = e => {
        const m = JSON.parse(e.data);
        if (m.id === 1) resolve(m.result.result.value);
      };
      ws.send(
        JSON.stringify({
          id: 1,
          method: 'Runtime.evaluate',
          params: { expression: SERIALISE, returnByValue: true }
        })
      );
    });
    ws.close();
    if (!result) throw new Error(`${label}: #foldersContainer not found`);
    return JSON.parse(result);
  } finally {
    app.kill();
    await sleep(1500);
    fs.rmSync(userData, {
      recursive: true,
      force: true,
      maxRetries: 5,
      retryDelay: 500
    });
  }
}

function diff(a, b, where, out) {
  if (out.length >= 20) return;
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
    const tag = (ac[i] || bc[i]).tag || '#text';
    const id = (ac[i] || bc[i]).id ? `#${(ac[i] || bc[i]).id}` : '';
    diff(ac[i], bc[i], `${where} > ${tag}${id}[${i}]`, out);
  }
}

(async () => {
  if (!fs.existsSync(RUST_EXE))
    throw new Error(`build the Rust app first: ${RUST_EXE}`);
  const electron = require('electron');
  const port = String(9300 + Math.floor(Math.random() * 600));
  const e = await dump(
    'electron',
    electron,
    ['.', '--remote-debugging-port=0'],
    {}
  );
  const r = await dump('rust', RUST_EXE, [], {
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    PW_CDP_PORT: port
  });
  const count = n => 1 + (n.children || []).reduce((s, c) => s + count(c), 0);
  console.log(`electron: ${count(e)} nodes, rust: ${count(r)} nodes`);
  const out = [];
  diff(e, r, '#foldersContainer', out);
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
