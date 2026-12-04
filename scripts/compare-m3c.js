#!/usr/bin/env node
// Rust port check (M3c): live preview. The fixture's app-state names a
// watched folder holding one picture, so both apps start watching it (as
// after a restart; the folder dialog itself cannot be driven). Then: a
// newer picture lands in the folder, hover the live thumbnail, open it full
// size and close it, click it (floating viewer window), stop watching.
// After each step the live thumbnail, the Monitor button, the in-page
// viewer, the floating window and the toasts; at the end the board files.
//
//   node scripts/compare-m3c.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const os = require('os');
const path = require('path');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const { click, mouse, run } = require('./compare-cards');
const { readFiles } = require('./compare-m2c');
const { png } = require('./compare-m3');

const LIVE_KEEP = [...KEEP, 'data-style', 'alt'];
// dom() always records cssText; data-style (below) replaces it here.
const noCss = n => {
  if (!n || typeof n !== 'object') return n;
  const { style, ...rest } = n;
  if (rest.children) rest.children = rest.children.map(noCss);
  return rest;
};

function resetFolder(dir) {
  removeDir(dir);
  fs.mkdirSync(dir, { recursive: true });
  const first = path.join(dir, 'first.png');
  fs.writeFileSync(first, png([231, 76, 60]));
  const t = new Date(Date.now() - 60000);
  fs.utimesSync(first, t, t);
  fs.writeFileSync(path.join(dir, 'notes.txt'), 'not a picture');
}

// Evaluate in another page of the same app (the floating window).
async function inTarget(app, titlePart, expression) {
  const targets = await (await fetch(`http://127.0.0.1:${app.port}/json`)).json();
  const t = targets.find(x => x.type === 'page' && x.title.includes(titlePart));
  if (!t) return null;
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  const out = await new Promise(res => {
    ws.onmessage = e => res(JSON.parse(e.data).result?.result?.value);
    ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, returnByValue: true } }));
  });
  ws.close();
  return out;
}

async function centre(app, sel, dx = 0, dy = 0) {
  return app.eval(`(() => {
    const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect();
    return { x: r.left + r.width / 2 + ${dx}, y: r.top + r.height / 2 + ${dy} };
  })()`);
}

const stepsFor = folder => [
  ['new picture', async () => {
    fs.writeFileSync(path.join(folder, 'second.png'), png([52, 152, 219]));
    await sleep(4000); // both check every 3 s
  }],
  ['hover the live thumbnail', async a => {
    await mouse(a, 'mouseMoved', await centre(a, '.live-preview-thumb', -20, 20));
    await sleep(400);
  }],
  ['view full size', async a => {
    await mouse(a, 'mouseMoved', await centre(a, '.live-preview-thumb button[title="View full size"]'));
    await sleep(300);
    await click(a, '.live-preview-thumb button[title="View full size"]');
    // Once the overlay covers the thumbnail, when each app sees the mouse
    // leave it is timing; move well away so both settle unhovered.
    await mouse(a, 'mouseMoved', { x: 5, y: 995 });
    await sleep(800);
  }],
  ['close it', a => click(a, '.image-viewer-header button[title="Close"]')],
  ['click the thumbnail', async a => {
    const p = await centre(a, '.live-preview-thumb', -20, 20);
    await mouse(a, 'mouseMoved', p);
    await mouse(a, 'mousePressed', p);
    await mouse(a, 'mouseReleased', p);
    await sleep(2500);
  }],
  ['stop watching', async a => {
    await click(a, '#setFolderBtn');
    await sleep(1500);
  }]
];

// Inline styles compared by meaning: Electron sets them property by
// property, Dioxus partly as properties, partly in another order, and
// "border: none" reads back differently depending on how it was set. Each
// element's own longhands, sorted, with their computed values.
const CANON_STYLES = `document.querySelectorAll('#livePreviewContainer [style], #livePreviewContainer[style], #setFolderBtn[style], .image-viewer-overlay [style]').forEach(el => {
  const cs = getComputedStyle(el), names = [];
  for (let i = 0; i < el.style.length; i++) names.push(el.style.item(i));
  el.setAttribute('data-style', [...new Set(names)].sort().map(n => n + ': ' + cs.getPropertyValue(n)).join('; '));
})`;

async function snap(app) {
  const has = sel => app.eval(`!!document.querySelector('${sel}')`);
  await app.eval(CANON_STYLES);
  return {
    live: noCss(await dom(app, '#livePreviewContainer', LIVE_KEEP)),
    button: noCss(await dom(app, '#setFolderBtn', LIVE_KEEP)),
    viewer: (await has('.image-viewer-overlay')) ? noCss(await dom(app, '.image-viewer-overlay', LIVE_KEEP)) : null,
    // How each picture slot actually rendered.
    pictures: await app.eval(`[...document.querySelectorAll('#livePreviewContainer img, .image-viewer-overlay img')]
      .map(i => i.alt + ': ' + (i.naturalWidth > 0 ? 'loaded' : 'broken'))`),
    targets: (await (await fetch(`http://127.0.0.1:${app.port}/json`)).json()).map(t => `${t.type}:${t.title}`),
    window: await inTarget(app, 'Image Viewer', `({
      title: document.getElementById('imageTitle')?.textContent,
      body: document.getElementById('imageContainer')?.innerText.trim(),
      loaded: !!document.querySelector('#imageContainer img')?.naturalWidth,
      info: document.getElementById('imageInfo')?.textContent
    })`)
  };
}

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const folder = path.join(os.tmpdir(), `pw-live-${process.pid}`);
  // As the folder dialog returns it: native separators.
  const statePath = path.join(fixture, 'boards', 'app-state.json');
  const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
  state.settings.monitoredFolder = folder;
  fs.writeFileSync(statePath, JSON.stringify(state, null, 2));
  const out = [];
  let e, r;
  try {
    const opts = which => ({
      steps: stepsFor(folder).map(([n, f]) => [n, a => f(Object.assign(a, { which }))]),
      files: readFiles,
      snap
    });
    resetFolder(folder);
    e = await run('electron', fixture, opts('electron'));
    await e.close();
    resetFolder(folder);
    r = await run('rust', fixture, opts('rust'));
    await r.close();
  } finally {
    removeDir(fixture);
    removeDir(folder);
  }
  const mask = v => JSON.parse(JSON.stringify(v).replace(new RegExp(folder.replace(/\\/g, '/').replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'g'), '<folder>'));
  for (let i = 0; i < e.snaps.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    console.log(`[${n}]`);
    for (const [who, x] of [['electron', es], ['rust', rs]])
      console.log(`  ${who}: ${JSON.stringify(x.pictures)} window ${JSON.stringify(x.window)} ${JSON.stringify(x.targets)}`);
    for (const k of ['live', 'button', 'viewer']) out.push(...diff(mask(es[k]), mask(rs[k]), `[${n}] ${k}`));
    // Electron's floating window never opens from the thumbnail (its
    // .controls-overlay covers the thumbnail and clicks inside it are
    // ignored) and never loads a picture when opened (RUST_PORT_LOG.md).
    // Rust's must show the newest picture while the folder is watched.
    if (es.window) out.push(`[${n}] electron opened its window: update this script`);
    const wantWindow = n === 'click the thumbnail';
    if (wantWindow !== !!rs.window) out.push(`[${n}] rust window ${rs.window ? 'open' : 'missing'}`);
    if (rs.window) {
      const w = rs.window;
      const wantPath = `Path: ${folder.split(path.sep).join('/')}/second.png`;
      const info = w.info || '';
      const infoOk = /^Size: 0[.]\d\d KB [|] Modified: .+ [|] /.test(info) && info.endsWith(` | ${wantPath}`);
      if (w.title !== 'second.png' || !w.loaded || !infoOk)
        out.push(`[${n}] rust window shows ${JSON.stringify(w)}`);
    }
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(`[${n}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`);
  }
  const keys = new Set([...Object.keys(e.files), ...Object.keys(r.files)]);
  for (const k of [...keys].sort())
    if (e.files[k] !== r.files[k]) {
      if (e.files[k] === undefined || r.files[k] === undefined) {
        out.push(`file ${k} only in ${e.files[k] === undefined ? 'rust' : 'electron'}`);
        continue;
      }
      const a = e.files[k].split('\n');
      const b = r.files[k].split('\n');
      const j = a.findIndex((l, x) => l !== b[x]);
      out.push(`file ${k} first differs at line ${j + 1}:\n    electron: ${a[j]}\n    rust:     ${b[j]}`);
    }
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM3C DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M3C IDENTICAL');
})().catch(err => {
  console.error(err);
  process.exit(1);
});
