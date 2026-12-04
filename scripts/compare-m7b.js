#!/usr/bin/env node
// Rust port check (M7b): the first-run tour (src/tutorial.js) and its
// shortcuts. Each app starts on a copy of the compare-board fixture with
// `tutorial.tutorialShown` false and a fresh profile (Electron also keeps
// the flag in localStorage), so both show the tour 1 s after start.
//   A. Next, Previous, ArrowRight, ArrowLeft, Enter, Next to the last step
//      (button "Finish"), Finish; then a restart on the same folder: no tour.
//   B. Escape closes it; Ctrl+Shift+T resets it; a restart on the same
//      folder (Rust must show the tour again).
//   C. A click on the backdrop closes it.
// After each step: the tour's state (title, text, image, progress, button
// states) and the toasts. Ctrl+Shift+U is checked in Rust only (Electron's
// goes to the old GitHub version checker): with PW_UPDATE_BASE on a closed
// port it must toast "Update check failed".
//
//   node scripts/compare-m7b.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const path = require('path');
const { boot, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture } = require('./compare-board');
const { TOASTS, click, mouse } = require('./compare-cards');

const DEAD = 'http://127.0.0.1:9';

function fixture() {
  const dir = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const p = path.join(dir, 'boards', 'app-state.json');
  const s = JSON.parse(fs.readFileSync(p, 'utf8'));
  s.tutorial = { tutorialShown: false, currentTutorialStep: 0 };
  fs.writeFileSync(p, JSON.stringify(s, null, 2));
  return dir;
}

const TOUR = `(() => {
  const o = document.getElementById('tutorialOverlay');
  if (!o || getComputedStyle(o).display === 'none') return null;
  const $ = id => document.getElementById(id);
  return {
    title: $('tutorialTitle').textContent.trim(),
    text: $('tutorialDescription').textContent.trim(),
    image: $('tutorialImage').getAttribute('src').slice(0, 80),
    alt: $('tutorialImage').alt,
    progress: $('tutorialProgress').textContent.trim(),
    prevDisabled: $('tutorialPrevBtn').disabled,
    next: $('tutorialNextBtn').textContent.trim(),
    skip: $('tutorialSkipBtn').textContent.trim()
  };
})()`;

async function key(a, k, code, vk, modifiers = 0) {
  for (const type of ['keyDown', 'keyUp'])
    await a.send('Input.dispatchKeyEvent', { type, key: k, code, windowsVirtualKeyCode: vk, modifiers });
  await sleep(500);
}
const CTRL_SHIFT = 2 | 8;

const snap = async a => ({ tour: await a.eval(TOUR) });

// compare-cards' run() is not used: its ready() clicks Skip Tutorial,
// which closes Electron's tour (already up by then). Wait for the tour.
const waitTour = async a => {
  for (let i = 0; i < 20 && !(await a.eval(TOUR)); i++) await sleep(250);
};

// Electron's loading screen fades over 0.5 s and blocks clicks until then.
async function loaded(a) {
  for (let i = 0; i < 50; i++) {
    const done = await a.eval(`(() => {
      const l = document.getElementById('loadingScreen');
      if (!l) return true;
      if (!l.classList.contains('hidden')) return false;
      l.style.transition = 'none';
      return getComputedStyle(l).visibility === 'hidden';
    })()`);
    if (done) return;
    await sleep(200);
  }
}

const RUNS = {
  A: [
    ['start', waitTour],
    ['Next', a => click(a, '#tutorialNextBtn')],
    ['Previous', a => click(a, '#tutorialPrevBtn')],
    ['ArrowRight', a => key(a, 'ArrowRight', 'ArrowRight', 39)],
    ['ArrowLeft', a => key(a, 'ArrowLeft', 'ArrowLeft', 37)],
    ['Enter', a => key(a, 'Enter', 'Enter', 13)],
    ['Next to the last', async a => {
      for (let i = 0; i < 7; i++) await click(a, '#tutorialNextBtn');
    }],
    ['Finish', a => click(a, '#tutorialNextBtn')]
  ],
  B: [
    ['start', waitTour],
    ['Escape', a => key(a, 'Escape', 'Escape', 27)],
    ['Ctrl+Shift+T', a => key(a, 'T', 'KeyT', 84, CTRL_SHIFT)]
  ],
  C: [
    ['start', waitTour],
    ['backdrop click', async a => {
      const p = await a.eval(`(() => {
        const c = document.querySelector('.tutorial-container').getBoundingClientRect();
        return { x: Math.max(5, c.left / 2), y: c.top + 20 };
      })()`);
      await mouse(a, 'mouseMoved', p);
      await mouse(a, 'mousePressed', p);
      await mouse(a, 'mouseReleased', p);
      await sleep(600);
    }]
  ]
};

// Restart on the same folder: is the tour shown 2.5 s after start?
const RESTART = [['restart', a => sleep(2500)]];

const same = (a, b, where) =>
  JSON.stringify(a) === JSON.stringify(b) ? [] : [`${where}: electron ${JSON.stringify(a)} / rust ${JSON.stringify(b)}`];

async function go(which, name, steps, dir, userData, env = {}) {
  const a = await boot(which, dir, { keep: true, env, ...(userData ? { userData } : {}) });
  try {
    await a.send('Emulation.setDeviceMetricsOverride', { width: 1800, height: 1000, deviceScaleFactor: 1, mobile: false });
    await loaded(a);
    await a.eval(TOASTS);
    const snaps = [];
    for (const [n, step] of steps) {
      await a.eval('window.__toasts.length = 0');
      await step(a);
      snaps.push({ name: n, toasts: await a.eval('window.__toasts.slice()'), ...(await snap(a)) });
    }
    await sleep(1000);
    return { snaps, userData: a.userData };
  } finally {
    await a.close();
  }
}

(async () => {
  const out = [];
  const rows = {};
  for (const which of ['electron', 'rust']) {
    const env = which === 'rust' ? { PW_UPDATE_BASE: DEAD } : {};
    for (const name of ['A', 'B', 'C']) {
      const dir = fixture();
      try {
        const first = await go(which, name, RUNS[name], dir, null, env);
        rows[`${which}${name}`] = first.snaps;
        if (name !== 'C') {
          // Before the restart: a tour shown then sets the flag again.
          const f = path.join(first.userData, 'data', 'prompt-waffle', 'boards', 'app-state.json');
          rows[`${which}${name}file`] = JSON.parse(fs.readFileSync(f, 'utf8')).tutorial;
          const again = await go(which, name, RESTART, dir, first.userData, env);
          rows[`${which}${name}restart`] = again.snaps;
        }
        removeDir(first.userData);
      } finally {
        removeDir(dir);
      }
    }
  }
  for (const name of ['A', 'B', 'C', 'Arestart']) {
    const [e, r] = [rows[`electron${name}`], rows[`rust${name}`]];
    for (let i = 0; i < e.length; i++) {
      const n = `${name}: ${e[i].name}`;
      // The reset toast differs on purpose; checked below.
      const toasts = n === 'B: Ctrl+Shift+T' ? [] : same(e[i].toasts, r[i].toasts, `[${n}] toasts`);
      const d = [...same(e[i].tour, r[i].tour, `[${n}] tour`), ...toasts];
      out.push(`${n}: ${d.length ? 'DIFFERS' : 'same'}  tour=${r[i].tour ? r[i].tour.progress + ' ' + r[i].tour.next : 'closed'} toasts=${JSON.stringify(r[i].toasts)}`);
      out.push(...d.map(x => `  ${x}`));
    }
  }
  // Ctrl+Shift+T: the toast text differs on purpose (Electron says to
  // refresh, which its window cannot do); Rust must save the flag cleared
  // and show the tour at the next start.
  const [eT, rT] = [rows.electronB[2], rows.rustB[2]];
  out.push(`B: Ctrl+Shift+T toast: electron ${JSON.stringify(eT.toasts)} / rust ${JSON.stringify(rT.toasts)}`);
  out.push(`A: rust app-state tutorial after the tour: ${JSON.stringify(rows.rustAfile)} ${rows.rustAfile?.tutorialShown === true ? 'ok' : 'WRONG'}`);
  const rFile = rows.rustBfile;
  out.push(`B: rust app-state tutorial after reset: ${JSON.stringify(rFile)} ${rFile?.tutorialShown === false ? 'ok' : 'WRONG'}`);
  const rAfter = rows.rustBrestart[0].tour;
  const eAfter = rows.electronBrestart[0].tour;
  out.push(`B: restart after reset: rust ${rAfter ? 'shows the tour: ok' : 'no tour: WRONG'}; electron ${eAfter ? 'shows it' : 'no tour (its reset does not survive a restart)'}`);
  if (JSON.stringify(rT.toasts) !== JSON.stringify(['Tutorial reset! Restart the app to see it again.'])) out.push('B: rust reset toast WRONG');

  // Ctrl+Shift+U, Rust only.
  {
    const dir = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
    try {
      const r = await go('rust', 'U', [['Ctrl+Shift+U', async a => {
        await key(a, 'U', 'KeyU', 85, CTRL_SHIFT);
        await sleep(2000);
      }]], dir, null, { PW_UPDATE_BASE: DEAD });
      const t = r.snaps[0].toasts;
      out.push(`U: rust toasts ${JSON.stringify(t)} ${t.some(x => x.startsWith('Update check failed')) ? 'ok' : 'WRONG'}`);
      removeDir(r.userData);
    } finally {
      removeDir(dir);
    }
  }

  console.log(out.join('\n'));
  const bad = out.some(l => /DIFFERS|WRONG/.test(l));
  console.log(bad ? 'M7B DIFFERENT' : 'M7B IDENTICAL');
  process.exit(bad ? 1 : 0);
})().catch(err => {
  console.error(err);
  process.exit(1);
});
