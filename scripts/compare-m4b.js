#!/usr/bin/env node
// Rust port check (M4b): what Wildcard Studio writes. Save Snippet (no
// name, then a rolled prompt into a sub-folder), Create Profile (its two
// refusals, then one), and "Create Wildcard Studio Profile" from a
// snippet's right-click menu and from its click menu (an empty snippet).
// After each step the modal, its field values, the focused field and the
// toasts; after the save the sidebar; at the end the snippet and profile
// files both apps wrote (times masked).
//
//   node scripts/compare-m4b.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const { readFiles } = cards; // the board files only
const m4 = require('./compare-m4');

const LONG =
  'cinematic\tportrait   of a weathered sailor, golden hour light, shallow depth of field, film grain, 35mm, muted teal and orange';

async function click(a, sel) {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  await cards.click(a, sel);
  await cards.mouse(a, 'mouseMoved', { x: 5, y: 995 });
  await sleep(300);
}
async function at(a, expr) {
  const p = await a.eval(`(() => {
    const el = ${expr};
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    return { x: r.left + Math.min(20, r.width / 2), y: r.top + r.height / 2 };
  })()`);
  return p;
}
async function press(a, expr, button = 'left') {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  const p = await at(a, expr);
  await cards.mouse(a, 'mouseMoved', p);
  await cards.mouse(a, 'mousePressed', p, button);
  await cards.mouse(a, 'mouseReleased', p, button);
  await sleep(500);
}
const snippetEl = text =>
  `[...document.querySelectorAll('.snippet-item')].find(s => s.querySelector('.snippet-text')?.textContent.trim().startsWith(${JSON.stringify(text)}))`;
const menuItem = (sel, label) =>
  `[...document.querySelectorAll('${sel}')].find(i => i.textContent.trim() === ${JSON.stringify(label)})`;
async function openFolder(a, name) {
  await a.eval(`(() => {
    const f = [...document.querySelectorAll('.folder')].find(f => f.querySelector('.folder-header-left span')?.textContent.trim() === ${JSON.stringify(name)});
    if (f && f.classList.contains('collapsed')) f.querySelector('.folder-header-left').click();
  })()`);
  await sleep(500);
}

const STEPS = [
  ['open', async a => { await click(a, '#promptKitBtn'); await sleep(800); }],
  ['save without a name', a => click(a, '#promptKitSaveBtn')],
  ['roll two lists', async a => {
    await m4.header(a, 'zz_fixed');
    await m4.control(a, 'zz_fixed', 'Pose', 'dice-button');
    await m4.control(a, 'zz_fixed', 'Mood', 'dice-button');
    await m4.setSection(a, 'zz_fixed', 'Mood', 'top');
  }],
  ['name, tags, folder', async a => {
    await m4.setValue(a, '#promptKitSnippetName', 'Parity Save! ✓');
    await m4.setValue(a, '#promptKitSnippetTags', ' a, b, ');
    await m4.setValue(a, '#promptKitSnippetFolder', 'Fixture\\Deep', 'change');
  }],
  ['save', async a => { await click(a, '#promptKitSaveBtn'); await sleep(1000); }],
  ['reopen', async a => { await click(a, '#openWildcardStudioBtn'); await sleep(800); }],
  ['create profile without a name', a => click(a, '#createProfileBtn')],
  ['create profile without prompts', async a => {
    await m4.setValue(a, '#newProfileName', ' Film Look! ');
    await click(a, '#createProfileBtn');
  }],
  ['create profile', async a => {
    await m4.setValue(a, '#newProfilePositive', 'grain, , warm tones ');
    await click(a, '#createProfileBtn');
    await sleep(500);
  }],
  ['cancel', a => click(a, '#promptKitCancelBtn')],
  ['profile from a snippet (right-click)', async a => {
    await openFolder(a, 'Fixture');
    await press(a, snippetEl('cinematic'), 'right');
    await press(a, menuItem('.context-menu-item', 'Create Wildcard Studio Profile'));
    await sleep(800);
  }],
  ['cancel again', a => click(a, '#promptKitCancelBtn')],
  ['profile from an empty snippet (click menu)', async a => {
    await press(a, `[...document.querySelectorAll('.snippet-item')].find(s => s.getAttribute('title')?.includes('empty') || s.querySelector('.snippet-tags')?.textContent.includes('empty'))`);
    await press(a, menuItem('.quick-action-item', 'Create Wildcard Studio Profile'));
    await sleep(800);
  }]
];

async function snap(app) {
  const s = await m4.snap(app);
  s.focus = await app.eval(`document.activeElement?.id || document.activeElement?.tagName`);
  if (s.open)
    s.fields = await app.eval(`${JSON.stringify([...m4.FIELDS])}.map(id => id + '=' + document.getElementById(id).value)`);
  return s;
}

// Snippet and profile files, times masked.
function written(dataDir) {
  const out = {};
  const mask = t => t
    .replace(/_\d{13}\.json/g, '_<ms>.json')
    .replace(/"(snippet|profile)_\d{13}"/g, '"$1_<ms>"')
    .replace(/"(created|modified)": \d+/g, '"$1": "<ms>"');
  const walk = (d, rel) => {
    if (!fs.existsSync(d)) return;
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const r = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) walk(path.join(d, e.name), r);
      else if (/\.json$/.test(e.name)) out[mask(r)] = mask(fs.readFileSync(path.join(d, e.name), 'utf8'));
    }
  };
  walk(path.join(dataDir, 'snippets'), 'snippets');
  walk(path.join(dataDir, 'profiles'), 'profiles');
  return out;
}

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  m4.fixtureWildcards(fixture);
  fs.writeFileSync(
    path.join(fixture, 'snippets', 'Fixture', 'long.json'),
    JSON.stringify({ id: 'long', text: LONG, tags: [], created: 0, modified: 0 }, null, 2)
  );
  const before = written(fixture);
  const boardsBefore = readFiles(fixture);
  const out = [];
  let e, r;
  try {
    const opts = which => ({
      steps: STEPS.map(([n, f]) => [n, a => f(Object.assign(a, { which }))]),
      files: d => ({ written: written(d), board: readFiles(d) }),
      snap: async a => ({
        ...(await snap(a)),
        // Saved snippets carry the save time in their id; the folder
        // icon's class follows Electron's toggle history (as compare-m2c).
        sidebar: JSON.parse(JSON.stringify(await dom(a, '#foldersContainer', KEEP))
          .replace(/_\d{13}\.json/g, '_<ms>.json')
          .replace(/feather feather-chevron-[a-z]+(?: feather-chevron-[a-z]+)? collapse-icon/g, 'collapse-icon'))
      })
    });
    e = await cards.run('electron', fixture, opts('electron'));
    await e.close();
    r = await cards.run('rust', fixture, opts('rust'));
    await r.close();
  } finally {
    removeDir(fixture);
  }
  for (let i = 0; i < e.snaps.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    console.log(`[${n}] ${es.open ? 'open' : 'closed'} focus ${es.focus} ${JSON.stringify(es.toasts)}`);
    if (es.open !== rs.open) { out.push(`[${n}] open: electron ${es.open}, rust ${rs.open}`); continue; }
    if (es.open) {
      out.push(...diff(es.modal, rs.modal, `[${n}] modal`));
      if (JSON.stringify(es.fields) !== JSON.stringify(rs.fields))
        out.push(`[${n}] fields:\n    electron: ${JSON.stringify(es.fields)}\n    rust:     ${JSON.stringify(rs.fields)}`);
    }
    if (es.focus !== rs.focus) out.push(`[${n}] focus: electron ${es.focus}, rust ${rs.focus}`);
    out.push(...diff(es.sidebar, rs.sidebar, `[${n}] sidebar`));
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(`[${n}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`);
  }
  const [ew, rw] = [e.files.written, r.files.written];
  for (const k of [...new Set([...Object.keys(ew), ...Object.keys(rw)])].sort()) {
    if (k in boardsBefore) continue; // board files: below
    if (ew[k] === rw[k]) {
      if (before[k] === undefined) console.log(`new, same in both: ${k}\n${ew[k]}`);
      continue;
    }
    out.push(`${k}:\n    electron: ${JSON.stringify(ew[k])}\n    rust:     ${JSON.stringify(rw[k])}`);
  }
  // Electron re-saves the board files at startup (RUST_PORT_LOG.md);
  // Rust's must still be the fixture's. Opening the Fixture folder writes
  // uiState.expandedFolders at once in Rust (M1c), so that field is left out.
  const noExpanded = t => {
    const j = JSON.parse(t);
    delete j.uiState.expandedFolders;
    return JSON.stringify(j);
  };
  for (const k of Object.keys(boardsBefore).sort()) {
    const [b, a] = [boardsBefore[k], r.files.board[k]];
    const same = k === 'boards/app-state.json' && a ? noExpanded(b) === noExpanded(a) : b === a;
    if (!same) out.push(`file ${k}: rust changed it`);
  }
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM4B DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M4B IDENTICAL');
})().catch(err => {
  console.error(err);
  process.exit(1);
});
