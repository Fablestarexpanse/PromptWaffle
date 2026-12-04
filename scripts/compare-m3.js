#!/usr/bin/env node
// Rust port check (M3a): board reference images. The compare-board fixture
// gets six images on disk, one whose file is missing and one legacy entry
// with no `path`. Both apps start on it (and drop the two dead entries),
// then: hover the board in the sidebar (image preview), leave it, remove
// an image. After each step the main content, the sidebar, the preview and
// the toasts; at the end every board/snippet file and which image files
// are left.
//
//   node scripts/compare-m3.js [dataDir]
//
// Upload and the "Image Limit Reached" warning come after a native file
// dialog in both apps, which CDP cannot drive: core/tests/images.rs and a
// manual run cover them. Needs the Rust app built first. Exits 1 on any
// difference.

const fs = require('fs');
const path = require('path');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const { click, mouse, run } = require('./compare-cards');
const { readFiles } = require('./compare-m2c');

// A small solid-colour PNG, built here so the bytes are known good.
function png(rgb, w = 8, h = 8) {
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
    const td = Buffer.concat([Buffer.from(type), data]);
    const c = Buffer.alloc(4);
    c.writeUInt32BE(crc(td));
    return Buffer.concat([len, td, c]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr.set([8, 2, 0, 0, 0], 8);
  const row = Buffer.concat([Buffer.from([0]), Buffer.from(Array(w).fill(rgb).flat())]);
  const raw = Buffer.concat(Array(h).fill(row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', zlib.deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0))
  ]);
}
const COLOURS = [[231, 76, 60], [52, 152, 219], [46, 204, 113], [243, 156, 18], [155, 89, 182], [26, 188, 156]];
const IMG_DIR = 'snippets/boards/images/board-fixture';

function seed(dir) {
  fs.mkdirSync(path.join(dir, IMG_DIR), { recursive: true });
  const images = [];
  for (let i = 1; i <= 6; i++) {
    fs.writeFileSync(path.join(dir, IMG_DIR, `img-${i}.png`), png(COLOURS[i - 1]));
    images.push({
      id: `img-${i}`,
      filename: `picture ${i}.png`,
      path: `${IMG_DIR}/img-${i}.png`,
      addedAt: '2026-01-01T00:00:00.000Z'
    });
  }
  images.push(
    { id: 'img-gone', filename: 'gone.png', path: `${IMG_DIR}/img-gone.png`, addedAt: '2026-01-01T00:00:00.000Z' },
    { id: 'img-legacy', filename: 'legacy.png', imagePath: 'C:/nowhere/legacy.png' }
  );
  // The board file lends its images to the app-state board; set both.
  const file = path.join(dir, 'snippets', 'Fixture', 'fixture_board.json');
  const board = JSON.parse(fs.readFileSync(file, 'utf8'));
  fs.writeFileSync(file, JSON.stringify({ ...board, images }, null, 2));
  const statePath = path.join(dir, 'boards', 'app-state.json');
  const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
  state.boards = state.boards.map(b => (b.id === 'board-fixture' ? { ...b, images } : b));
  fs.writeFileSync(statePath, JSON.stringify(state, null, 2));
}

const BOARD_ITEM = '.board-item[data-path*="fixture_board"]';

async function hover(app, sel) {
  const p = await app.eval(`(() => {
    const el = document.querySelector(${JSON.stringify(sel)});
    if (!el) return null;
    el.scrollIntoView({ block: 'nearest' });
    const r = el.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  })()`);
  if (!p) throw new Error('hover: no ' + sel);
  await mouse(app, 'mouseMoved', p);
  await sleep(600);
}

const STEPS = [
  ['hover the board in the sidebar', async a => {
    if (!(await a.eval(`!!document.querySelector('${BOARD_ITEM}')?.getClientRects().length`)))
      await click(a, '.folder[data-path="Fixture"] .folder-header-left');
    await hover(a, BOARD_ITEM);
  }],
  ['leave it', async a => {
    await mouse(a, 'mouseMoved', { x: 900, y: 980 });
    await sleep(600);
  }],
  // Electron's thumbnails never load (every one turns into "Missing
  // Image", which has no buttons), so its remove button cannot be
  // reached; call what it calls. Its button would also toast twice.
  ['remove picture 3', async a => {
    if (a.which === 'electron')
      await a.eval(`import('./bootstrap/images/reference-images.js')
        .then(m => m.removeReferenceImage('img-3'))`);
    else {
      await hover(a, '.reference-image-thumb[title="picture 3.png"]');
      await click(a, '.reference-image-thumb[title="picture 3.png"] .remove-btn');
    }
    await sleep(800);
  }]
];

// What each app shows inside a thumbnail differs by design (see the
// header of rust/app/src/images.rs): Electron always "Missing Image",
// Rust the picture with its buttons. Compare the thumbnails' own markup.
function maskThumbs(node) {
  if (!node || typeof node !== 'object') return node;
  if (node.class === 'reference-image-thumb') return { ...node, children: [] };
  if (node.children) node.children = node.children.map(maskThumbs);
  // Electron shows two identical grids: overlapping renderBoardImages
  // calls each clear the container before their awaits and append a
  // grid after. Rust renders one (RUST_PORT_LOG.md); keep the first.
  if (node.id === 'referenceImagesContainer' && node.children)
    node.children = node.children.filter(
      (c, i) => c?.class !== 'reference-images-grid' || node.children.findIndex(d => d?.class === 'reference-images-grid') === i
    );
  return node;
}
const maskSrc = v =>
  JSON.parse(JSON.stringify(v).replace(/"src":"[^"]*"/g, '"src":"<src>"'));
const mask = v =>
  JSON.parse(
    JSON.stringify(v)
      .replace(/feather feather-chevron-[a-z]+(?: feather-chevron-[a-z]+)? collapse-icon/g, 'collapse-icon')
      .replace(/\d{13}/g, '<ms>')
      .replace(/background: rgba\((46, 204, 113|243, 156, 18), 0\.[123]\)/g, 'background: rgba($1, <a>)')
  );

async function snap(app) {
  const shown = await app.eval(
    `!!document.querySelector('#imagePreviewTooltip')?.getClientRects().length`
  );
  return {
    sidebar: await dom(app, '#foldersContainer'),
    preview: shown ? maskSrc(await dom(app, '#imagePreviewTooltip', [...KEEP, 'style', 'src', 'title', 'alt'])) : null,
    // Rust must actually show what Electron cannot: decoded pictures.
    loaded: await app.eval(`[...document.querySelectorAll('.reference-image-thumb img, .preview-thumbnail')]
      .map(i => i.naturalWidth > 0 && i.src.startsWith('data:image/png'))`)
  };
}

function files(dataDir) {
  const out = readFiles(dataDir);
  const dir = path.join(dataDir, IMG_DIR);
  out['<image files>'] = fs.existsSync(dir) ? fs.readdirSync(dir).sort().join(' ') : '<none>';
  return out;
}

module.exports = { seed, STEPS, maskThumbs, png };
if (require.main !== module) return;

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  seed(fixture);
  const out = [];
  let e, r;
  try {
    const opts = which => ({
      steps: STEPS.map(([n, f]) => [n, a => f(Object.assign(a, { which }))]),
      files,
      snap
    });
    e = await run('electron', fixture, opts('electron'));
    await e.close();
    r = await run('rust', fixture, opts('rust'));
    await r.close();
  } finally {
    removeDir(fixture);
  }
  const start = [mask(maskThumbs(e.start)), mask(maskThumbs(r.start))];
  out.push(...diff(start[0], start[1], '[start] main'));
  for (let i = 0; i < STEPS.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    out.push(...diff(mask(maskThumbs(es.main)), mask(maskThumbs(rs.main)), `[${n}] main`));
    out.push(...diff(mask(es.sidebar), mask(rs.sidebar), `[${n}] sidebar`));
    // Electron never shows the hover preview: the sidebar hands Board.js
    // a no-op showImagePreview, and addImagePreviewToSidebar looks for
    // .board-element, which nothing renders (RUST_PORT_LOG.md). Rust shows
    // it; check it against what showImagePreview would build.
    if (es.preview) out.push(`[${n}] electron showed a preview: update this script`);
    const want = n === 'hover the board in the sidebar';
    if (want !== !!rs.preview) out.push(`[${n}] rust preview ${rs.preview ? 'shown' : 'missing'}`);
    if (rs.preview) {
      const t = JSON.stringify(rs.preview);
      const titles = [...t.matchAll(/"title":"([^"]*)"/g)].map(m => m[1]);
      const expect = [1, 2, 3, 4, 5, 6].map(i => `picture ${i}.png - Click to view full size`);
      if (JSON.stringify(titles) !== JSON.stringify(expect)) out.push(`[${n}] rust preview images: ${titles}`);
      if (!t.includes('"6 images"')) out.push(`[${n}] rust preview count missing`);
    }
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(`[${n}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`);
    if (!rs.loaded.length || rs.loaded.includes(false))
      out.push(`[${n}] rust pictures not all loaded: ${JSON.stringify(rs.loaded)}`);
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
      const i = a.findIndex((l, j) => l !== b[j]);
      out.push(`file ${k} first differs at line ${i + 1}:\n    electron: ${a[i]}\n    rust:     ${b[i]}`);
    }
  console.log(`rust pictures loaded per step: ${r.snaps.map(s => s.loaded.filter(Boolean).length).join(', ')}`);
  console.log(`image files left: ${r.files['<image files>']}`);
  console.log(`remove toasts: electron ${JSON.stringify(e.snaps[2].toasts)}, rust ${JSON.stringify(r.snaps[2].toasts)}`);
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM3A DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M3A IDENTICAL');
})().catch(err => {
  console.error(err);
  process.exit(1);
});
