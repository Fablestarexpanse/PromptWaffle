#!/usr/bin/env node
// Rust port check (M2): the board view. Builds a fixture from a copy of a
// data folder (a board with cards of every kind put first in app-state, plus
// its snippets), boots Electron and the Rust app on copies of it, and diffs
// what each renders in main.main-content. Also saves a screenshot of each at
// the same viewport for a side-by-side look.
//
//   node scripts/compare-board.js [dataDir] [--shots dir]
//
// dataDir defaults to the real %APPDATA%\promptwaffle\data\prompt-waffle; it
// is only copied. Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const os = require('os');
const path = require('path');
const {
  boot,
  dom,
  screenshot,
  diff,
  count,
  removeDir,
  DEFAULT_DATA
} = require('./lib/pw-cdp');

const KEEP = [
  'class',
  'id',
  'title',
  'draggable',
  'data-text',
  'contenteditable',
  'spellcheck',
  'value',
  'placeholder',
  'type',
  'for',
  'min',
  'max',
  'step',
  'rows'
];

const SNIPPETS = {
  'Fixture/tagged.json': {
    text: 'a castle on a hill & <b>moat</b>',
    tags: ['red', 'blue', 'green']
  },
  'Fixture/plain.json': { text: 'first line\nsecond line', tags: [] },
  'Fixture/old-tags.json': { text: 'tags as a string', tags: 'old, style' },
  'Fixture/empty.json': { text: '', tags: ['empty'] },
  'Fixture/Deep/nested.json': {
    text: 'nested snippet with a fairly long text that has to wrap inside a narrow card',
    tags: ['deep']
  }
};

const card = (id, snippetPath, x, y, width, height, extra = {}) => ({
  id,
  snippetPath,
  x,
  y,
  width,
  height,
  locked: false,
  color: '#8E44AD',
  ...extra
});

const FIXTURE_BOARD = {
  id: 'board-fixture',
  name: 'Fixture & <Board>',
  tags: ['scene', 'a&b'],
  cards: [
    card('card-a', 'Fixture/tagged.json', 120, 140, 300, 130, {
      color: '#E74C3C'
    }),
    card('card-b', 'Fixture/plain.json', 460, 120, 200, 110, {
      locked: true
    }),
    card('card-c', 'Fixture\\old-tags.json', 700, 150, 260, 90, {
      color: ''
    }),
    card('card-d', 'Fixture/empty.json', 120, 320, 220, 100, {
      color: '#2ECC71'
    }),
    card('card-e', 'Fixture/Deep/nested.json', 400, 330, 180, 160, {
      customText: 'custom text wins'
    }),
    card('card-f', 'Start Here/default_space.json', 640, 330, 320, 120, {
      color: '#3498DB'
    }),
    card('card-g', 'Fixture/missing.json', 50, 50, 200, 100)
  ],
  groups: [],
  images: [],
  createdAt: '2026-12-03T00:00:00.000Z',
  modifiedAt: '2026-12-03T00:00:00.000Z'
};

/**
 * A copy of `src` with the fixture board first in app-state.json. With
 * `file`, the board also gets a board file (so saves write one); with
 * `orphan: false`, no card points at a missing snippet (Electron deletes
 * those at startup, Rust keeps them, so saved files would differ).
 */
function makeFixture(src, { file = false, orphan = true } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pw-fixture-'));
  fs.cpSync(src, dir, { recursive: true });
  for (const [rel, s] of Object.entries(SNIPPETS)) {
    const p = path.join(dir, 'snippets', rel);
    fs.mkdirSync(path.dirname(p), { recursive: true });
    fs.writeFileSync(
      p,
      JSON.stringify({ id: rel, created: 0, modified: 0, ...s }, null, 2)
    );
  }
  const board = {
    ...FIXTURE_BOARD,
    cards: FIXTURE_BOARD.cards.filter(c => orphan || c.id !== 'card-g')
  };
  if (file)
    fs.writeFileSync(
      path.join(dir, 'snippets', 'Fixture', 'fixture_board.json'),
      JSON.stringify(board, null, 2)
    );
  const statePath = path.join(dir, 'boards', 'app-state.json');
  const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
  state.boards = [board, ...(state.boards || [])];
  state.settings = {
    ...state.settings,
    showCardColors: true,
    showCompiledColors: true,
    // Electron never restores these (restoreUIState is never called), so
    // leave them at "nothing to restore" for a like-for-like render.
    boardBackgroundColor: null
  };
  state.uiState = { ...state.uiState, compiledPromptExpanded: false };
  fs.writeFileSync(statePath, JSON.stringify(state, null, 2));
  return dir;
}

async function dump(which, data, shots) {
  const app = await boot(which, data);
  try {
    const tree = await dom(app, 'main.main-content', KEEP);
    if (shots) {
      // Electron's first-run tutorial covers the page (fresh profile).
      await app.eval(`[...document.querySelectorAll('button')]
        .find(b => b.textContent.trim() === 'Skip Tutorial')?.click()`);
      await screenshot(app, path.join(shots, `${which}.png`));
    }
    return tree;
  } finally {
    await app.close();
  }
}

module.exports = { makeFixture, KEEP };
if (require.main !== module) return;

(async () => {
  const args = process.argv.slice(2);
  const si = args.indexOf('--shots');
  const shots = si >= 0 ? args.splice(si, 2)[1] : null;
  if (shots) fs.mkdirSync(shots, { recursive: true });
  const fixture = makeFixture(args[0] || DEFAULT_DATA);
  try {
    const e = await dump('electron', fixture, shots);
    const r = await dump('rust', fixture, shots);
    console.log(`electron: ${count(e)} nodes, rust: ${count(r)} nodes`);
    const out = diff(e, r, 'main');
    if (out.length) {
      console.error(
        `BOARD DIFFERS (${out.length}${out.length >= 20 ? '+' : ''}):\n  ${out.join('\n  ')}`
      );
      process.exitCode = 1;
    } else {
      console.log('BOARD IDENTICAL');
    }
  } finally {
    removeDir(fixture);
  }
})().catch(err => {
  console.error(err.message);
  process.exit(1);
});
