#!/usr/bin/env node
// Rust port check (M5a): Character Builder. Open, the library (a new-format
// character, an old-format one, a broken file, plus the user's own), the
// editor and its live preview, Add Character (its two refusals, then a
// save), Update Character (its refusal, then an edit of a saved one), Clear,
// Copy to Clipboard, Add to Board, reopen, close by the backdrop. After each
// step the modal, its field values, the focused field and the toasts; after
// a save the sidebar; at the end the character files both apps wrote
// (times and ids masked) and the card Add to Board made.
//
//   node scripts/compare-m5.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const { readFiles } = cards;

const ANN = {
  name: 'Ann',
  text: 'female, adult',
  tags: ['character', 'Ann'],
  type: 'character',
  created: 1700000000000,
  modified: 1700000000000,
  characterData: {
    id: 'char_1700000000000_annannann',
    name: 'Ann',
    gender: 'female',
    age: 'adult',
    hair: '',
    eyes: 'green eyes',
    clothing: '',
    style: 'noir',
    personality: '',
    tags: 'detective',
    created: 1700000000000,
    modified: 1700000000000,
    genitals: '',
    filePath: 'snippets/characters/Ann_char_1700000000000_annannann.json'
  }
};
const OLD = { id: 'char_old', name: 'Old Timer', gender: 'male', age: 'elderly', style: '', tags: '' };

const FIELDS = ['characterName', 'characterGender', 'characterAge', 'characterHair', 'characterEyes',
  'characterClothing', 'characterStyle', 'characterPersonality', 'characterGenitals', 'characterTags'];

async function click(a, sel) {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  await cards.click(a, sel);
  await cards.mouse(a, 'mouseMoved', { x: 5, y: 995 });
  await sleep(400);
}
async function type(a, id, v) {
  await a.eval(`(() => {
    const el = document.getElementById(${JSON.stringify(id)});
    el.value = ${JSON.stringify(v)};
    el.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await sleep(300);
}
const item = name =>
  `[...document.querySelectorAll('#characterLibrary .character-item')].find(i => i.querySelector('.character-name').textContent === ${JSON.stringify(name)})`;
async function pick(a, name) {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  const p = await a.eval(`(() => {
    const el = ${item(name)};
    el.scrollIntoView({ block: 'center' });
    const r = el.querySelector('.character-info').getBoundingClientRect();
    return { x: r.left + 10, y: r.top + r.height / 2 };
  })()`);
  await cards.mouse(a, 'mouseMoved', p);
  await cards.mouse(a, 'mousePressed', p);
  await cards.mouse(a, 'mouseReleased', p);
  await cards.mouse(a, 'mouseMoved', { x: 5, y: 995 });
  await sleep(400);
}

const STEPS = [
  ['open', async a => { await click(a, '#openCharacterBuilderBtn'); await sleep(800); }],
  ['add without a name', a => click(a, '#saveCharacterBtn')],
  ['type a character', async a => {
    await type(a, 'characterName', 'Zed');
    await type(a, 'characterGender', 'male');
    await type(a, 'characterHair', 'red hair');
    await type(a, 'characterGenitals', 'none');
    await type(a, 'characterTags', ' pilot, ,ace ');
  }],
  ['add', async a => { await click(a, '#saveCharacterBtn'); await sleep(800); }],
  ['clear', a => click(a, '#clearCharacterBtn')],
  ['update without a name', a => click(a, '#updateCharacterBtn')],
  ['copy with nothing', a => click(a, '#copyToClipboardBtn')],
  ['add a duplicate name', async a => {
    await type(a, 'characterName', 'Zed');
    await click(a, '#saveCharacterBtn');
  }],
  ['add to board unsaved, no content', a => click(a, '#addToBoardBtn')],
  ['add to board unsaved', async a => {
    await type(a, 'characterGender', 'robot');
    await click(a, '#addToBoardBtn');
    await sleep(500);
  }],
  ['select Ann', a => pick(a, 'Ann')],
  ['edit and update Ann', async a => {
    await type(a, 'characterHair', 'short black hair');
    await click(a, '#updateCharacterBtn');
    await sleep(800);
  }],
  ['copy', a => click(a, '#copyToClipboardBtn')],
  ['select the old-format one', a => pick(a, 'Old Timer')],
  ['select Zed, add to board', async a => {
    await pick(a, 'Zed');
    await click(a, '#addToBoardBtn');
    await sleep(800);
  }],
  ['reopen', async a => { await click(a, '#openCharacterBuilderBtn'); await sleep(800); }],
  ['close by the backdrop', async a => {
    await cards.mouse(a, 'mouseMoved', { x: 3, y: 500 });
    await cards.mouse(a, 'mousePressed', { x: 3, y: 500 });
    await cards.mouse(a, 'mouseReleased', { x: 3, y: 500 });
    await sleep(400);
  }]
];

const MODAL_KEEP = [...KEEP, 'data-style', 'data-action', 'data-image-path', 'alt', 'for', 'accept', 'placeholder'];
const noCss = n => {
  if (!n || typeof n !== 'object') return n;
  const { style, ...rest } = n;
  if (rest.children) rest.children = rest.children.map(noCss);
  return rest;
};
// Electron leaves the library's user icon as a bare <i data-feather>
// (no feather.replace after it is drawn); Rust draws the icon.
const noLibraryIcon = n => {
  if (!n || typeof n !== 'object') return n;
  if (n.class === 'character-library-image-placeholder') return { ...n, children: [] };
  if (n.children) n.children = n.children.map(noLibraryIcon);
  return n;
};
// An empty style attribute is no style.
const CANON_STYLES = `document.querySelectorAll('#characterBuilderModal, #characterBuilderModal [style]').forEach(el => {
  if (!el.style.length) return el.removeAttribute('style');
  const cs = getComputedStyle(el), names = [];
  for (let i = 0; i < el.style.length; i++) names.push(el.style.item(i));
  el.setAttribute('data-style', [...new Set(names)].sort().map(n => n + ': ' + cs.getPropertyValue(n)).join('; '));
})`;
// Character ids and duplicates' file names carry the time and a random suffix.
const maskIds = t => t.replace(/char_\d{13}_[a-z0-9]{1,9}/g, 'char_<id>').replace(/_copy_\d{13}_[a-z0-9]{1,9}/g, '_copy_<id>');

// Electron puts a saved character in its in-memory tree at
// "snippets/characters/<file>" (the createSnippet bug, RUST_PORT_LOG.md):
// drawn first, and for one already listed a second entry next to the old
// one. From disk, both apps list each once, sorted with the others; keep
// Electron's fresh entry.
const sameCharacters = n => {
  if (!n || typeof n !== 'object') return n;
  if (!n.children) return n;
  n.children.forEach(sameCharacters);
  const isChar = c => c && typeof c.id === 'string' && /^snippet-(snippets-)?characters-/.test(c.id);
  if (n.children.length > 1 && n.children.every(isChar)) {
    const byId = new Map();
    for (const c of n.children) {
      const fresh = c.id.startsWith('snippet-snippets-');
      c.id = c.id.replace(/^snippet-snippets-characters-/, 'snippet-characters-');
      if (fresh || !byId.has(c.id)) byId.set(c.id, c);
    }
    n.children = [...byId.values()].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  }
  return n;
};

async function snap(app) {
  const open = await app.eval(`(() => {
    const m = document.getElementById('characterBuilderModal');
    return !!m && getComputedStyle(m).display !== 'none';
  })()`);
  const focus = await app.eval(`document.activeElement?.id || document.activeElement?.tagName`);
  const cardTexts = await app.eval(`[...document.querySelectorAll('.board-card .card-text, .board-card .card-content')].map(c => c.textContent.trim()).sort()`);
  if (!open) return { open, focus, cardTexts };
  await app.eval(CANON_STYLES);
  return {
    open,
    focus,
    cardTexts,
    modal: JSON.parse(maskIds(JSON.stringify(noLibraryIcon(noCss(await dom(app, '#characterBuilderModal', MODAL_KEEP)))))),
    fields: await app.eval(`${JSON.stringify(FIELDS)}.map(id => id + '=' + document.getElementById(id).value)`),
    preview: await app.eval(`document.getElementById('characterPreview').textContent`)
  };
}

// Character files, times and ids masked.
function characterFiles(dataDir) {
  const out = {};
  const d = path.join(dataDir, 'snippets', 'characters');
  if (!fs.existsSync(d)) return out;
  for (const name of fs.readdirSync(d)) {
    const p = path.join(d, name);
    if (!fs.statSync(p).isFile()) continue;
    out[maskIds(name)] = maskIds(fs.readFileSync(p, 'utf8')).replace(/"(created|modified)": \d{13}/g, '"$1": "<ms>"');
  }
  return out;
}

// The cards on the fixture board, position and id masked; Electron keeps
// the character's "snippets/" prefix in the card's path (logged).
function boardCards(dataDir) {
  const state = JSON.parse(fs.readFileSync(path.join(dataDir, 'boards', 'app-state.json'), 'utf8'));
  const board = state.boards.find(b => b.id === state.currentBoardId) || state.boards[0];
  return (board.cards || []).map(c => maskIds(c.snippetPath).replace(/^snippets\//, '')).sort();
}

async function main() {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const chars = path.join(fixture, 'snippets', 'characters');
  fs.mkdirSync(chars, { recursive: true });
  fs.writeFileSync(path.join(chars, 'Ann_char_1700000000000_annannann.json'), JSON.stringify(ANN, null, 2));
  fs.writeFileSync(path.join(chars, 'old_timer.json'), JSON.stringify(OLD, null, 2));
  fs.writeFileSync(path.join(chars, 'broken.json'), '{ not json');
  const before = characterFiles(fixture);
  const out = [];
  let e, r;
  try {
    const opts = which => ({
      steps: STEPS.map(([n, f]) => [n, a => f(Object.assign(a, { which }))]),
      files: d => ({ chars: characterFiles(d), board: readFiles(d), cards: boardCards(d) }),
      snap: async a => ({
        ...(await snap(a)),
        sidebar: sameCharacters(JSON.parse(maskIds(JSON.stringify(await dom(a, '#foldersContainer', KEEP)))
          .replace(/feather feather-chevron-[a-z]+(?: feather-chevron-[a-z]+)? collapse-icon/g, 'collapse-icon')))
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
    console.log(`[${n}] ${es.open ? 'open' : 'closed'} focus ${es.focus} ${JSON.stringify(es.toasts)}${es.open ? ' preview ' + JSON.stringify(es.preview) : ''}`);
    if (process.env.M5_DEBUG) {
      const ids = sb => { const f = JSON.stringify(sb).match(/"id":"snippet-characters-[^"]+"/g) || []; return f.join(' '); };
      console.log('  E ' + ids(es.sidebar) + ' / R ' + ids(rs.sidebar));
    }
    if (es.open !== rs.open) { out.push(`[${n}] open: electron ${es.open}, rust ${rs.open}`); continue; }
    if (es.open) {
      out.push(...diff(es.modal, rs.modal, `[${n}] modal`));
      for (const k of ['fields', 'preview'])
        if (JSON.stringify(es[k]) !== JSON.stringify(rs[k]))
          out.push(`[${n}] ${k}:\n    electron: ${JSON.stringify(es[k])}\n    rust:     ${JSON.stringify(rs[k])}`);
    }
    if (es.focus !== rs.focus) out.push(`[${n}] focus: electron ${es.focus}, rust ${rs.focus}`);
    if (JSON.stringify(es.cardTexts) !== JSON.stringify(rs.cardTexts))
      out.push(`[${n}] cards:\n    electron: ${JSON.stringify(es.cardTexts)}\n    rust:     ${JSON.stringify(rs.cardTexts)}`);
    out.push(...diff(es.sidebar, rs.sidebar, `[${n}] sidebar`));
    // Electron fails with its IPC error and copies the prompt instead
    // (RUST_PORT_LOG.md); Rust asks for a save first.
    if (n === 'add to board unsaved') {
      if (rs.toasts.join() !== 'Save the character before adding it to the board') out.push(`[${n}] rust toasts ${JSON.stringify(rs.toasts)}`);
    } else if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(`[${n}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`);
  }
  const [ec, rc] = [e.files.chars, r.files.chars];
  for (const k of [...new Set([...Object.keys(ec), ...Object.keys(rc)])].sort()) {
    if (ec[k] === rc[k]) {
      if (before[k] !== ec[k]) console.log(`written, same in both: ${k}\n${ec[k]}`);
      continue;
    }
    out.push(`${k}:\n    electron: ${JSON.stringify(ec[k])}\n    rust:     ${JSON.stringify(rc[k])}`);
  }
  if (JSON.stringify(e.files.cards) !== JSON.stringify(r.files.cards))
    out.push(`board cards:\n    electron: ${JSON.stringify(e.files.cards)}\n    rust:     ${JSON.stringify(r.files.cards)}`);
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM5A DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M5A IDENTICAL');
}

module.exports = { ANN, OLD, FIELDS, click, type, pick, item, snap, characterFiles, boardCards, sameCharacters, maskIds, noCss };

if (require.main === module)
  main().catch(err => {
    console.error(err);
    process.exit(1);
  });
