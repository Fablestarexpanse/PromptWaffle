#!/usr/bin/env node
// Rust port check (M2b): card actions with real mouse input. Boots Electron
// and the Rust app on copies of the compare-board fixture (with a board
// file, no orphan card), sends both the same CDP mouse events (move,
// resize, lock, unlock from the menu, remove, colour from the picker's
// preset, wheel and reset, card colours toggle), and compares the board
// after every step, the toasts, and the board files both apps saved.
//
//   node scripts/compare-cards.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const {
  boot,
  dom,
  diff,
  sleep,
  removeDir,
  DEFAULT_DATA
} = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');

const TOASTS = `(() => {
  window.__toasts = [];
  new MutationObserver(ms => {
    for (const m of ms) for (const n of m.addedNodes) {
      if (n.nodeType !== 1) continue;
      for (const t of [n, ...n.querySelectorAll('.notyf__message')])
        if (t.classList && t.classList.contains('notyf__message')) __toasts.push(t.textContent.trim());
    }
  }).observe(document.body, { childList: true, subtree: true });
})()`;

// Centre of the first element matching `sel` (optionally whose text is
// `text`), plus (dx, dy), scrolled into view first; null if none is shown.
const point = (sel, text = null, dx = 0, dy = 0, edge = 'center') => `(() => {
  const el = [...document.querySelectorAll(${JSON.stringify(sel)})]
    .find(e => e.getClientRects().length > 0 && (${JSON.stringify(text)} === null || e.textContent.trim() === ${JSON.stringify(text)}));
  if (!el) return null;
  el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  const r = el.getBoundingClientRect();
  const x = ${JSON.stringify(edge)} === 'right' ? r.right - 8 : r.left + r.width / 2;
  return { x: x + ${dx}, y: r.top + r.height / 2 + ${dy} };
})()`;

async function mouse(app, type, { x, y }, button = 'left') {
  await app.send('Input.dispatchMouseEvent', {
    type,
    x,
    y,
    button,
    buttons: type === 'mouseReleased' ? 0 : button === 'left' ? 1 : 2,
    clickCount: type === 'mouseMoved' ? 0 : 1
  });
}

async function at(app, sel, text, dx, dy, edge) {
  const p = await app.eval(point(sel, text, dx, dy, edge));
  if (!p) throw new Error(`${app.which}: not shown: ${sel} ${text || ""}`);
  return p;
}

async function click(app, sel, text = null, button = 'left', dx = 0, dy = 0) {
  const p = await at(app, sel, text, dx, dy);
  await mouse(app, 'mouseMoved', p);
  await mouse(app, 'mousePressed', p, button);
  await mouse(app, 'mouseReleased', p, button);
  await sleep(600);
}

/** Press at `sel` (right edge for headers, past the tags), move by steps, release. */
async function drag(app, sel, dx, dy, edge = 'center') {
  const p = await at(app, sel, null, 0, 0, edge);
  await mouse(app, 'mouseMoved', p);
  await mouse(app, 'mousePressed', p);
  await sleep(150);
  for (let i = 1; i <= 4; i++) {
    await mouse(app, 'mouseMoved', {
      x: p.x + (dx * i) / 4,
      y: p.y + (dy * i) / 4
    });
    await sleep(120);
  }
  // Electron applies moves in requestAnimationFrame and cancels the pending
  // frame on mouseup: release only after the last frame has run.
  await sleep(300);
  await mouse(app, 'mouseReleased', { x: p.x + dx, y: p.y + dy });
  await sleep(700);
}

const STEPS = [
  ['card colours off', a => click(a, '#toggleSnippetColorsBtn')],
  ['move card-a', a => drag(a, '#card-a .card-header', 60, 45, 'right')],
  ['resize card-f', a => drag(a, '#card-f .resize-handle', 80, 50)],
  ['click resize card-e (minimums)', a => drag(a, '#card-e .resize-handle', 0, 0)],
  ['lock card-a', a => click(a, '#card-a .card-actions button:nth-child(2)')],
  ['move locked card-a (no-op)', a => drag(a, '#card-a .card-header', 40, 40, 'right')],
  ['remove locked card-a (refused)', a => click(a, '#card-a .card-actions button:nth-child(3)')],
  ['menu: unlock card-b', async a => {
    await click(a, '#card-b .card-content', null, 'right');
    await click(a, '#cardContextMenu .context-menu-item', 'Unlock');
  }],
  ['remove card-d', a => click(a, '#card-d .card-actions button:nth-child(3)')],
  ['card colours on', a => click(a, '#toggleSnippetColorsBtn')],
  ['colour card-c: Ivory', async a => {
    await click(a, '#card-c .card-actions button:nth-child(1)');
    await click(a, '.preset-color[data-color="#FFF8E7"]');
    await click(a, '#colorPickerApply');
  }],
  ['colour card-f: wheel', async a => {
    await click(a, '#card-f .card-actions button:nth-child(1)');
    const w = await at(a, '#colorWheel');
    // (200, 60) from the wheel's top-left corner; the wheel is 240 px.
    await click(a, '#colorWheel', null, 'left', 80, -60);
    void w;
    await click(a, '#colorPickerApply');
  }],
  ['menu: colour card-e reset', async a => {
    await click(a, '#card-e .card-content', null, 'right');
    await click(a, '#cardContextMenu .context-menu-item', 'Change Color');
    await click(a, '#colorPickerReset');
    await click(a, '#colorPickerApply');
  }],
  ['colour locked card-a (refused)', a => click(a, '#card-a .card-actions button:nth-child(1)')]
];

const BOARD_FILES = [
  'boards/boards.json',
  'boards/app-state.json',
  'snippets/Fixture/fixture_board.json',
  'snippets/Start Here/default_board.json',
  'snippets/boards/test_me_1767059575198.json'
];

function readFiles(dataDir) {
  const out = {};
  for (const rel of BOARD_FILES) {
    const p = path.join(dataDir, rel);
    if (!fs.existsSync(p)) continue;
    out[rel] = fs
      .readFileSync(p, 'utf8')
      .replace(/"timestamp": \d+/, '"timestamp": "<t>"')
      // Electron's tutorial state follows its own first-run tour.
      .replace(/"tutorial": \{[^}]*\}/, '"tutorial": "<masked>"');
  }
  return out;
}

// Skip the tutorial and wait out Electron's loading screen. Electron's
// loading screen fades out over 0.5 s and blocks clicks until then; in a
// covered window the fade can stall. Once it is marked hidden, end the
// fade.
async function ready(app) {
  await app.eval(`[...document.querySelectorAll('button')]
    .find(b => b.textContent.trim() === 'Skip Tutorial')?.click()`);
  await sleep(1500);
  for (let i = 0; i < 50; i++) {
    const done = await app.eval(`(() => {
      const l = document.getElementById('loadingScreen');
      if (!l) return true;
      if (!l.classList.contains('hidden')) return false;
      l.style.transition = 'none';
      return getComputedStyle(l).visibility === 'hidden';
    })()`);
    if (done) break;
    await sleep(200);
  }
}

async function run(which, fixture, { steps = STEPS, files = readFiles, snap = async () => ({}), boot: bootOpts = {}, setup = async () => {} } = {}) {
  const app = await boot(which, fixture, { keep: true, ...bootOpts });
  try {
    await app.send('Emulation.setDeviceMetricsOverride', {
      // Wide enough that no card sits under the metadata panel.
      width: 1800,
      height: 1000,
      deviceScaleFactor: 1,
      mobile: false
    });
    await ready(app);
    await app.eval(TOASTS);
    await setup(app);
    const start = await dom(app, 'main.main-content', KEEP);
    const snaps = [];
    for (const [name, step] of steps) {
      await app.eval('window.__toasts.length = 0');
      await step(app);
      snaps.push({
        name,
        main: await dom(app, 'main.main-content', KEEP),
        toasts: await app.eval('window.__toasts.slice()'),
        ...(await snap(app))
      });
    }
    await sleep(3000); // Electron's autosave fires 2 s after a change
    return { start, snaps, files: files(app.dataDir), userData: app.userData, eval: app.eval, close: app.close, app };
  } catch (e) {
    await app.close();
    throw e;
  }
}

module.exports = { TOASTS, mouse, at, click, drag, readFiles, ready, run };
if (require.main !== module) return;

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, {
    file: true,
    orphan: false
  });
  const out = [];
  let e, r;
  try {
    e = await run('electron', fixture);
    await e.close();
    r = await run('rust', fixture);
    await r.close();
  } finally {
    removeDir(fixture);
  }
  // A step that both apps silently skipped would also compare equal, so
  // every step must change the board, except the refused ones.
  const REFUSED = /\(no-op\)|\(refused\)/;
  for (const [who, run] of [['electron', e], ['rust', r]])
    run.snaps.forEach((s, i) => {
      const before = i ? run.snaps[i - 1].main : run.start;
      const changed = JSON.stringify(before) !== JSON.stringify(s.main);
      if (changed === REFUSED.test(s.name))
        out.push(`[${s.name}] ${who}: board ${changed ? 'changed' : 'did not change'}`);
    });
  for (let i = 0; i < STEPS.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const d = diff(es.main, rs.main, `[${es.name}] main`);
    out.push(...d);
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(
        `[${es.name}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`
      );
  }
  const keys = new Set([...Object.keys(e.files), ...Object.keys(r.files)]);
  for (const k of keys)
    if (e.files[k] !== r.files[k]) {
      const a = (e.files[k] || '').split('\n');
      const b = (r.files[k] || '').split('\n');
      const i = a.findIndex((l, n) => l !== b[n]);
      out.push(
        `file ${k} first differs at line ${i + 1}:\n    electron: ${a[i]}\n    rust:     ${b[i]}`
      );
    }
  removeDir(e.userData);
  removeDir(r.userData);
  const toasts = r.snaps.flatMap(s => s.toasts);
  console.log(
    `${STEPS.length} steps; ${keys.size} files; toasts: ${JSON.stringify(toasts)}`
  );
  if (out.length) {
    console.error(`CARDS DIFFER (${out.length}):\n  ${out.join('\n  ')}`);
    process.exit(1);
  }
  console.log('CARDS IDENTICAL');
})().catch(err => {
  console.error(err.message);
  process.exit(1);
});
