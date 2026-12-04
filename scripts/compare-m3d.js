#!/usr/bin/env node
// Rust port check (M3d): the image metadata panel. Fill the fields, pick a
// sampler and scheduler, lock and unlock, copy, clear, paste (good and junk
// clipboard text), collapse and expand, switch board and back. After each
// step the panel and the toasts; at the end what each app saved (Electron:
// localStorage, Rust: boards/metadata.json), compared as one shape. Then a
// Rust start on Electron's own profile must show Electron's values (the
// one-time import).
//
//   node scripts/compare-m3d.js [dataDir]
//
// Uses the system clipboard (saved first, put back after). Needs the Rust
// app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');
const { boot, dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const { run } = cards;

// Toasts sit over the panel's corner (Electron's late "Tutorial completed!"
// covers the lock button): clear Electron's before each click. They are
// recorded when they appear, so nothing is lost. (Rust's are Dioxus nodes,
// not to be removed behind its back; it has no late toast.)
async function click(a, sel) {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  await cards.click(a, sel);
}
const { readFiles } = require('./compare-m2c');

const ps = cmd =>
  execFileSync('powershell', ['-NoProfile', '-Command', cmd], { encoding: 'utf8' });
const getClip = () => ps('Get-Clipboard -Raw').replace(/\r?\n$/, '').replace(/\r\n/g, '\n');
const setClip = text => {
  const tmp = path.join(require('os').tmpdir(), `pw-clip-${process.pid}.txt`);
  fs.writeFileSync(tmp, text, 'utf8');
  ps(`Set-Clipboard -Value ([IO.File]::ReadAllText('${tmp}'))`);
  fs.unlinkSync(tmp);
};

const META_KEEP = [...KEEP, 'data-style', 'disabled', 'selected'];
const noCss = n => {
  if (!n || typeof n !== 'object') return n;
  const { style, ...rest } = n;
  if (rest.children) rest.children = rest.children.map(noCss);
  return rest;
};
// As compare-m3c: each element's own inline longhands, computed.
const CANON_STYLES = `document.querySelectorAll('.metadata-panel [style], .metadata-panel[style]').forEach(el => {
  const cs = getComputedStyle(el), names = [];
  for (let i = 0; i < el.style.length; i++) names.push(el.style.item(i));
  el.setAttribute('data-style', [...new Set(names)].sort().map(n => n + ': ' + cs.getPropertyValue(n)).join('; '));
})`;

// disabled="" (Electron's el.disabled = true) and disabled="true"
// (Dioxus) are the same attribute.
const sameDisabled = n => {
  if (!n || typeof n !== 'object') return n;
  if ('disabled' in n) n.disabled = 'present';
  if (n.children) n.children.forEach(sameDisabled);
  return n;
};

const IDS = ['checkpoint', 'cfg', 'seed', 'steps', 'sampler', 'scheduler', 'clipskip', 'size', 'negativePrompt'];

// Set a field the way typing or choosing does: value, then input (and
// change for selects).
const fill = (a, id, value) => a.eval(`(() => {
  const el = document.getElementById(${JSON.stringify(id + 'Input')});
  el.focus();
  el.value = ${JSON.stringify(value)};
  el.dispatchEvent(new Event('input', { bubbles: true }));
  if (el.tagName === 'SELECT') el.dispatchEvent(new Event('change', { bubbles: true }));
})()`);

const switchBoard = (a, index) => a.eval(`(() => {
  const s = document.getElementById('boardSelect');
  // options[0] is the "Select board" placeholder.
  s.value = s.options[${index}].value;
  // Electron switches on the select's click (picking an option clicks
  // it), Rust on change: a real pick fires both.
  s.dispatchEvent(new Event('change', { bubbles: true }));
  s.dispatchEvent(new MouseEvent('click', { bubbles: true }));
  return s.value;
})()`);

const PASTE = 'Steps: 30\nSampler: DPM++ 2M\nCFG Scale: 6\nSeed: 99\nnot a field\nClip Skip: 2';

const STEPS = [
  ['type fields', async a => {
    await fill(a, 'checkpoint', 'realisticVisionV51');
    await fill(a, 'cfg', '7.5');
    await fill(a, 'seed', '42');
    await fill(a, 'size', '512x768');
    await fill(a, 'negativePrompt', 'blurry, low quality');
    await sleep(300);
  }],
  ['choose sampler and scheduler', async a => {
    await fill(a, 'sampler', 'Euler a');
    await fill(a, 'scheduler', 'karras');
    await sleep(300);
  }],
  ['lock', async a => { await click(a, '#lockMetadataBtn'); await sleep(300); }],
  ['clear while locked', async a => { await click(a, '#clearMetadataBtn'); await sleep(300); }],
  ['unlock', async a => { await click(a, '#lockMetadataBtn'); await sleep(300); }],
  ['copy', async a => {
    setClip('(before copy)');
    await click(a, '#copyMetadataBtn');
    await sleep(500);
    a.clip = getClip();
  }],
  ['clear', async a => { await click(a, '#clearMetadataBtn'); await sleep(300); }],
  ['paste', async a => {
    setClip(PASTE);
    await click(a, '#pasteMetadataBtn');
    await sleep(800);
  }],
  ['paste junk', async a => {
    setClip('hello\nworld');
    await click(a, '#pasteMetadataBtn');
    await sleep(800);
  }],
  ['collapse', async a => { await click(a, '#toggleMetadataBtn'); await sleep(300); }],
  ['expand', async a => { await click(a, '#toggleMetadataBtn'); await sleep(300); }],
  ['other board', async a => { await switchBoard(a, 2); await sleep(800); }],
  ['type there', async a => { await fill(a, 'steps', '12'); await sleep(300); }],
  ['back', async a => { await switchBoard(a, 1); await sleep(800); }]
];

async function snap(app) {
  await app.eval(CANON_STYLES);
  return {
    panel: sameDisabled(noCss(await dom(app, '.metadata-panel', META_KEEP))),
    // Live state the DOM attributes don't carry.
    values: await app.eval(`[${JSON.stringify(IDS)}].flat().map(k => {
      const el = document.getElementById(k + 'Input');
      return k + '=' + el.value + (el.disabled ? ' (disabled)' : '');
    })`),
    board: await app.eval(`document.getElementById('currentBoardInfo').textContent.trim()`),
    lockIcon: await app.eval(`document.querySelector('#lockMetadataBtn svg').getAttribute('class').replace('feather feather-', '')`),
    toggleIcon: await app.eval(`document.querySelector('#toggleMetadataBtn svg').getAttribute('class').replace('feather feather-', '')`)
  };
}

// What each app kept, as { boardId: { metadata, locked } }.
const electronSaved = app => app.eval(`(() => {
  const out = {};
  for (const k of Object.keys(localStorage)) {
    let m = k.match(/^promptWaffle_metadata_board_(.+)$/);
    if (m) (out[m[1]] ||= {}).metadata = JSON.parse(localStorage[k]);
    m = k.match(/^promptWaffle_metadata_locked_board_(.+)$/);
    if (m) (out[m[1]] ||= {}).locked = localStorage[k] === 'true';
  }
  return out;
})()`);
const rustSaved = dataDir => {
  const p = path.join(dataDir, 'boards', 'metadata.json');
  return fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, 'utf8')).boards : null;
};
const norm = boards =>
  Object.fromEntries(Object.entries(boards || {}).sort().map(([id, b]) => [id, {
    metadata: Object.fromEntries(IDS.map(k => [k, (b.metadata || {})[k] ?? ''])),
    locked: !!b.locked
  }]));

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const before = readFiles(fixture);
  const clips = { e: [], r: [] };
  let saved = null;
  try { saved = getClip(); } catch { /* empty clipboard */ }
  const out = [];
  let e, r, imported;
  try {
    const opts = which => ({
      steps: STEPS.map(([n, f]) => [n, async a => {
        a.which = which;
        await f(a);
        if (a.clip !== undefined) { (which === 'electron' ? clips.e : clips.r).push(a.clip); delete a.clip; }
      }]),
      files: d => {
        const f = readFiles(d);
        delete f['boards/metadata.json'];
        return f;
      },
      snap: async a => ({ ...(await snap(a)), saved: a.which === 'electron' ? await electronSaved(a) : null })
    });

    e = await run('electron', fixture, opts('electron'));
    e.saved = e.snaps.at(-1).saved;
    // Chromium writes localStorage to disk late; a killed Electron loses
    // it. Close the window so it quits and flushes.
    await e.eval('window.close()').catch(() => {});
    await sleep(3000);
    await e.close();
    r = await run('rust', fixture, opts('rust'));
    await r.close();
    r.saved = rustSaved(path.join(r.userData, 'data', 'prompt-waffle'));

    // Import: Rust on Electron's own profile (its data folder has no
    // metadata.json yet) must start with Electron's values.
    const i = await boot('rust', fixture, { userData: e.userData, keep: true });
    await sleep(2500);
    imported = {
      file: rustSaved(i.dataDir),
      values: await i.eval(`[${JSON.stringify(IDS)}].flat().map(k => k + '=' + document.getElementById(k + 'Input').value)`)
    };
    await i.close();
  } finally {
    removeDir(fixture);
    if (saved) setClip(saved);
  }

  for (let i = 0; i < e.snaps.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    console.log(`[${n}] ${es.board} ${JSON.stringify(es.values)} ${JSON.stringify(es.toasts)}`);
    // Electron's lock and collapse icons never change (updateLockButton and
    // togglePanel look for the <i> that feather already replaced with an
    // <svg>; RUST_PORT_LOG.md). Rust's must show the state.
    out.push(...diff(es.panel, rs.panel, `[${n}] panel`)
      .filter(l => !/#(lock|toggle)MetadataBtn\[0\] > svg/.test(l)));
    const locked = rs.values[0].endsWith('(disabled)');
    if (rs.lockIcon !== (locked ? 'lock' : 'unlock')) out.push(`[${n}] rust lock icon ${rs.lockIcon}, locked ${locked}`);
    const collapsed = rs.panel.class.split(' ').includes('collapsed');
    if (rs.toggleIcon !== (collapsed ? 'chevron-right' : 'chevron-left'))
      out.push(`[${n}] rust toggle icon ${rs.toggleIcon}, collapsed ${collapsed}`);
    if (JSON.stringify(es.values) !== JSON.stringify(rs.values))
      out.push(`[${n}] values:\n    electron: ${JSON.stringify(es.values)}\n    rust:     ${JSON.stringify(rs.values)}`);
    if (es.board !== rs.board) out.push(`[${n}] board ${es.board} vs ${rs.board}`);
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(`[${n}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`);
  }
  console.log(`copied: ${JSON.stringify(clips.e)}`);
  if (JSON.stringify(clips.e) !== JSON.stringify(clips.r))
    out.push(`copied text:\n    electron: ${JSON.stringify(clips.e)}\n    rust:     ${JSON.stringify(clips.r)}`);
  const [es, rs] = [JSON.stringify(norm(e.saved)), JSON.stringify(norm(r.saved))];
  console.log(`saved: ${es}`);
  if (es !== rs) out.push(`saved:\n    electron: ${es}\n    rust:     ${rs}`);
  const is = JSON.stringify(norm(imported.file));
  console.log(`imported: ${is}\n  shows ${JSON.stringify(imported.values)}`);
  if (is !== es) out.push(`import:\n    electron: ${es}\n    imported: ${is}`);
  const want = e.snaps.at(-1).values.map(v => v.replace(' (disabled)', ''));
  if (JSON.stringify(imported.values) !== JSON.stringify(want))
    out.push(`import shows ${JSON.stringify(imported.values)}, want ${JSON.stringify(want)}`);

  // The panel writes no board file. Electron re-saves the board files at
  // startup (RUST_PORT_LOG.md, M2 bugs) and Rust writes nothing at load,
  // so Rust's board files must still be the fixture's.
  const keys = new Set([...Object.keys(before), ...Object.keys(r.files)]);
  for (const k of [...keys].sort())
    if (before[k] !== r.files[k]) out.push(`file ${k}: rust changed it`);
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM3D DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M3D IDENTICAL');
})().catch(err => {
  console.error(err);
  process.exit(1);
});
