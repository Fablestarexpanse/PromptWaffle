#!/usr/bin/env node
// Rust port check (M2c1): compiled prompt buttons and board management,
// driven with real mouse and key input in Electron and the Rust app on
// copies of the compare-board fixture. After each step: the main content,
// the sidebar, any open modal and the toasts; at the end every board and
// snippet file both apps wrote, and the ComfyUI prompt file.
//
//   node scripts/compare-m2c.js [dataDir]
//
// Export to Markdown is left out: it needs a native save dialog, and
// Electron's write always fails (see docs/RUST_PORT_LOG.md).
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const { click, run } = require('./compare-cards');

async function type(app, sel, text) {
  await click(app, sel);
  await app.send('Input.insertText', { text });
  await sleep(300);
}

// Ids and names carrying Date.now() differ between runs. Electron's
// createSnippet also puts its new tree entry at "snippets/<name>" until the
// next refresh (RUST_PORT_LOG.md); Rust uses the real tree path. And, as
// in compare-actions, a toggled folder chevron keeps both icon classes in
// Electron (feather.replace on an <svg>); Rust does not copy that.
const mask = v =>
  JSON.parse(
    JSON.stringify(v)
      .replace(/feather feather-chevron-[a-z]+(?: feather-chevron-[a-z]+)? collapse-icon/g, 'collapse-icon')
      .replace(/snippets\/(snippet_\d{13})/g, '$1')
      .replace(/snippet-snippets-(snippet_\d{13})/g, 'snippet-$1')
      .replace(/\d{13}/g, '<ms>')
      .replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z/g, '<iso>')
  );

const MODALS = ['#snippetModal', '#boardModal', '#confirmationModal', '#colorPickerModal'];
async function snap(app) {
  const modal = {};
  for (const m of MODALS) {
    const shown = await app.eval(
      `(() => { const e = document.querySelector('${m}'); return !!e && e.getClientRects().length > 0; })()`
    );
    if (shown) modal[m] = await dom(app, m, KEEP);
  }
  return { sidebar: await dom(app, '#foldersContainer'), modal };
}

const STEPS = [
  ['compiled colours off', a => click(a, '#toggleColorBtn')],
  ['compiled colours on', a => click(a, '#toggleColorBtn')],
  ['copy (toast only)', a => click(a, '#copyCompiledBtn')],
  ['send to ComfyUI (toast only)', a => click(a, '#sendToComfyUIBtn')],
  ['open save as snippet', a => click(a, '#saveCompiledBtn')],
  ['save compiled snippet', a => click(a, '#createSnippetConfirmBtn')],
  // Electron stores that card's path as "snippets/..." and drops it as an
  // orphan at its next refresh; Rust keeps it (RUST_PORT_LOG.md). Remove
  // it here so the later steps compare like for like.
  ['remove the new card', a => click(a, '.prompt-board [id^="card-1"] .card-actions button:nth-child(3)')],
  ['open background picker', a => click(a, '#backgroundColorBtn')],
  ['background: Ivory', async a => {
    await click(a, '.preset-color[data-color="#FFF8E7"]');
    await click(a, '#colorPickerApply');
  }],
  ['open new board', a => click(a, '#newBoardBtn')],
  ['create board', async a => {
    await type(a, '#boardNameInput', 'Parity Board');
    await type(a, '#boardTagsInput', 'p, q');
    await click(a, '#createBoardConfirmBtn');
  }],
  ['switch to new board', a => click(a, '.board-item[data-path*="parity_board"]')],
  ['switch back', async a => {
    // Open the Fixture folder if it is collapsed (the sidebar snapshots
    // still show whether the apps agree on that).
    const sel = '.board-item[data-path*="fixture_board"]';
    if (!(await a.eval(`!!document.querySelector('${sel}')?.getClientRects().length`)))
      await click(a, '.folder[data-path="Fixture"] .folder-header-left');
    await click(a, sel);
  }],
  ['clear with a locked card (refused)', a => click(a, '#clearBoardBtn')],
  ['unlock card-b', async a => {
    await click(a, '#card-b .card-content', null, 'right');
    await click(a, '#cardContextMenu .context-menu-item', 'Unlock');
  }],
  ['open clear board', a => click(a, '#clearBoardBtn')],
  ['clear board', async a => {
    await click(a, '#confirmationConfirm');
    // Electron redraws the sidebar on a debounced timer, sometimes late.
    await sleep(1000);
  }]
];
// Steps that change only toasts, or open a modal over an unchanged board.
const NO_MAIN_CHANGE = /\(refused\)|\(toast only\)|^open /;

function readFiles(dataDir) {
  const out = {};
  const walk = rel => {
    const p = path.join(dataDir, rel);
    if (!fs.existsSync(p)) return;
    if (fs.statSync(p).isDirectory()) {
      for (const n of fs.readdirSync(p)) walk(path.join(rel, n));
    } else if (/\.(json|txt)$/.test(rel)) {
      out[mask(rel.replace(/\\/g, '/'))] = mask(
        fs
          .readFileSync(p, 'utf8')
          .replace(/"timestamp": \d+/, '"timestamp": "<t>"')
          .replace(/"tutorial": \{[^}]*\}/, '"tutorial": "<masked>"')
      );
    }
  };
  for (const d of ['boards', 'snippets', 'comfyui']) walk(d);
  return out;
}

module.exports = { STEPS, snap, readFiles };
if (require.main !== module) return;

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const opts = { steps: STEPS, files: readFiles, snap };
  const out = [];
  let e, r;
  try {
    e = await run('electron', fixture, opts);
    await e.close();
    r = await run('rust', fixture, opts);
    await r.close();
  } finally {
    removeDir(fixture);
  }
  for (const [who, x] of [['electron', e], ['rust', r]])
    x.snaps.forEach((s, i) => {
      const before = i ? x.snaps[i - 1] : { main: x.start, sidebar: null };
      const changed =
        JSON.stringify(before.main) !== JSON.stringify(s.main) ||
        (i > 0 && JSON.stringify(before.sidebar) !== JSON.stringify(s.sidebar));
      if (!changed && !NO_MAIN_CHANGE.test(s.name))
        out.push(`[${s.name}] ${who}: nothing changed`);
    });
  for (let i = 0; i < STEPS.length; i++) {
    const [es, rs] = [mask(e.snaps[i]), mask(r.snaps[i])];
    for (const k of ['main', 'sidebar']) out.push(...diff(es[k], rs[k], `[${es.name}] ${k}`));
    const mk = new Set([...Object.keys(es.modal), ...Object.keys(rs.modal)]);
    for (const m of mk) out.push(...diff(es.modal[m], rs.modal[m], `[${es.name}] ${m}`));
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(
        `[${es.name}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`
      );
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
      const i = a.findIndex((l, n) => l !== b[n]);
      out.push(`file ${k} first differs at line ${i + 1}:\n    electron: ${a[i]}\n    rust:     ${b[i]}`);
    }
  removeDir(e.userData);
  removeDir(r.userData);
  console.log(`${STEPS.length} steps; ${keys.size} files; toasts: ${JSON.stringify(r.snaps.flatMap(s => s.toasts))}`);
  if (out.length) {
    console.error(`M2C DIFFERS (${out.length}):\n  ${out.join('\n  ')}`);
    process.exit(1);
  }
  console.log('M2C IDENTICAL');
})().catch(err => {
  console.error(err.message);
  process.exit(1);
});
