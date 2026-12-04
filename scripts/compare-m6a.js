#!/usr/bin/env node
// Rust port check (M6a): Export Data, Import Data, Verify Backup and the
// sidebar logo block that holds them.
//
// Native file dialogs are out of CDP's reach, so both apps answer them
// from a file the script writes before each click: Electron's
// dialog.showSaveDialog / showOpenDialog are replaced over its
// main-process inspector, the Rust app reads PW_TEST_DIALOG_FILE. confirm
// and alert are replaced in the page (answers scripted, messages kept in
// sessionStorage, which outlives Electron's reload after an import).
//
// Steps: export (cancelled, then saved), verify (cancelled, the export, a
// ZIP with bad JSON and no boards, a file that is not a ZIP), import
// (declined, then accepted over changed data, then the restart). Per
// step: toasts and dialogs; the two exports compared entry by entry
// (names, order, bytes; the manifest's date and app version masked); after
// the import, the data folder, the pre-import copy, and the board and
// sidebar the app shows once restarted.
//
// node scripts/compare-m6a.js [dataDir]
//
// Needs the Rust app built first. Exits 1 on any difference.

const fs = require('fs');
const os = require('os');
const path = require('path');
const AdmZip = require('adm-zip');
const { dom, diff, sleep, removeDir, DEFAULT_DATA } = require('./lib/pw-cdp');
const { makeFixture, KEEP } = require('./compare-board');
const cards = require('./compare-cards');
const m5 = require('./compare-m5');

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'pw-m6a-'));
const ANSWER = path.join(tmp, 'answer.txt');
const answer = p => fs.writeFileSync(ANSWER, p || '');

// A ZIP with invalid JSON and no boards folder, and a file that is no ZIP.
const BAD = path.join(tmp, 'bad.zip');
{
  const z = new AdmZip();
  z.addFile('snippets/x.json', Buffer.from('{nope'));
  z.writeZip(BAD);
}
const NOT_ZIP = path.join(tmp, 'not.zip');
fs.writeFileSync(NOT_ZIP, 'not a zip');

const ELECTRON_DIALOGS = `(() => {
  const { dialog } = require('electron');
  const fs = require('fs');
  const answer = () => fs.readFileSync(${JSON.stringify(ANSWER)}, 'utf8').trim();
  dialog.showSaveDialog = async () => (answer() ? { canceled: false, filePath: answer() } : { canceled: true });
  dialog.showOpenDialog = async () =>
    answer() ? { canceled: false, filePaths: [answer()] } : { canceled: true, filePaths: [] };
  return true;
})()`;

// confirm answers come from sessionStorage 'answers' (a list, first
// first; true when empty); every confirm and alert is logged to 'dialogs'.
const PAGE_DIALOGS = `(() => {
  const log = (kind, m) => {
    const d = JSON.parse(sessionStorage.getItem('dialogs') || '[]');
    d.push([kind, m, (window.__toasts || []).slice()]);
    sessionStorage.setItem('dialogs', JSON.stringify(d));
  };
  window.confirm = m => {
    log('confirm', m);
    const a = JSON.parse(sessionStorage.getItem('answers') || '[]');
    const yes = a.length ? a.shift() : true;
    sessionStorage.setItem('answers', JSON.stringify(a));
    return yes;
  };
  window.alert = m => log('alert', m);
  return true;
})()`;

const takeDialogs = `(() => {
  const d = JSON.parse(sessionStorage.getItem('dialogs') || '[]');
  sessionStorage.setItem('dialogs', '[]');
  return d;
})()`;

// Same file name for both apps (the success toast shows it).
const zipOf = which => {
  fs.mkdirSync(path.join(tmp, which), { recursive: true });
  return path.join(tmp, which, 'PromptWaffle_Backup.zip');
};

// Each step: [name, (app) => action]. The app's own export is what it
// verifies and imports.
const steps = [
  ['export, cancelled', async a => {
    answer('');
    await m5.click(a, '#exportDataBtn');
    await sleep(1000);
  }],
  ['export', async a => {
    answer(zipOf(a.which));
    await m5.click(a, '#exportDataBtn');
    await sleep(2500);
  }],
  ['verify, cancelled', async a => {
    answer('');
    await m5.click(a, '#verifyBackupBtn');
    await sleep(1000);
  }],
  ['verify the export', async a => {
    answer(zipOf(a.which));
    await m5.click(a, '#verifyBackupBtn');
    await sleep(1500);
  }],
  ['verify bad JSON, no boards', async a => {
    answer(BAD);
    await m5.click(a, '#verifyBackupBtn');
    await sleep(1500);
  }],
  ['verify not a ZIP', async a => {
    answer(NOT_ZIP);
    await m5.click(a, '#verifyBackupBtn');
    await sleep(1500);
  }],
  ['import, declined', async a => {
    await a.eval(`sessionStorage.setItem('answers', '[false]')`);
    answer(zipOf(a.which));
    await m5.click(a, '#importDataBtn');
    await sleep(1500);
  }],
  ['import, then restart', async a => {
    // Change the data after the export; the import puts it back.
    const tagged = path.join(a.dataDir, 'snippets', 'Fixture', 'tagged.json');
    fs.writeFileSync(tagged, fs.readFileSync(tagged, 'utf8').replace('castle', 'CHANGED'));
    fs.rmSync(path.join(a.dataDir, 'snippets', 'Fixture', 'plain.json'));
    // A folder only the backup has: the restarted sidebar must show it.
    const z = new AdmZip(zipOf(a.which));
    z.addFile('snippets/Imported/', Buffer.alloc(0));
    z.addFile('snippets/Imported/fresh.json', Buffer.from(JSON.stringify({ text: 'fresh', tags: ['new'] }, null, 2)));
    z.writeZip(zipOf(a.which));
    await a.eval(`sessionStorage.setItem('answers', '[true, true]')`);
    answer(zipOf(a.which));
    await m5.click(a, '#importDataBtn');
    await sleep(4000);
    if (a.which === 'electron') {
      // The window reloaded: wait it out and watch toasts again.
      await cards.ready(a);
      await a.eval(cards.TOASTS);
    }
    await sleep(1000);
  }]
];

// The ZIP as [name, text] in order; the manifest's date and version masked.
function entries(file) {
  return new AdmZip(file).getEntries().map(e => {
    let data = e.isDirectory ? '' : e.getData().toString('base64');
    if (e.entryName === 'export_manifest.json') {
      const m = JSON.parse(e.getData().toString('utf8'));
      m.exportDate = m.exportDate.replace(/\d{2}:\d{2}:\d{2}\.\d{3}/, '<time>');
      m.appVersion = '<version>';
      data = m;
    }
    return [e.entryName, data];
  });
}

// Every file under dir (relative path -> bytes as base64), the pre-import
// copy's time masked.
function tree(dir, base = dir, out = {}) {
  for (const f of fs.readdirSync(dir)) {
    const p = path.join(dir, f);
    const rel = path.relative(base, p).split(path.sep).join('/').replace(/backup_before_import_\d+/, 'backup_before_import_<ms>');
    if (fs.statSync(p).isDirectory()) tree(p, base, out);
    else out[rel] = fs.readFileSync(p).toString('base64');
  }
  return out;
}

// app-state.json (timestamps) and the board files Electron rewrites at
// startup (Rust reads its startup in memory and writes nothing, M2a).
const VOLATILE = /^(backup_before_import_<ms>\/)?(boards\/app-state\.json|boards\/boards\.json|boards\/metadata\.json|snippets\/Fixture\/fixture_board\.json)$/;

async function go(which, fixture) {
  answer('');
  return cards.run(which, fixture, {
    steps,
    boot: which === 'electron' ? { inspectMain: true } : { env: { PW_TEST_DIALOG_FILE: ANSWER } },
    setup: async a => {
      if (a.which === 'electron') await a.main(ELECTRON_DIALOGS);
      await a.eval(PAGE_DIALOGS);
      await a.eval(`sessionStorage.setItem('dialogs', '[]')`);
    },
    snap: async a => {
      // Electron's reload drops the page's stand-ins: put them back.
      await a.eval(PAGE_DIALOGS);
      return {
        dialogs: await a.eval(takeDialogs),
        logo: await dom(a, '.sidebar-logo', KEEP),
        sidebar: await dom(a, '#foldersContainer', KEEP)
      };
    },
    files: d => {
      const t = tree(d);
      for (const k of Object.keys(t)) if (VOLATILE.test(k)) t[k] = '<volatile>';
      return t;
    }
  });
}

// Electron's known differences (logged in RUST_PORT_LOG.md), taken out.
function electronFixed(snap) {
  const s = JSON.parse(JSON.stringify(snap));
  // A cancelled export toasts an error.
  s.toasts = s.toasts.filter(t => t !== 'Export failed: Unknown error');
  for (const d of s.dialogs) d[2] = d[2].filter(t => t !== 'Export failed: Unknown error');
  // Verify counts the images/ folder entries as images.
  if (fs.existsSync(zipOf('electron'))) {
    const dirs = new AdmZip(zipOf('electron')).getEntries().filter(e => e.isDirectory).map(e => e.entryName);
    const fix = (label, prefix) => {
      const n = dirs.filter(d => d.startsWith(prefix)).length;
      for (const d of s.dialogs)
        if (d[1].startsWith('Backup Verification Passed!'))
          d[1] = d[1].replace(new RegExp(`- ${label}: (\\d+)`), (_, c) => `- ${label}: ${c - n}`);
    };
    fix('Character Images', 'snippets/characters/images/');
    fix('Board Images', 'snippets/boards/images/');
  }
  return s;
}

const versionMask = n => JSON.parse(JSON.stringify(n).replace(/"(\d+\.\d+\.\d+(?:-[a-z.0-9]+)?)"/g, '"<version>"'));
const errorMask = s => JSON.parse(JSON.stringify(s).replace(/Verification error: [^"\\]*/g, 'Verification error: <message>'));

(async () => {
  const fixture = makeFixture(process.argv[2] || DEFAULT_DATA, { file: true, orphan: false });
  const out = [];
  let e, r;
  try {
    e = await go('electron', fixture);
    await e.close();
    r = await go('rust', fixture);
    await r.close();
    for (let i = 0; i < steps.length; i++) {
      const es = errorMask(electronFixed(e.snaps[i]));
      const rs = errorMask(r.snaps[i]);
      // Electron's reload after an import clears the page's toasts; those
      // shown up to the restart question are in its dialog record.
      const parts = steps[i][0] === 'import, then restart' ? ['dialogs', 'main', 'sidebar', 'logo'] : ['toasts', 'dialogs', 'main', 'sidebar', 'logo'];
      for (const part of parts) {
        const [a, b] = part === 'logo' ? [versionMask(es[part]), versionMask(rs[part])] : [es[part], rs[part]];
        const d = part === 'main' || part === 'sidebar' || part === 'logo' ? diff(a, b, part) : diff({ v: a }, { v: b }, part);
        if (d.length) {
          out.push(`${steps[i][0]} / ${part}: DIFFERS`);
          out.push(...d.map(x => `  ${x}`));
        }
      }
      out.push(`${steps[i][0]}: done`);
    }
    // The two exports.
    const [ez, rz] = [entries(zipOf('electron')), entries(zipOf('rust'))];
    // Entry order differs: adm-zip sorts by localeCompare on write, Rust
    // writes folders before their files. Compare the names as a set.
    const zd = diff({ v: ez.map(x => x[0]).sort() }, { v: rz.map(x => x[0]).sort() }, 'zip names');
    const cd = ez.filter(([n, d]) => {
      const m = rz.find(x => x[0] === n);
      return m && !VOLATILE.test(n) && JSON.stringify(m[1]) !== JSON.stringify(d);
    }).map(([n]) => n);
    out.push(`export ZIPs: ${ez.length} entries vs ${rz.length}; names ${zd.length ? 'DIFFER' : 'same'}; contents ${cd.length ? 'DIFFER: ' + cd.join(', ') : 'same'}`);
    out.push(...zd);
    for (const n of cd) {
      const a = Buffer.from(ez.find(x => x[0] === n)[1], 'base64').toString('utf8');
      const b = Buffer.from(rz.find(x => x[0] === n)[1], 'base64').toString('utf8');
      let i = 0;
      while (i < a.length && a[i] === b[i]) i++;
      out.push(`  ${n} @${i}:
    electron: ${JSON.stringify(a.slice(Math.max(0, i - 80), i + 120))}
    rust:     ${JSON.stringify(b.slice(Math.max(0, i - 80), i + 120))}`);
    }
    // The data folders after the import.
    const [ef, rf] = [e.files, r.files];
    const keys = [...new Set([...Object.keys(ef), ...Object.keys(rf)])].sort();
    const fd = keys.filter(k => ef[k] !== rf[k]);
    // Electron writes the manifest into the data folder; Rust leaves it out.
    const known = fd.filter(k => k === 'export_manifest.json' && ef[k] && !rf[k]);
    const bad = fd.filter(k => !known.includes(k));
    out.push(`data folder after import (${keys.length} files): ${bad.length ? 'DIFFERS: ' + bad.join(', ') : 'same'}${known.length ? ' (Electron also wrote export_manifest.json)' : ''}`);
    if (!keys.some(k => k.startsWith('backup_before_import_<ms>/snippets/'))) out.push('pre-import copy: MISSING');
    const last = x => x.snaps[x.snaps.length - 1];
    if (process.env.M6A_DEBUG)
      for (const x of [e, r]) console.log(JSON.stringify(last(x).dialogs), Object.keys(x.files).filter(k => k.includes('Imported')), JSON.stringify(last(x).sidebar).match(/"text":"[^"]{1,40}"/g)?.slice(0, 40).join(' '));
    const shown = JSON.stringify(last(r).sidebar).includes('Imported');
    out.push(`rust sidebar after restart shows the imported folder: ${shown ? 'yes' : 'MISSING'}`);
  } finally {
    await e?.close?.();
    await r?.close?.();
    removeDir(fixture);
    if (e?.userData) removeDir(e.userData);
    if (r?.userData) removeDir(r.userData);
  }
  console.log(out.join('\n'));
  removeDir(tmp);
  const bad = out.some(l => /DIFFER|MISSING/.test(l));
  console.log(bad ? 'M6A DIFFERENT' : 'M6A IDENTICAL');
  process.exit(bad ? 1 : 0);
})().catch(err => {
  console.error(err);
  process.exit(1);
});
