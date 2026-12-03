#!/usr/bin/env node
// Rust port check (M3b): the full-size reference image viewer
// (viewFullImage). Same fixture as compare-m3. Open picture 2, close it
// with its X, open picture 5, close it by clicking outside the box. After
// each step the main content, the viewer and the toasts.
//
//   node scripts/compare-m3b.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const { click, mouse, run } = require('./compare-cards');
const { seed, maskThumbs } = require('./compare-m3');

const VIEWER = '.image-viewer-overlay';

async function hover(app, sel) {
  const p = await app.eval(`(() => {
    const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  })()`);
  await mouse(app, 'mouseMoved', p);
  await sleep(300);
}

// Electron's thumbnails never load, so their Expand button is never
// there (see compare-m3); call what it calls.
const open = n => async a => {
  if (a.which === 'electron')
    await a.eval(`import('./bootstrap/images/reference-images.js')
      .then(m => m.viewFullImage('img-${n}'))`);
  else {
    const thumb = `.reference-image-thumb[title="picture ${n}.png"]`;
    await hover(a, thumb);
    await click(a, `${thumb} button[title="Expand image"]`);
  }
  await sleep(800);
};

const STEPS = [
  ['open picture 2', open(2)],
  ['close with X', a => click(a, '.image-viewer-header button[title="Close"]')],
  ['open picture 5', open(5)],
  ['click outside the box', async a => {
    for (const type of ['mousePressed', 'mouseReleased'])
      await mouse(a, type, { x: 20, y: 20 });
    await sleep(500);
  }]
];

// What each app shows in the picture's place differs by design: Electron
// always "Image not found" (load-image returns a Buffer; RUST_PORT_LOG.md),
// Rust the picture. Each is checked on its own below.
function maskLoading(node) {
  if (!node || typeof node !== 'object') return node;
  if (node.class === 'image-viewer-loading') return { ...node, children: [] };
  if (node.children) node.children = node.children.map(maskLoading);
  return node;
}

async function snap(app) {
  const shown = await app.eval(`!!document.querySelector('${VIEWER}')`);
  return {
    viewer: shown ? await dom(app, VIEWER, [...KEEP, 'style', 'title', 'alt', 'data-action']) : null,
    picture: await app.eval(`(() => {
      const box = document.querySelector('${VIEWER} .image-viewer-loading');
      if (!box) return null;
      const img = box.querySelector('img');
      return img ? (img.naturalWidth > 0 && img.src.startsWith('data:image/png') ? 'loaded' : 'broken')
        : box.textContent.replace(/\\s+/g, ' ').trim();
    })()`)
  };
}

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  seed(fixture);
  const out = [];
  let e, r;
  try {
    const opts = which => ({
      steps: STEPS.map(([n, f]) => [n, a => f(Object.assign(a, { which }))]),
      files: () => ({}),
      snap
    });
    e = await run('electron', fixture, opts('electron'));
    await e.close();
    r = await run('rust', fixture, opts('rust'));
    await r.close();
  } finally {
    removeDir(fixture);
  }
  const mask = v => JSON.parse(JSON.stringify(v).replace(/feather feather-chevron-[a-z]+(?: feather-chevron-[a-z]+)? collapse-icon/g, 'collapse-icon'));
  for (let i = 0; i < STEPS.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    out.push(...diff(mask(maskThumbs(es.main)), mask(maskThumbs(rs.main)), `[${n}] main`));
    out.push(...diff(maskLoading(es.viewer), maskLoading(rs.viewer), `[${n}] viewer`));
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(`[${n}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`);
    const open = n.startsWith('open');
    if (open && !/^⚠️ Image not found picture \d\.png$/.test(es.picture || ''))
      out.push(`[${n}] electron shows ${JSON.stringify(es.picture)}: update this script`);
    if ((rs.picture === 'loaded') !== open) out.push(`[${n}] rust picture: ${rs.picture}`);
  }
  console.log(`viewer per step: electron ${JSON.stringify(e.snaps.map(s => s.picture))}`);
  console.log(`                 rust     ${JSON.stringify(r.snaps.map(s => s.picture))}`);
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM3B DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M3B IDENTICAL');
})().catch(err => {
  console.error(err);
  process.exit(1);
});
