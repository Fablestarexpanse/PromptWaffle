#!/usr/bin/env node
// Rust port check (M5b): Character Builder deletes, duplicates and images.
// A character with an image on disk and one whose image is gone; select
// them; pick an image into slot 2 (the file input, driven over CDP) and
// Update; remove image 1 (cancel, then confirm); duplicate; delete (cancel,
// confirm); delete the one in the editor; drag the header. After each step
// the modal, fields, the confirmation box, toasts and sidebar; at the end
// the character JSON both apps wrote (times and ids masked) and the image
// file names, and that Rust copied the image bytes exactly. Export
// Markdown opens a native save dialog CDP cannot drive; its text is
// checked by core/tests/characters.rs (markdown_export).
//
//   node scripts/compare-m5b.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const os = require('os');
const path = require('path');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const m5 = require('./compare-m5');

// 1x1 PNGs, red and blue.
const RED = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==', 'base64');
const BLUE = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPj/HwADBwIAMCbHYQAAAABJRU5ErkJggg==', 'base64');

const ANN_ID = m5.ANN.characterData.id;
const ANN = JSON.parse(JSON.stringify(m5.ANN));
ANN.characterData.imagePath1 = `snippets/characters/images/${ANN_ID}_1.png`;
const GHOST = {
  name: 'Ghost',
  text: 'pale',
  tags: ['character', 'Ghost'],
  type: 'character',
  created: 1700000000001,
  modified: 1700000000001,
  characterData: {
    id: 'char_1700000000001_ghostghos',
    name: 'Ghost',
    gender: 'pale',
    created: 1700000000001,
    modified: 1700000000001,
    filePath: 'snippets/characters/Ghost.json',
    imagePath1: 'snippets/characters/images/missing_1.png'
  }
};

// m5.click after scrolling the target into view (images make the editor
// taller than the window).
async function press(a, sel) {
  await a.eval(`document.querySelector(${JSON.stringify(sel)})?.scrollIntoView({ block: 'center' })`);
  await m5.click(a, sel);
}
async function libraryButton(a, name, action) {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  const p = await a.eval(`(() => {
    const el = ${m5.item(name)}.querySelector('[data-action="${action}"]');
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  })()`);
  await cards.mouse(a, 'mouseMoved', p);
  await cards.mouse(a, 'mousePressed', p);
  await cards.mouse(a, 'mouseReleased', p);
  await cards.mouse(a, 'mouseMoved', { x: 5, y: 995 });
  await sleep(500);
}
async function setFile(a, id, file) {
  const { result } = await a.send('Runtime.evaluate', { expression: `document.getElementById(${JSON.stringify(id)})` });
  await a.send('DOM.setFileInputFiles', { files: [file], objectId: result.objectId });
  await sleep(1000);
}
async function dragHeader(a, dx, dy) {
  const p = await a.eval(`(() => {
    const r = document.querySelector('#characterBuilderModal .character-builder-header h2').getBoundingClientRect();
    return { x: r.left + 10, y: r.top + r.height / 2 };
  })()`);
  await cards.mouse(a, 'mouseMoved', p);
  await cards.mouse(a, 'mousePressed', p);
  for (let i = 1; i <= 5; i++) await cards.mouse(a, 'mouseMoved', { x: p.x + (dx * i) / 5, y: p.y + (dy * i) / 5 }, 'left');
  await cards.mouse(a, 'mouseReleased', { x: p.x + dx, y: p.y + dy });
  await sleep(300);
}

const ALL_STEPS = [
  ['open', async a => { await m5.click(a, '#openCharacterBuilderBtn'); await sleep(1000); }],
  ['select Ann (image on disk)', async a => { await m5.pick(a, 'Ann'); await sleep(500); }],
  ['select Ghost (image gone)', async a => { await m5.pick(a, 'Ghost'); await sleep(500); }],
  ['update images unsaved', async a => {
    await press(a, '#clearCharacterBtn');
    await press(a, '#updateImageBtn1');
  }],
  ['select Ann, pick image 2', async a => {
    await m5.pick(a, 'Ann');
    await setFile(a, 'characterImage2', a.blue);
  }],
  ['update with the picked image', async a => { await press(a, '#updateImageBtn2'); await sleep(800); }],
  ['remove image 1, cancel', async a => {
    await press(a, '#removeImageBtn1');
    await press(a, '#confirmationCancel');
  }],
  ['remove image 1', async a => {
    await press(a, '#removeImageBtn1');
    await press(a, '#confirmationConfirm');
    await sleep(800);
  }],
  ['duplicate Ann', async a => { await libraryButton(a, 'Ann', 'duplicate'); await sleep(500); }],
  ['duplicate Ann again', async a => { await libraryButton(a, 'Ann', 'duplicate'); await sleep(500); }],
  ['delete Ann_01, cancel', async a => {
    await libraryButton(a, 'Ann_01', 'delete');
    await press(a, '#confirmationCancel');
  }],
  ['delete Ann_01', async a => {
    await libraryButton(a, 'Ann_01', 'delete');
    await press(a, '#confirmationConfirm');
    await sleep(500);
  }],
  ['delete Ann (in the editor)', async a => {
    await libraryButton(a, 'Ann', 'delete');
    await press(a, '#confirmationConfirm');
    await sleep(500);
  }],
  ['drag the header', a => dragHeader(a, 120, 60)]
];

const STEPS = process.env.M5B_STEPS ? ALL_STEPS.slice(0, +process.env.M5B_STEPS) : ALL_STEPS;

// Electron's blob:/data: image URLs and Rust's data: ones.
const maskSrc = n => JSON.parse(JSON.stringify(n).replace(/"src":"(?:data|blob):[^"]*"/g, '"src":"<image>"'));
// Electron leaves "Change Image N" and Remove showing after a character
// without that image is selected (RUST_PORT_LOG.md); put its slots in the
// state they describe before the snapshot.
const FIX_SLOTS = `[1, 2].forEach(n => {
  if (document.querySelector('#characterImagePreview' + n + ' img')) return;
  document.getElementById('characterImageBtn' + n).textContent = 'Choose Image ' + n;
  document.getElementById('removeImageBtn' + n).style.display = 'none';
})`;

async function snap(a) {
  if (a.which === 'electron') await a.eval(FIX_SLOTS).catch(() => {});
  const s = await m5.snap(a);
  if (s.modal) s.modal = maskSrc(s.modal);
  s.confirm = await a.eval(`(() => {
    const m = document.getElementById('confirmationModal');
    if (!m || getComputedStyle(m).display === 'none') return null;
    return [m.querySelector('#confirmationTitle').textContent, m.querySelector('#confirmationMessage').textContent,
      m.querySelector('#confirmationConfirm').textContent, m.querySelector('#confirmationConfirm').className];
  })()`);
  s.transform = await a.eval(`document.querySelector('#characterBuilderModal .character-builder-modal-content')?.style.transform || ''`);
  s.cursor = await a.eval(`document.querySelector('#characterBuilderModal .character-builder-header')?.style.cursor || ''`);
  return s;
}

// Electron's duplicate never reaches its sidebar until a restart (it
// refreshes the character in the editor instead; RUST_PORT_LOG.md).
// Its in-memory tree also keeps the stale entry of an updated character
// after the character is deleted. Compare only entries whose file exists.
const onDisk = (n, files) => {
  if (!n || typeof n !== 'object') return n;
  if (n.children)
    n.children = n.children
      .filter(c => !(c && typeof c.id === 'string' && c.id.startsWith('snippet-characters-') &&
        (c.id.includes('_copy_') || !files.has(c.id.slice('snippet-characters-'.length)))))
      .map(c => onDisk(c, files));
  return n;
};
const characterNames = dataDir =>
  new Set(fs.readdirSync(path.join(dataDir, 'snippets', 'characters')).map(m5.maskIds));

// Copies of the picked image (blue) that are not byte-for-byte blue.
function brokenCopies(dataDir) {
  const d = path.join(dataDir, 'snippets', 'characters', 'images');
  if (!fs.existsSync(d)) return [];
  return fs.readdirSync(d)
    .filter(f => f.endsWith('_2.png') && !fs.readFileSync(path.join(d, f)).equals(BLUE))
    .map(m5.maskIds);
}

function imageNames(dataDir) {
  const d = path.join(dataDir, 'snippets', 'characters', 'images');
  return fs.existsSync(d) ? fs.readdirSync(d).map(m5.maskIds).sort() : [];
}

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const chars = path.join(fixture, 'snippets', 'characters');
  fs.mkdirSync(path.join(chars, 'images'), { recursive: true });
  fs.writeFileSync(path.join(chars, `Ann_${ANN_ID}.json`), JSON.stringify(ANN, null, 2));
  fs.writeFileSync(path.join(chars, 'Ghost.json'), JSON.stringify(GHOST, null, 2));
  fs.writeFileSync(path.join(chars, 'images', `${ANN_ID}_1.png`), RED);
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'pw-m5b-'));
  const blue = path.join(tmp, 'blue.png');
  fs.writeFileSync(blue, BLUE);
  const before = m5.characterFiles(fixture);
  const out = [];
  let e, r;
  try {
    const opts = which => ({
      steps: STEPS.map(([n, f]) => [n, a => f(Object.assign(a, { which, blue }))]),
      files: d => ({ chars: m5.characterFiles(d), images: imageNames(d), broken: brokenCopies(d) }),
      snap: async a => ({
        ...(await snap(Object.assign(a, { which }))),
        sidebar: onDisk(m5.sameCharacters(JSON.parse(m5.maskIds(JSON.stringify(await dom(a, '#foldersContainer', KEEP)))
          .replace(/feather feather-chevron-[a-z]+(?: feather-chevron-[a-z]+)? collapse-icon/g, 'collapse-icon'))), characterNames(a.dataDir))
      })
    });
    e = await cards.run('electron', fixture, opts('electron'));
    await e.close();
    r = await cards.run('rust', fixture, opts('rust'));
    await r.close();
  } finally {
    removeDir(fixture);
    removeDir(tmp);
  }
  for (let i = 0; i < e.snaps.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    console.log(`[${n}] ${es.open ? 'open' : 'closed'} ${JSON.stringify(es.toasts)} confirm ${JSON.stringify(es.confirm)} ${es.transform} ${es.cursor}`);
    if (es.open !== rs.open) { out.push(`[${n}] open: electron ${es.open}, rust ${rs.open}`); continue; }
    if (es.open) {
      out.push(...diff(es.modal, rs.modal, `[${n}] modal`));
      for (const k of ['fields', 'preview', 'transform', 'cursor'])
        if (JSON.stringify(es[k]) !== JSON.stringify(rs[k]))
          out.push(`[${n}] ${k}:\n    electron: ${JSON.stringify(es[k])}\n    rust:     ${JSON.stringify(rs[k])}`);
    }
    for (const k of ['confirm', 'toasts', 'focus'])
      if (JSON.stringify(es[k]) !== JSON.stringify(rs[k]))
        out.push(`[${n}] ${k}:\n    electron: ${JSON.stringify(es[k])}\n    rust:     ${JSON.stringify(rs[k])}`);
    out.push(...diff(es.sidebar, rs.sidebar, `[${n}] sidebar`));
  }
  const [ec, rc] = [e.files.chars, r.files.chars];
  for (const k of [...new Set([...Object.keys(ec), ...Object.keys(rc)])].sort()) {
    if (ec[k] === rc[k]) {
      if (before[k] !== ec[k]) console.log(`written, same in both: ${k}`);
      continue;
    }
    out.push(`${k}:\n    electron: ${JSON.stringify(ec[k])}\n    rust:     ${JSON.stringify(rc[k])}`);
  }
  if (JSON.stringify(e.files.images) !== JSON.stringify(r.files.images))
    out.push(`images:\n    electron: ${JSON.stringify(e.files.images)}\n    rust:     ${JSON.stringify(r.files.images)}`);
  // Electron copies images as text (RUST_PORT_LOG.md); Rust's are exact.
  console.log(`electron's damaged image copies: ${e.files.broken.length}`);
  if (r.files.broken.length) out.push(`rust damaged image copies: ${JSON.stringify(r.files.broken)}`);
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM5B DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M5B IDENTICAL');
})().catch(err => {
  console.error(err);
  process.exit(1);
});
