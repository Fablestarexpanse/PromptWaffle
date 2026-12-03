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
const { click, mouse, run } = require('./compare-cards');

// HTML drag and drop as the browser fires it (as compare-actions does),
// dropped at (dx, dy) from the target's top-left corner.
const dnd = (app, src, dst, dx = 0, dy = 0) =>
  app.eval(`(async () => {
    const pick = s => s.startsWith('!') ? document.querySelector(s.slice(1)).parentElement : document.querySelector(s);
    const src = pick(${JSON.stringify(src)}), dst = pick(${JSON.stringify(dst)});
    if (!src || !dst) throw new Error('dnd: missing ' + (src ? ${JSON.stringify(dst)} : ${JSON.stringify(src)}));
    // The board's scale(1.02) highlight eases in and out; mid-transition
    // the rect depends on whether a frame was painted. Without transitions
    // both apps measure the same, fully scaled board.
    if (!document.getElementById('__notrans')) {
      const st = document.createElement('style');
      st.id = '__notrans';
      st.textContent = '* { transition: none !important; }';
      document.head.appendChild(st);
    }
    const r = dst.getBoundingClientRect();
    const opts = { bubbles: true, cancelable: true, dataTransfer: new DataTransfer(),
      clientX: r.left + ${dx}, clientY: r.top + ${dy} };
    const fire = (el, type) => el.dispatchEvent(new DragEvent(type, opts));
    const pause = ms => new Promise(f => setTimeout(f, ms));
    fire(src, 'dragstart'); await pause(50);
    // Hover long enough for the board's scale(1.02) transition to finish.
    fire(dst, 'dragenter'); fire(dst, 'dragover'); await pause(300);
    fire(dst, 'drop'); fire(src, 'dragend'); await pause(600);
    return true;
  })()`);

// Select `text` inside `sel` with the mouse: press before its first
// character, drag to after its last, release.
async function select(app, sel, text) {
  const r = await app.eval(`(() => {
    // The page can be scrolled 1 px differently in the two apps (their
    // heights differ by 1 px after the compiled prompt buttons were
    // scrolled into view); pageY would differ with it.
    window.scrollTo(0, 0);
    const el = document.querySelector(${JSON.stringify(sel)});
    const node = el.firstChild, i = node.textContent.indexOf(${JSON.stringify(text)});
    const range = document.createRange();
    range.setStart(node, i); range.setEnd(node, i + 1);
    const a = range.getBoundingClientRect();
    range.setStart(node, i + ${text.length} - 1); range.setEnd(node, i + ${text.length});
    const b = range.getBoundingClientRect();
    // From the card's top (a whole number of px in both apps), on the
    // first text line.
    const y = Math.round(el.closest('.board-card').getBoundingClientRect().top) + 50;
    // Just inside the first character, just past the last.
    return { x0: Math.round(a.left + 1), y0: y, x1: Math.round(b.right + 1), y1: y };
  })()`);
  await mouse(app, 'mouseMoved', { x: r.x0, y: r.y0 });
  await mouse(app, 'mousePressed', { x: r.x0, y: r.y0 });
  for (let i = 1; i <= 4; i++)
    await mouse(app, 'mouseMoved', { x: r.x0 + ((r.x1 - r.x0) * i) / 4, y: r.y0 + ((r.y1 - r.y0) * i) / 4 });
  await mouse(app, 'mouseReleased', { x: r.x1, y: r.y1 });
  await sleep(600);
}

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
      .replace(/(snippets\/)?(Cut Snippets(\/|\\\\))?(snippet_\d{13})/g, (m, p, cut, sep, f) => (cut ? 'Cut Snippets/' : '') + f)
      .replace(/snippet-snippets-((Cut Snippets-)?snippet_\d{13})/g, 'snippet-$1')
      .replace(/\d{13}/g, '<ms>')
      .replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z/g, '<iso>')
      // Board item hover shading: Electron loses it whenever its sidebar
      // redraws under a still mouse, so it depends on timing.
      .replace(/background: rgba\((46, 204, 113|243, 156, 18), 0\.[123]\)/g, 'background: rgba($1, <a>)')
      // Split card ids end in Math.random() digits.
      .replace(/card_<ms>_[a-z0-9]*/g, 'card_<ms>_<r>')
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
  return {
    sidebar: await dom(app, '#foldersContainer'),
    toolbar: await dom(app, '#textSelectionToolbar', [...KEEP, 'style']),
    modal
  };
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
  ['drop a snippet on the board', a =>
    dnd(a, '.snippet-item[data-path*="plain.json"]', '#promptBoard', 333, 222)],
  ['drop a board on the board', a =>
    dnd(a, '.board-item[data-path*="parity_board"]', '#promptBoard', 50, 50)],
  ['drop the fixture board back', a =>
    dnd(a, '.board-item[data-path*="fixture_board"]', '#promptBoard', 50, 50)],
  ['select text in card-a', a => select(a, '#card-a .card-content', 'castle on a hill')],
  ['split it', async a => {
    // Electron picks the new card's colour with Math.random(); pinned to
    // 0 it takes the first palette colour unlike the card's, as Rust does.
    await a.eval('Math.random = () => 0');
    await click(a, '#splitTextBtn');
  }],
  ['trash the default board (refused)', a =>
    dnd(a, '.board-item[data-path*="default_board"]', '!#deleteDropZone', 5, 5)],
  ['trash Parity Board', a =>
    dnd(a, '.board-item[data-path*="parity_board"]', '!#deleteDropZone', 5, 5)],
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

function dropOption(node, text) {
  if (!node || !node.children) return;
  node.children = node.children.filter(
    c => !(c && c.tag === 'option' && c.children?.[0]?.text === text)
  );
  node.children.forEach(c => dropOption(c, text));
}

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
  // Electron redraws the sidebar on a 100 ms debounce, sometimes late.
  const settled = STEPS.map(([n, f]) => [n, async a => { await f(a); await sleep(500); }]);
  const opts = { steps: settled, files: readFiles, snap };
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
      const before = i ? x.snaps[i - 1] : { main: x.start };
      const changed =
        JSON.stringify(before.main) !== JSON.stringify(s.main) ||
        (i > 0 &&
          ['sidebar', 'toolbar'].some(k => JSON.stringify(before[k]) !== JSON.stringify(s[k])));
      if (!changed && !NO_MAIN_CHANGE.test(s.name))
        out.push(`[${s.name}] ${who}: nothing changed`);
    });
  for (let i = 0; i < STEPS.length; i++) {
    const [es, rs] = [mask(e.snaps[i]), mask(r.snaps[i])];
    // Electron never refills #boardSelect after a board Trash-drop, so the
    // deleted board stays listed (RUST_PORT_LOG.md); Rust drops it.
    if (i > STEPS.findIndex(([n]) => n === 'trash Parity Board') - 1) dropOption(es.main, 'Parity Board');
    for (const k of ['main', 'sidebar', 'toolbar']) out.push(...diff(es[k], rs[k], `[${es.name}] ${k}`));
    const mk = new Set([...Object.keys(es.modal), ...Object.keys(rs.modal)]);
    for (const m of mk) out.push(...diff(es.modal[m], rs.modal[m], `[${es.name}] ${m}`));
    // Electron's toasts render their text as HTML ("<Board>" vanishes);
    // Rust shows it as text (RUST_PORT_LOG.md). Compare without tags.
    const plain = t => JSON.stringify(t.map(m => m.replace(/<[^>]*>/g, '').trim()));
    if (plain(es.toasts) !== plain(rs.toasts))
      out.push(
        `[${es.name}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`
      );
  }
  const keys = new Set([...Object.keys(e.files), ...Object.keys(r.files)]);
  for (const k of [...keys].sort())
    if (e.files[k] !== r.files[k]) {
      // Electron's board Trash-drop removes boards/<path>, so the board
      // file stays (RUST_PORT_LOG.md); Rust deletes it.
      if (/^snippets\/parity_board_<ms>\.json$/.test(k) && r.files[k] === undefined) continue;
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
