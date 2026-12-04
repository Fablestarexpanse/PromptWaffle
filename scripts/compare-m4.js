#!/usr/bin/env node
// Rust port check (M4a): Wildcard Studio. Open it, fold and unfold
// categories, roll lists (one-item lists, so both apps pick the same),
// move a list to the top section, lock and unlock, shuffle a category and
// an empty one, fill and clear the profile form, Clear All, Cancel; then a
// category appears and one goes on disk and the studio is opened again.
// After each step the modal, its field values and the toasts; at the end
// the wildcard files. Electron never loads profiles (RUST_PORT_LOG.md), so
// Rust's profile list and a profile's prompt are checked on their own.
//
//   node scripts/compare-m4.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const { boot, dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const { readFiles } = require('./compare-m2c');

// Electron writes these on every open; the fixture holds exactly them, so
// the rewrite changes nothing.
const DEFAULTS = {
  'character/gender.txt': 'male\nfemale\nnon-binary',
  'character/age.txt': 'young\nadult\nelderly',
  'character/hair_color.txt': 'blonde\nbrown\nblack\nred\ngray',
  'character/hair_style.txt': 'long hair\nshort hair\ncurly hair\nstraight hair\nwavy hair',
  'character/eye_color.txt': 'blue eyes\nbrown eyes\ngreen eyes\ngray eyes\nhazel eyes',
  'clothing/style.txt': 'casual\nformal\nfantasy\nsci-fi\nmilitary\nvintage',
  'clothing/type.txt': 'dress\nsuit\nshirt\npants\nskirt\njacket',
  'scene/setting.txt': 'urban\nnature\nindoor\nfantasy world\nspace\nunderwater',
  'scene/lighting.txt': 'natural light\ndramatic light\nsoft light\ngolden hour\nnight\nartificial light',
  'art_style/style.txt': 'photorealistic\nanime\npainterly\ndigital art\nsketch\nwatercolor',
  'art_style/quality.txt': 'masterpiece\nbest quality\nhighly detailed\nprofessional\nbeautiful'
};
const FIXED = {
  'zz_fixed/pose.txt': '# one item each\n- standing\n',
  'zz_fixed/mood.txt': 'calm',
  'zz_fixed/again.txt': '* Standing',
  'zz_fixed/notes.md': 'not a list',
  'zz_fixed/blank.txt': '\n# nothing\n'
};
const PROFILE = {
  id: 'parity',
  name: 'Parity Profile',
  description: 'For the check',
  positive: ['high quality', 'Standing'],
  negative: ['blurry', 'Blurry']
};

function fixtureWildcards(dir) {
  const w = path.join(dir, 'wildcards');
  removeDir(w);
  for (const [rel, text] of Object.entries({ ...DEFAULTS, ...FIXED })) {
    fs.mkdirSync(path.dirname(path.join(w, rel)), { recursive: true });
    fs.writeFileSync(path.join(w, rel), text);
  }
  fs.mkdirSync(path.join(w, 'empty_cat'));
  const p = path.join(dir, 'profiles');
  removeDir(p);
  fs.mkdirSync(p);
  fs.writeFileSync(path.join(p, 'parity.json'), JSON.stringify(PROFILE, null, 2));
  fs.writeFileSync(path.join(p, 'broken.json'), '{ not json');
  fs.writeFileSync(path.join(p, 'README.md'), 'not a profile');
}

function wildcardFiles(dataDir) {
  const out = {};
  const walk = (d, rel) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const r = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) {
        out[r + '/'] = '';
        walk(path.join(d, e.name), r);
      } else out[r] = fs.readFileSync(path.join(d, e.name), 'utf8');
    }
  };
  walk(path.join(dataDir, 'wildcards'), '');
  return out;
}

// Electron's toasts can sit over the modal; clear them before each click
// (they are recorded when they appear).
async function click(a, sel) {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  await cards.click(a, sel);
  await cards.mouse(a, 'mouseMoved', { x: 5, y: 995 });
  await sleep(300);
}
const cat = id => `.promptkit-wildcard-category[data-category="${id}"]`;
const item = (c, name) =>
  `[...document.querySelectorAll('${cat(c)} .promptkit-wildcard-item')].find(i => i.querySelector('.wildcard-name').textContent === '${name}')`;
// Click a control of one list (lock, dice) through the page: the grid
// scrolls, so find it each time.
async function control(a, c, name, cls) {
  if (a.which === 'electron')
    await a.eval(`document.querySelectorAll('.notyf__toast').forEach(t => t.remove())`);
  await a.eval(`${item(c, name)}.querySelector('.${cls}').scrollIntoView({ block: 'center' })`);
  const p = await a.eval(`(() => {
    const r = ${item(c, name)}.querySelector('.${cls}').getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  })()`);
  await cards.mouse(a, 'mouseMoved', p);
  await cards.mouse(a, 'mousePressed', p);
  await cards.mouse(a, 'mouseReleased', p);
  // Off the button: whether each app has applied :hover (scale 1.1) by
  // the snapshot is timing.
  await cards.mouse(a, 'mouseMoved', { x: 5, y: 995 });
  await sleep(700); // past the 200 ms dice animation
}
// Each waits for the re-render (Dioxus updates the DOM asynchronously).
async function setValue(a, sel, v, ev = 'input') {
  await a.eval(`(() => {
    const el = document.querySelector(${JSON.stringify(sel)});
    el.value = ${JSON.stringify(v)};
    el.dispatchEvent(new Event(${JSON.stringify(ev)}, { bubbles: true }));
  })()`);
  await sleep(300);
}
async function setSection(a, c, name, v) {
  await a.eval(`(() => {
    const el = ${item(c, name)}.querySelector('.wildcard-section-selector');
    el.value = ${JSON.stringify(v)};
    el.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await sleep(300);
}
async function header(a, c) {
  await a.eval(`document.querySelector('${cat(c)} .header-content').scrollIntoView({ block: 'center' })`);
  await click(a, `${cat(c)} .header-content`);
}
async function shuffle(a, c) {
  await a.eval(`document.querySelector('${cat(c)} .category-randomize-btn').scrollIntoView({ block: 'center' })`);
  await click(a, `${cat(c)} .category-randomize-btn`);
  await sleep(400);
}

const STEPS = [
  ['open from the header', async a => { await click(a, '#promptKitBtn'); await sleep(800); }],
  ['fold the first category', a => header(a, 'art_style')],
  ['unfold zz_fixed', a => header(a, 'zz_fixed')],
  ['roll pose', a => control(a, 'zz_fixed', 'Pose', 'dice-button')],
  ['roll pose again', a => control(a, 'zz_fixed', 'Pose', 'dice-button')],
  ['roll mood', a => control(a, 'zz_fixed', 'Mood', 'dice-button')],
  ['mood to the top', a => setSection(a, 'zz_fixed', 'Mood', 'top')],
  ['roll again (duplicate)', a => control(a, 'zz_fixed', 'Again', 'dice-button')],
  ['again to the bottom', a => setSection(a, 'zz_fixed', 'Again', 'bottom')],
  ['lock pose', a => control(a, 'zz_fixed', 'Pose', 'wildcard-lock-btn')],
  ['roll locked pose', a => control(a, 'zz_fixed', 'Pose', 'dice-button')],
  ['shuffle zz_fixed', a => shuffle(a, 'zz_fixed')],
  ['shuffle the empty category', a => shuffle(a, 'empty_cat')],
  ['unlock pose', a => control(a, 'zz_fixed', 'Pose', 'wildcard-lock-btn')],
  ['fill the forms', async a => {
    await setValue(a, '#newProfileName', 'Mine');
    await setValue(a, '#newProfileDescription', 'Some words');
    await setValue(a, '#newProfilePositive', 'a, b');
    await setValue(a, '#promptKitSnippetName', 'Kept name');
    await setValue(a, '#promptKitSnippetFolder', 'Fixture', 'change');
  }],
  ['clear the profile form', a => click(a, '#clearProfileFormBtn')],
  ['clear all', a => click(a, '#promptKitClearBtn')],
  ['lock mood', a => control(a, 'zz_fixed', 'Mood', 'wildcard-lock-btn')],
  ['cancel', a => click(a, '#promptKitCancelBtn')],
  ['category added and removed, reopen', async a => {
    const w = path.join(a.dataDir, 'wildcards');
    fs.mkdirSync(path.join(w, 'new_cat'));
    fs.writeFileSync(path.join(w, 'new_cat', 'thing.txt'), 'lamp');
    fs.rmdirSync(path.join(w, 'empty_cat'));
    await click(a, '#openWildcardStudioBtn');
    await sleep(800);
  }],
  ['roll the new list', async a => {
    await header(a, 'new_cat');
    await control(a, 'new_cat', 'Thing', 'dice-button');
  }]
];

const STUDIO_KEEP = [...KEEP, 'data-style', 'data-category', 'readonly', 'selected'];
const noCss = n => {
  if (!n || typeof n !== 'object') return n;
  const { style, ...rest } = n;
  if (rest.children) rest.children = rest.children.map(noCss);
  return rest;
};
// Electron never loads a profile: compare the profile select's
// placeholder only (Rust's list is checked on its own below).
const placeholderOnly = n => {
  if (!n || typeof n !== 'object') return n;
  if (n.id === 'promptKitProfileSelect') return { ...n, children: n.children.slice(0, 1) };
  if (n.children) n.children = n.children.map(placeholderOnly);
  return n;
};
// readonly="" (Electron's markup) and readonly="true" (Dioxus) are the
// same attribute.
const sameBool = n => {
  if (!n || typeof n !== 'object') return n;
  if ('readonly' in n) n.readonly = 'present';
  if (n.children) n.children.forEach(sameBool);
  return n;
};
const CANON_STYLES = `document.querySelectorAll('#promptKitModal [style]').forEach(el => {
  const cs = getComputedStyle(el), names = [];
  for (let i = 0; i < el.style.length; i++) names.push(el.style.item(i));
  el.setAttribute('data-style', [...new Set(names)].sort().map(n => n + ': ' + cs.getPropertyValue(n)).join('; '));
})`;
const FIELDS = ['promptKitTopSection', 'promptKitMiddleSection', 'promptKitBottomSection',
  'promptKitPositiveOutput', 'newProfileName', 'newProfileDescription', 'newProfilePositive',
  'promptKitSnippetName', 'promptKitSnippetTags', 'promptKitSnippetFolder', 'promptKitProfileSelect'];

async function snap(app) {
  const open = await app.eval(`(() => {
    const m = document.getElementById('promptKitModal');
    return !!m && getComputedStyle(m).display !== 'none';
  })()`);
  if (!open) return { open };
  await app.eval(CANON_STYLES);
  return {
    open,
    modal: sameBool(placeholderOnly(noCss(await dom(app, '#promptKitModal', STUDIO_KEEP)))),
    fields: await app.eval(`${JSON.stringify(FIELDS)}.map(id => id + '=' + document.getElementById(id).value)`)
  };
}

// Rust alone: the profile list, a profile's terms in the prompt.
async function rustProfiles(fixture) {
  const a = await boot('rust', fixture);
  const out = [];
  try {
    await sleep(2500);
    await a.eval(`document.getElementById('promptKitBtn').click()`);
    await sleep(800);
    const options = await a.eval(`[...document.querySelectorAll('#promptKitProfileSelect option')].map(o => o.value + '|' + o.textContent)`);
    const want = ['|Select a profile...', 'parity|Parity Profile - For the check'];
    if (JSON.stringify(options) !== JSON.stringify(want)) out.push(`rust profiles ${JSON.stringify(options)}`);
    await setValue(a, '#promptKitProfileSelect', 'parity', 'change');
    await a.eval(`document.querySelector('${cat('zz_fixed')} .promptkit-wildcard-category-header').click()`);
    await sleep(300);
    await a.eval(`${item('zz_fixed', 'Pose')}.querySelector('.dice-button').click()`);
    await sleep(500);
    const top = await a.eval(`document.getElementById('promptKitTopSection').value`);
    const pos = await a.eval(`document.getElementById('promptKitPositiveOutput').value`);
    if (top !== 'high quality, Standing' || pos !== 'high quality, Standing')
      out.push(`rust profile prompt: top ${JSON.stringify(top)}, final ${JSON.stringify(pos)}`);
    console.log(`rust profiles: ${JSON.stringify(options)}; top ${JSON.stringify(top)}; final ${JSON.stringify(pos)}`);
  } finally {
    await a.close();
  }
  return out;
}

module.exports = { fixtureWildcards, header, control, setValue, setSection, snap, FIELDS };

if (require.main === module) (async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  fixtureWildcards(fixture);
  const before = readFiles(fixture);
  const out = [];
  let e, r;
  try {
    const opts = which => ({
      steps: STEPS.map(([n, f]) => [n, a => f(Object.assign(a, { which }))]),
      files: d => ({ board: readFiles(d), wildcards: wildcardFiles(d) }),
      snap
    });
    e = await cards.run('electron', fixture, opts('electron'));
    await e.close();
    r = await cards.run('rust', fixture, opts('rust'));
    await r.close();
    out.push(...(await rustProfiles(fixture)));
  } finally {
    removeDir(fixture);
  }
  for (let i = 0; i < e.snaps.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    console.log(`[${n}] ${es.open ? es.fields.slice(0, 4).join(' | ') : 'closed'} ${JSON.stringify(es.toasts)}`);
    if (es.open !== rs.open) { out.push(`[${n}] open: electron ${es.open}, rust ${rs.open}`); continue; }
    if (es.open) {
      out.push(...diff(es.modal, rs.modal, `[${n}] modal`));
      if (JSON.stringify(es.fields) !== JSON.stringify(rs.fields))
        out.push(`[${n}] fields:\n    electron: ${JSON.stringify(es.fields)}\n    rust:     ${JSON.stringify(rs.fields)}`);
    }
    if (JSON.stringify(es.toasts) !== JSON.stringify(rs.toasts))
      out.push(`[${n}] toasts:\n    electron: ${JSON.stringify(es.toasts)}\n    rust:     ${JSON.stringify(rs.toasts)}`);
  }
  // Wildcard files: the same in both (Electron's rewrite of the defaults
  // writes what was there).
  const [ew, rw] = [e.files.wildcards, r.files.wildcards];
  for (const k of [...new Set([...Object.keys(ew), ...Object.keys(rw)])].sort())
    if (ew[k] !== rw[k]) out.push(`wildcards/${k}: electron ${JSON.stringify(ew[k])}, rust ${JSON.stringify(rw[k])}`);
  // Electron re-saves the board files at startup (RUST_PORT_LOG.md);
  // Rust's must still be the fixture's.
  for (const k of [...new Set([...Object.keys(before), ...Object.keys(r.files.board)])].sort())
    if (before[k] !== r.files.board[k]) out.push(`file ${k}: rust changed it`);
  removeDir(e.userData);
  removeDir(r.userData);
  if (out.length) {
    console.log(out.join('\n'));
    console.log(`\nM4A DIFFERENT (${out.length})`);
    process.exit(1);
  }
  console.log('M4A IDENTICAL');
})().catch(err => {
  console.error(err);
  process.exit(1);
});

