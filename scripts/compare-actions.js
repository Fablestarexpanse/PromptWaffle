#!/usr/bin/env node
// Rust port check: run the same user actions in the Electron app and the Rust
// app, each on its own copy of a data folder, then compare what each wrote to
// disk, the toasts each showed, and the sidebar each ends on.
//
//   node scripts/compare-actions.js [dataDir]
//
// Actions are driven by element id, so both apps must keep Electron's ids.
// Needs the Rust app built first (cargo build --manifest-path rust/Cargo.toml).
// Exits 1 on any difference.
//
// Each app runs four times on its folder: session 1 creates; session 2
// edits and deletes; session 3 searches, sorts and toggles; session 4 only
// reads the sidebar. Electron keeps a "snippets/"
// prefix on paths it created this session, so its edit and delete miss the
// file until a restart; the Rust app does not have that bug (see
// docs/RUST_PORT_LOG.md), and the restart compares the two fairly.
//
// Left out on purpose, other Electron bugs the Rust app fixes: Duplicate
// ("coming soon") and folder delete. Board files and the "Card added to
// board" toast are skipped: Electron's createSnippet also drops a card on
// the active board, which comes with boards in M2.

const fs = require('fs');
const path = require('path');
const {
  boot,
  sidebar,
  diff,
  sleep,
  removeDir,
  DEFAULT_DATA
} = require('./lib/pw-cdp');

// Toasts from features not ported yet: the board card createSnippet adds
// (M2), and Electron's tutorial, which sometimes finishes on its own timer.
const SKIP_TOASTS = [
  'Card added to board successfully',
  'Tutorial completed! Welcome to PromptWaffle!'
];

// Snippet files named after this time were made by this run.
const START = Date.now();

// In-page helpers, the same for both apps.
const HELPERS = `(() => {
  window.__toasts = [];
  new MutationObserver(ms => {
    for (const m of ms) for (const n of m.addedNodes) {
      if (n.nodeType !== 1) continue;
      for (const t of [n, ...n.querySelectorAll('.notyf__message')])
        if (t.classList && t.classList.contains('notyf__message')) __toasts.push(t.textContent.trim());
    }
  }).observe(document.body, { childList: true, subtree: true });
  const pause = ms => new Promise(r => setTimeout(r, ms));
  const visible = el => el && el.offsetParent !== null;
  const wait = async find => {
    for (const t = Date.now(); Date.now() - t < 5000; await pause(100)) {
      const el = find();
      if (visible(el)) return el;
    }
    throw new Error('not found: ' + find);
  };
  const byText = (sel, inner, text) => () =>
    [...document.querySelectorAll(sel)].find(e => {
      const t = inner ? e.querySelector(inner) : e;
      return t && t.textContent.trim() === text;
    });
  window.__pw = {
    click: async sel => (await wait(() => document.querySelector(sel))).click(),
    type: async (sel, v) => {
      const el = await wait(() => document.querySelector(sel));
      el.focus();
      el.value = v;
      el.dispatchEvent(new Event('input', { bubbles: true }));
    },
    select: async (sel, v) => {
      const el = await wait(() => document.querySelector(sel));
      el.value = v;
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return el.value;
    },
    folder: name => wait(byText('.folder', '.folder-header-left span', name)),
    open: async name => {
      const f = await __pw.folder(name);
      if (f.classList.contains('collapsed')) f.querySelector('.folder-header-left').click();
    },
    folderAction: async (name, title) =>
      (await __pw.folder(name)).querySelector('.folder-header [title="' + title + '"]').click(),
    snippetMenu: async (text, label) => {
      const el = await wait(byText('.snippet-item', '.snippet-text', text));
      const r = el.getBoundingClientRect();
      el.dispatchEvent(new MouseEvent('contextmenu', {
        bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5
      }));
      (await wait(byText('.context-menu-item', null, label))).click();
    }
  };
  return true;
})()`;

// [description, in-page expression]; session 1, then a restart, then 2.
const SESSION_1 = [
  ['open Create Folder', `__pw.click('#newFolderBtn')`],
  ['name it', `__pw.type('#folderNameInput', 'Parity Folder')`],
  ['create folder', `__pw.click('#createFolderConfirmBtn')`],
  ['open Create Snippet', `__pw.click('#newSnippetBtn')`],
  [
    'root snippet text',
    `__pw.type('#snippetTextInput', 'parity root snippet')`
  ],
  ['root snippet tags', `__pw.type('#snippetTagsInput', 'alpha, beta')`],
  ['folder: root', `__pw.select('#snippetFolderSelect', '')`],
  ['create root snippet', `__pw.click('#createSnippetConfirmBtn')`],
  ['open Create Snippet', `__pw.click('#newSnippetBtn')`],
  [
    'folder snippet text',
    `__pw.type('#snippetTextInput', 'parity folder snippet')`
  ],
  ['folder snippet tags', `__pw.type('#snippetTagsInput', 'gamma')`],
  [
    'folder: Parity Folder',
    `__pw.select('#snippetFolderSelect', 'Parity Folder')`
  ],
  ['create folder snippet', `__pw.click('#createSnippetConfirmBtn')`],
  ['expand Parity Folder', `__pw.open('Parity Folder')`],
  ['New subfolder', `__pw.folderAction('Parity Folder', 'New subfolder')`],
  ['name it', `__pw.type('#newFolderNameInput', 'Sub')`],
  ['create subfolder', `__pw.click('#createInlineFolderBtn')`]
];
const SESSION_2 = [
  ['expand Parity Folder', `__pw.open('Parity Folder')`],
  ['Edit Snippet', `__pw.snippetMenu('parity folder snippet', 'Edit Snippet')`],
  [
    'new text',
    `__pw.type('#editSnippetTextInput', 'parity folder snippet, edited')`
  ],
  ['new tags', `__pw.type('#editSnippetTagsInput', 'gamma, delta')`],
  ['save', `__pw.click('#saveEditedSnippetBtn')`],
  [
    'Delete Snippet',
    `__pw.snippetMenu('parity root snippet', 'Delete Snippet')`
  ],
  ['confirm delete', `__pw.click('#confirmationConfirm')`],
  // Parity Folder is open: this closes every folder, so session 3 starts
  // the same in both apps (the Rust app saves open folders, Electron not).
  ['toggle all (close)', `__pw.click('#collapseAllBtn')`]
];
// A fresh session: Electron's sidebar text is stale after an edit until a
// restart, and a search that hides open folders makes it forget them, so
// all folders start closed. Snapshots ('@name') compare mid-session.
const SESSION_3 = [
  ['search', `__pw.type('#tagSearchInput', 'gamma')`],
  ['@search "gamma"'],
  ['search no match', `__pw.type('#tagSearchInput', 'zzzz-no-match')`],
  ['@search no match'],
  ['clear search', `__pw.click('#clearSearchBtn')`],
  ['@search cleared'],
  ['open Sort', `__pw.click('#sortBtn')`],
  ['@sort menu open'],
  [
    'Z to A',
    `__pw.click('#sortMenu a[data-sort="name"][data-direction="desc"]')`
  ],
  ['@sorted Z to A'],
  ['open Sort', `__pw.click('#sortBtn')`],
  [
    'A to Z',
    `__pw.click('#sortMenu a[data-sort="name"][data-direction="asc"]')`
  ],
  ['toggle all', `__pw.click('#collapseAllBtn')`],
  ['@toggled once'],
  ['toggle all', `__pw.click('#collapseAllBtn')`],
  ['@toggled twice']
];

// Header bits a snapshot compares besides the sidebar. Not the sort menu's
// position: that is layout, not behaviour.
const HEADER = `JSON.stringify({
  search: document.querySelector('#tagSearchInput').value,
  clearButton: document.querySelector('#clearSearchBtn').style.display,
  sortMenu: document.querySelector('#sortMenu').style.display,
  toggleTitle: document.querySelector('#collapseAllBtn').title
})`;

// What the page shows, for a failed step's message.
const STATE = `JSON.stringify({
  folders: [...document.querySelectorAll('.folder')].map(f => f.dataset.path + (f.classList.contains('collapsed') ? ' (closed)' : '')),
  snippets: [...document.querySelectorAll('.snippet-item')].filter(e => e.offsetParent).map(e => e.dataset.path + ': ' + e.querySelector('.snippet-text').textContent.trim().slice(0, 40)),
  modals: [...document.querySelectorAll('.modal')].filter(e => e.offsetParent).map(e => e.id),
  toasts: window.__toasts
})`;

/**
 * snippets/ as { relPath: normalised text | '<dir>' }, boards skipped. Files
 * not in `before` (a set of relPaths) are new: their snippet_<ms> names and
 * times are masked.
 */
function readSnippets(dataDir, before = null) {
  const root = path.join(dataDir, 'snippets');
  const out = {};
  const walk = dir => {
    for (const d of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, d.name);
      const real = path.relative(root, full).split(path.sep).join('/');
      const isNew = before && !before.has(real);
      const rel = isNew ? real.replace(/snippet_\d+/g, 'snippet_<ms>') : real;
      if (d.isDirectory()) {
        out[rel + '/'] = '<dir>';
        walk(full);
      } else if (d.name.endsWith('.json')) {
        const text = fs.readFileSync(full, 'utf8');
        let v;
        try {
          v = JSON.parse(text);
        } catch {
          out[rel] = text;
          continue;
        }
        if (Array.isArray(v.cards)) continue; // board
        // New files: time-dependent values masked, so key order and
        // formatting still count.
        out[rel] = !isNew
          ? text
          : text
              .replace(/"(id|created|modified)": ("[^"]*"|\d+)/g, '"$1": "<t>"')
              .replace(/snippet_\d+/g, 'snippet_<ms>');
      } else {
        out[rel] = fs.readFileSync(full, 'utf8');
      }
    }
  };
  walk(root);
  return out;
}

/**
 * Sidebar masks: board text changes with Electron's extra card (M2); new
 * snippet file names; and the chevron's class, which Electron's
 * feather.replace leaves holding both chevrons after a toggle.
 */
function mask(n) {
  if (n.class === 'board-info') return { ...n, children: [{ text: '<info>' }] };
  const m = { ...n };
  for (const k of ['id', 'data-path'])
    if (m[k])
      m[k] = m[k].replace(/snippet_(\d+)/g, (all, ms) =>
        +ms >= START ? 'snippet_<ms>' : all
      );
  if (m.tag === 'svg' && /collapse-icon/.test(m.class))
    m.class = 'collapse-icon';
  if (m.children) m.children = m.children.map(mask);
  return m;
}

async function session(which, data, opts, steps) {
  const app = await boot(which, data, { ...opts, keep: true });
  try {
    await app.eval(HELPERS);
    const snaps = {};
    for (const [what, expr] of steps) {
      if (what.startsWith('@')) {
        snaps[what] = {
          header: JSON.parse(await app.eval(HEADER)),
          sidebar: mask(await sidebar(app))
        };
        continue;
      }
      try {
        await app.eval(expr);
      } catch (err) {
        const state = await app.eval(STATE).catch(() => '?');
        throw new Error(
          `${which}: step "${what}" failed: ${err.message.split('\n')[0]}\n  page: ${state}`
        );
      }
      await sleep(700);
    }
    await sleep(1000);
    return {
      app,
      snaps,
      toasts: (await app.eval('__toasts'))
        .filter(t => !SKIP_TOASTS.includes(t))
        .map(t => t.replace(/snippet_\d+/g, 'snippet_<ms>')),
      sidebar: mask(await sidebar(app))
    };
  } finally {
    await app.close();
  }
}

async function run(which, data, before) {
  const s1 = await session(which, data, {}, SESSION_1);
  const userData = s1.app.userData;
  try {
    const s2 = await session(which, data, { userData }, SESSION_2);
    const s3 = await session(which, data, { userData }, SESSION_3);
    // The sidebar as a fresh launch shows it.
    const s4 = await session(which, data, { userData }, []);
    return {
      files: readSnippets(s2.app.dataDir, before),
      toasts: [
        ...s1.toasts,
        '(restart)',
        ...s2.toasts,
        '(restart)',
        ...s3.toasts
      ],
      sidebar: s4.sidebar,
      snaps: s3.snaps
    };
  } finally {
    removeDir(userData);
  }
}

(async () => {
  const data = process.argv[2] || DEFAULT_DATA;
  const before = new Set(Object.keys(readSnippets(data)));
  const e = await run('electron', data, before);
  const r = await run('rust', data, before);
  const out = [];
  const keys = [
    ...new Set([...Object.keys(e.files), ...Object.keys(r.files)])
  ].sort();
  for (const k of keys) {
    if (e.files[k] !== r.files[k])
      out.push(
        `file ${k}:\n    electron: ${JSON.stringify(e.files[k])}\n    rust:     ${JSON.stringify(r.files[k])}`
      );
  }
  if (JSON.stringify(e.toasts) !== JSON.stringify(r.toasts))
    out.push(
      `toasts:\n    electron: ${JSON.stringify(e.toasts)}\n    rust:     ${JSON.stringify(r.toasts)}`
    );
  for (const name of Object.keys(e.snaps)) {
    const a = e.snaps[name];
    const b = r.snaps[name];
    if (JSON.stringify(a.header) !== JSON.stringify(b.header))
      out.push(
        `${name} header:
    electron: ${JSON.stringify(a.header)}
    rust:     ${JSON.stringify(b.header)}`
      );
    diff(a.sidebar, b.sidebar, `${name} #foldersContainer`, out);
  }
  diff(e.sidebar, r.sidebar, '#foldersContainer', out);
  console.log(
    `${SESSION_1.length + SESSION_2.length + SESSION_3.length} steps (${Object.keys(r.snaps).length} snapshots); ${keys.length} files; toasts: ${JSON.stringify(r.toasts)}`
  );
  if (out.length) {
    console.error(`ACTIONS DIFFER (${out.length}):\n  ${out.join('\n  ')}`);
    process.exit(1);
  }
  console.log('ACTIONS IDENTICAL');
})().catch(err => {
  console.error(err.message);
  process.exit(1);
});
