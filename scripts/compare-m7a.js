#!/usr/bin/env node
// Rust port check (M7a): the empty board's right-click menu
// (showContextMenu in src/ui/menus/context.js, opened from
// src/events/eventListeners.js only when the click lands on #promptBoard
// itself or its placeholder). Both apps, each on its own copy of the
// compare-board fixture, get the same CDP mouse input:
//   right-click the empty board (menu markup), a left click elsewhere
//   (menu closes), Create New Snippet, Create from Clipboard with text and
//   with an empty clipboard, Create New Board, Add Reference Image (the
//   file dialog answered with a PNG: Electron's dialog stubbed in its main
//   process, Rust through PW_TEST_DIALOG_FILE), and right clicks on a card
//   and on the board name, which must not open it. Then the sidebar's
//   #sidebarExpandBtn (also missing until M7a), clicked twice.
// After each step: the main content, the menu, the open modal (with the
// textarea's value and selection) and the toasts.
//
//   node scripts/compare-m7a.js [dataDir]
//
// Sets the Windows clipboard. Needs the Rust app built first. Exits 1 on
// any difference.

const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const { click, mouse, run } = require('./compare-cards');
const { png, maskThumbs } = require('./compare-m3');

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'pw-m7a-'));
const ANSWER = path.join(tmp, 'answer.txt');
const PNG = path.join(tmp, 'm7a.png');
fs.writeFileSync(PNG, png([200, 40, 40], 32, 32));
fs.writeFileSync(ANSWER, '');

const ELECTRON_DIALOGS = `(() => {
  const { dialog } = require('electron');
  const fs = require('fs');
  const answer = () => fs.readFileSync(${JSON.stringify(ANSWER)}, 'utf8').trim();
  dialog.showOpenDialog = async () =>
    answer() ? { canceled: false, filePaths: answer().split(/\\r?\\n/) } : { canceled: true, filePaths: [] };
  return true;
})()`;

function clipboard(text) {
  execFileSync('powershell', ['-NoProfile', '-Command', text ? `Set-Clipboard -Value '${text}'` : 'Set-Clipboard -Value " "']);
}

// A point on the board where the board itself (or its placeholder) is hit,
// scanned from the top-left corner so the menu opens on screen.
const EMPTY = `(() => {
  const b = document.getElementById('promptBoard');
  const r = b.getBoundingClientRect();
  for (let y = r.top + 60; y < r.bottom; y += 25)
    for (let x = r.left + 30; x < r.right; x += 25) {
      const t = document.elementFromPoint(x, y);
      if (t === b || t?.classList.contains('board-placeholder')) return { x, y };
    }
  return null;
})()`;

async function rightClick(app, p) {
  await mouse(app, 'mouseMoved', p);
  await mouse(app, 'mousePressed', p, 'right');
  await mouse(app, 'mouseReleased', p, 'right');
  await sleep(600);
}

// Click `sel` only when it is on screen (a step that failed to open it
// shows in that step's snapshot instead).
const clickIfShown = async (a, sel) => {
  if (await a.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); return !!e && e.offsetParent !== null; })()`))
    await click(a, sel);
};

const openMenu = async a => rightClick(a, await a.eval(EMPTY));
const item = (a, text) => click(a, '#contextMenu .context-menu-item', text);

const SNAP_MODAL = `(() => {
  const shown = id => {
    const m = document.getElementById(id);
    return m && getComputedStyle(m).display !== 'none' ? m : null;
  };
  const s = shown('snippetModal');
  const b = shown('boardModal');
  const t = document.getElementById('snippetTextInput');
  return {
    snippet: s && {
      title: document.getElementById('snippetModalTitle')?.textContent.trim(),
      text: t.value,
      selected: [t.selectionStart, t.selectionEnd],
      focused: document.activeElement === t,
      tags: document.getElementById('snippetTagsInput').value,
      folder: document.getElementById('snippetFolderSelect').value,
      button: document.getElementById('createSnippetConfirmBtn').textContent.trim()
    },
    board: !!b
  };
})()`;

const snap = async a => ({
  menu: (await a.eval(`!!document.getElementById('contextMenu')`)) ? await dom(a, '#contextMenu', KEEP) : null,
  modal: await a.eval(SNAP_MODAL),
  sidebar: {
    class: await a.eval(`document.querySelector('.sidebar').className`),
    width: await a.eval(`Math.round(document.querySelector('.sidebar').getBoundingClientRect().width)`),
    button: await dom(a, '#sidebarExpandBtn', KEEP)
  }
});

const STEPS = [
  ['right-click empty board', openMenu],
  ['left click closes it', async a => {
    const p = await a.eval(EMPTY);
    await mouse(a, 'mouseMoved', p);
    await mouse(a, 'mousePressed', p);
    await mouse(a, 'mouseReleased', p);
    await sleep(600);
  }],
  ['Create New Snippet', async a => {
    await openMenu(a);
    await item(a, 'Create New Snippet');
  }],
  ['cancel', a => clickIfShown(a, '#cancelSnippetBtn')],
  ['Create from Clipboard', async a => {
    clipboard('m7a clipboard text');
    await openMenu(a);
    await item(a, 'Create from Clipboard');
    await sleep(400);
  }],
  ['cancel 2', a => clickIfShown(a, '#cancelSnippetBtn')],
  ['Create from Clipboard, empty', async a => {
    clipboard('');
    await openMenu(a);
    await item(a, 'Create from Clipboard');
    await sleep(400);
  }],
  ['Create New Board', async a => {
    await openMenu(a);
    await item(a, 'Create New Board');
  }],
  ['cancel board', a => clickIfShown(a, '#cancelBoardBtn')],
  ['Add Reference Image', async a => {
    fs.writeFileSync(ANSWER, PNG);
    await openMenu(a);
    await item(a, 'Add Reference Image');
    await sleep(1500);
    fs.writeFileSync(ANSWER, '');
  }],
  ['right-click a card', async a => {
    await rightClick(a, await a.eval(`(() => {
      const r = document.querySelector('#promptBoard .board-card .card-content').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`));
  }],
  ['Escape/close', async a => {
    await a.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
    await a.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
    const p = await a.eval(EMPTY);
    await mouse(a, 'mousePressed', p);
    await mouse(a, 'mouseReleased', p);
    await sleep(600);
  }],
  ['right-click board name', async a => {
    const has = await a.eval(`!!document.querySelector('.board-name-display')`);
    if (has) await click(a, '.board-name-display', null, 'right');
  }],
  ['expand sidebar', async a => {
    await click(a, '#sidebarExpandBtn');
    await sleep(500); // its width transition
  }],
  ['collapse sidebar', async a => {
    await click(a, '#sidebarExpandBtn');
    await sleep(500);
  }]
];

// Image ids, timestamps and thumbnail bytes differ by run.
const mask = node =>
  JSON.parse(
    JSON.stringify(maskThumbs(node))
      .replace(/img-\d+-[a-z0-9]+/g, 'img-<id>')
      .replace(/\d{13}/g, '<ms>')
  );

const same = (a, b, where) =>
  JSON.stringify(a) === JSON.stringify(b) ? [] : [`${where}: electron ${JSON.stringify(a)} / rust ${JSON.stringify(b)}`];

(async () => {
  const src = process.argv[2] || DEFAULT_DATA;
  const out = [];
  const results = {};
  for (const which of ['electron', 'rust']) {
    const fixture = makeFixture(src, { file: true, orphan: false });
    let app;
    try {
      app = await run(which, fixture, {
        steps: STEPS,
        files: () => null,
        snap,
        boot: which === 'electron' ? { inspectMain: true } : { env: { PW_TEST_DIALOG_FILE: ANSWER } },
        setup: async a => {
          if (which === 'electron') await a.main(ELECTRON_DIALOGS);
        }
      });
      results[which] = app;
    } finally {
      await app?.close();
      removeDir(fixture);
    }
  }
  const [e, r] = [results.electron, results.rust];
  out.push(...diff(mask(e.start), mask(r.start), '[start] main'));
  for (let i = 0; i < STEPS.length; i++) {
    const [es, rs] = [e.snaps[i], r.snaps[i]];
    const n = es.name;
    const d = [
      ...diff(mask(es.main), mask(rs.main), `[${n}] main`),
      ...(es.menu && rs.menu ? diff(es.menu, rs.menu, `[${n}] menu`) : same(es.menu, rs.menu, `[${n}] menu`)),
      ...same(es.modal, rs.modal, `[${n}] modal`),
      ...same(es.toasts, rs.toasts, `[${n}] toasts`),
      ...same(es.sidebar, rs.sidebar, `[${n}] sidebar`)
    ];
    out.push(`${n}: ${d.length ? 'DIFFERS' : 'same'}  menu=${!!rs.menu} modal=${JSON.stringify(rs.modal)} toasts=${JSON.stringify(rs.toasts)} sidebar=${rs.sidebar.class} ${rs.sidebar.width}px`);
    for (const x of d) out.push(`  ${x}`);
  }
  removeDir(tmp);
  console.log(out.join('\n'));
  const bad = out.some(l => /DIFFERS|^\[start\]/.test(l));
  console.log(bad ? 'M7A DIFFERENT' : 'M7A IDENTICAL');
  process.exit(bad ? 1 : 0);
})().catch(err => {
  console.error(err);
  process.exit(1);
});
