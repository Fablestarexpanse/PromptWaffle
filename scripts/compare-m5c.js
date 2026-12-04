#!/usr/bin/env node
// Rust port check (M5c): the board's "Active Character" panel
// (#characterImagesDisplay, src/utils/characterDisplay.js).
//
// Electron imports CharacterDisplay but never calls it, so its panel stays
// hidden whatever is on the board. The Rust panel works as the class was
// written to. So this script checks two things:
//  1. Parity: with a character card on the fixture board, both apps render
//     the same board once the panel itself is set aside, and Electron's
//     panel is hidden and empty (the bug, still there).
//  2. The Rust panel, step by step, against what characterDisplay.js would
//     do: thumbs of the first character card (missing files skipped, "No
//     reference images" when it names none), the full-size viewer (title
//     and close-button clicks, backdrop, Escape), and the panel's close
//     button. One Rust run per fixture: Ann (two images), Ghost (image file
//     gone), Plain (no images), and no character card at all.
//
// node scripts/compare-m5c.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const m5 = require('./compare-m5');

// 64x64 PNGs, red and blue (big enough to click on in the viewer).
function png(r, g, b) {
  const zlib = require('zlib');
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = buf => {
    let c = 0xffffffff;
    for (const x of buf) c = crcTable[(c ^ x) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const sum = Buffer.alloc(4);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([len, body, sum]);
  };
  const size = 64;
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr.set([8, 2, 0, 0, 0], 8);
  const row = Buffer.from([0, ...Array(size).fill([r, g, b]).flat()]);
  const raw = Buffer.concat(Array(size).fill(row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', zlib.deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0))
  ]);
}
const RED = png(255, 0, 0);
const BLUE = png(0, 0, 255);
const url = b => `data:image/png;base64,${b.toString('base64')}`;

function character(name, id, images) {
  return {
    name,
    text: `${name.toLowerCase()} prompt`,
    tags: ['character', name],
    type: 'character',
    created: 1700000000000,
    modified: 1700000000000,
    characterData: {
      id,
      name,
      gender: 'any',
      created: 1700000000000,
      modified: 1700000000000,
      filePath: `snippets/characters/${name}.json`,
      ...images
    }
  };
}
const IMG = 'snippets/characters/images';
const CHARACTERS = {
  Ann: character('Ann', 'char_1700000000000_annannann', {
    imagePath1: `${IMG}/ann_1.png`,
    imagePath2: `${IMG}/ann_2.png`
  }),
  Ghost: character('Ghost', 'char_1700000000001_ghostghos', { imagePath1: `${IMG}/missing_1.png` }),
  Plain: character('Plain', 'char_1700000000002_plainplai', { imagePath1: null, imagePath2: null })
};

// The fixture board with `who`'s card first (none: no character card), and
// a second character card after it that must never be the one shown.
function fixture(who) {
  const dir = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const chars = path.join(dir, 'snippets', 'characters');
  fs.mkdirSync(path.join(chars, 'images'), { recursive: true });
  for (const [name, c] of Object.entries(CHARACTERS))
    fs.writeFileSync(path.join(chars, `${name}.json`), JSON.stringify(c, null, 2));
  fs.writeFileSync(path.join(chars, 'images', 'ann_1.png'), RED);
  fs.writeFileSync(path.join(chars, 'images', 'ann_2.png'), BLUE);
  if (who) {
    const statePath = path.join(dir, 'boards', 'app-state.json');
    const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
    const board = state.boards.find(b => b.id === 'board-fixture');
    const base = board.cards[0];
    const at = (id, file, x, y) => ({ ...base, id, snippetPath: `characters/${file}.json`, x, y, color: '', customText: undefined });
    const other = who === 'Ann' ? 'Plain' : 'Ann';
    board.cards = [...board.cards, at('card-ch', who, 1000, 150), at('card-ch2', other, 1000, 330)];
    fs.writeFileSync(statePath, JSON.stringify(state, null, 2));
    fs.writeFileSync(path.join(dir, 'snippets', 'Fixture', 'fixture_board.json'), JSON.stringify(board, null, 2));
  }
  return dir;
}

// The panel as plain data.
const PANEL = `(() => {
  const d = document.getElementById('characterImagesDisplay');
  const c = document.getElementById('characterImagesContainer');
  const v = document.querySelector('.image-viewer-modal');
  return {
    shown: getComputedStyle(d).display !== 'none',
    thumbs: [...c.querySelectorAll('.character-image-thumb')].map(t => ({
      title: t.title,
      src: t.querySelector('img').getAttribute('src'),
      alt: t.querySelector('img').alt,
      label: t.querySelector('.image-label').textContent
    })),
    note: c.querySelector('.no-character-images')?.textContent ?? null,
    viewer: v && {
      title: v.firstElementChild.textContent,
      src: v.querySelector('img').getAttribute('src'),
      button: (v.querySelector('button svg.feather-x')?.getBoundingClientRect().width ?? 0) > 0
    }
  };
})()`;

// The board with the panel taken out (both apps must match on the rest).
const WITHOUT_PANEL = n => {
  if (!n || typeof n !== 'object') return n;
  if (Array.isArray(n)) return n.map(WITHOUT_PANEL);
  if (n.id === 'characterImagesDisplay') return { panel: true };
  const out = {};
  for (const [k, v] of Object.entries(n)) out[k] = WITHOUT_PANEL(v);
  return out;
};

const thumb = n => `.character-image-thumb:nth-child(${n})`;
const ANN_THUMBS = [
  { title: 'Click to view full size: Image 1', src: url(RED), alt: 'Image 1', label: 'Image 1' },
  { title: 'Click to view full size: Image 2', src: url(BLUE), alt: 'Image 2', label: 'Image 2' }
];
const hidden = { shown: false, thumbs: [], note: null, viewer: null };
const annShown = { shown: true, thumbs: ANN_THUMBS, note: null, viewer: null };
const viewing = (n, b) => ({ ...annShown, viewer: { title: `Image ${n}`, src: url(b), button: true } });

// [step name, action, expected panel]
const ANN_STEPS = [
  ['start', async () => {}, annShown],
  ['open image 2', a => m5.click(a, thumb(2)), viewing(2, BLUE)],
  ['click the viewer title (stays open)', a => m5.click(a, '.image-viewer-modal > div'), viewing(2, BLUE)],
  ['click the picture (stays open)', a => m5.click(a, '.image-viewer-modal img'), viewing(2, BLUE)],
  ['Escape closes', a => a.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
    .then(() => a.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })), annShown],
  ['open image 1', a => m5.click(a, thumb(1)), viewing(1, RED)],
  ['backdrop closes', async a => {
    await cards.mouse(a, 'mouseMoved', { x: 5, y: 500 });
    await cards.mouse(a, 'mousePressed', { x: 5, y: 500 });
    await cards.mouse(a, 'mouseReleased', { x: 5, y: 500 });
  }, annShown],
  ['open image 1 again', a => m5.click(a, thumb(1)), viewing(1, RED)],
  ['close button closes', a => m5.click(a, '.image-viewer-modal button'), annShown],
  ['close the panel', a => m5.click(a, '#closeCharacterImagesBtn'), hidden]
];

// Each difference from `want` as a text line.
function differs(want, got) {
  return Object.keys({ ...want, ...got })
    .filter(k => JSON.stringify(want[k]) !== JSON.stringify(got[k]))
    .map(k => `  ${k}:
    want: ${JSON.stringify(want[k])}
    got:  ${JSON.stringify(got[k])}`);
}

async function rust(who, steps) {
  const dir = fixture(who);
  const out = [];
  let app;
  try {
    app = await cards.run('rust', dir, {
      steps: steps.map(([name, step]) => [name, async a => { await step(a); await sleep(400); }]),
      files: () => null,
      snap: async a => ({ panel: await a.eval(PANEL) })
    });
    app.snaps.forEach((s, i) => {
      const d = differs(steps[i][2], s.panel);
      out.push(`${who || 'none'} / ${s.name}: ${d.length ? 'DIFFERS' : 'ok'}`);
      out.push(...d);
    });
  } finally {
    await app?.close();
    removeDir(dir);
  }
  return out;
}

module.exports = { fixture, PANEL };
if (require.main !== module) return;

(async () => {
  const out = [];
  // 1. Parity with Electron, Ann's card on the board.
  const dir = fixture('Ann');
  let e, r;
  try {
    const snap = async a => ({ panel: await a.eval(PANEL), main: WITHOUT_PANEL(await dom(a, 'main.main-content', KEEP)) });
    const step = [['start', async () => {}]];
    e = await cards.run('electron', dir, { steps: step, files: () => null, snap });
    await e.close();
    r = await cards.run('rust', dir, { steps: step, files: () => null, snap });
    await r.close();
    const [ePanel, eMain] = [e.snaps[0].panel, e.snaps[0].main];
    const rMain = r.snaps[0].main;
    e = r = null;
    const d = diff(eMain, rMain);
    out.push(`parity: board without the panel: ${d.length ? 'DIFFERS' : 'same'}`);
    for (const x of d.slice(0, 20)) out.push(`  ${x}`);
    const bug = differs(hidden, ePanel);
    out.push(`electron panel never shown (bug kept out of Rust): ${bug.length ? 'CHANGED' : 'still hidden'}`);
    out.push(...bug);
  } finally {
    await e?.close();
    await r?.close();
    removeDir(dir);
  }
  // 2. The Rust panel.
  out.push(...(await rust('Ann', ANN_STEPS)));
  out.push(...(await rust('Ghost', [['start', async () => {}, { ...hidden, shown: true }]])));
  out.push(...(await rust('Plain', [['start', async () => {}, { ...hidden, shown: true, note: 'No reference images for this character' }]])));
  out.push(...(await rust(null, [['start', async () => {}, hidden]])));

  console.log(out.join('\n'));
  const bad = out.some(l => /DIFFERS|CHANGED/.test(l));
  console.log(bad ? 'M5C DIFFERENT' : 'M5C IDENTICAL');
  process.exit(bad ? 1 : 0);
})().catch(err => {
  console.error(err);
  process.exit(1);
});
