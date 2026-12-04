// Generate rust/app/src/board_markup.rs from the static markup in
// src/index.html, so the Rust app's main content has the same elements,
// ids, classes and text as Electron's. Re-run after index.html changes:
//   node scripts/html-to-rsx.js
// Elements listed in SLOTS are drawn by hand-written components instead;
// every other <button id=..> calls crate::board::click(id).

const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '..');
const SRC = path.join(ROOT, 'src', 'index.html');
const OUT = path.join(ROOT, 'rust', 'app', 'src', 'board_markup.rs');

// '#id' or '.class' (whole class attribute) -> rsx that replaces the element.
const SLOTS = {
  '#currentBoardInfo': 'board::CurrentBoardInfo {}',
  '#boardSelect': 'board::BoardSelect {}',
  '#toggleSnippetColorsBtn': 'board::CardColorsButton {}',
  '#boardTagsDisplay': 'board::BoardTags {}',
  '#promptBoard': 'board::PromptBoard {}',
  '#referenceImagesContainer': 'crate::images::ReferenceImages {}',
  '#setFolderBtn': 'crate::live::FolderButton {}',
  '#livePreviewContainer': 'crate::live::LivePreview {}',
  '.compiled-prompt': 'board::CompiledPrompt {}',
  '.metadata-panel': 'crate::metadata::MetadataPanel {}'
};
// Inline styles Electron's scripts put on static elements at startup
// (utils/metadata-panel.js shows the panel unlocked).
const UNLOCKED_FIELD = 'opacity: 1; cursor: text;';
const UNLOCKED_BUTTON = 'opacity: 1; cursor: pointer;';
const STYLES = Object.fromEntries([
  ...['checkpointInput', 'cfgInput', 'seedInput', 'stepsInput', 'samplerInput',
    'schedulerInput', 'clipskipInput', 'sizeInput', 'negativePromptInput']
    .map(id => [id, UNLOCKED_FIELD]),
  ...['pasteMetadataBtn', 'clearMetadataBtn', 'copyMetadataBtn'].map(id => [
    id,
    UNLOCKED_BUTTON
  ])
]);
const VOID = new Set(['input', 'br', 'img', 'hr', 'meta', 'link']);
const RUST_ATTR = { type: 'r#type', for: 'r#for' };

function parse(html) {
  const re =
    /<!--[\s\S]*?-->|<\/([a-zA-Z0-9]+)\s*>|<([a-zA-Z0-9]+)((?:\s+[^\s=>\/]+(?:\s*=\s*"[^"]*")?)*)\s*(\/?)>|([^<]+)/g;
  const root = { tag: '#root', attrs: {}, children: [] };
  const stack = [root];
  let m;
  while ((m = re.exec(html))) {
    const top = stack[stack.length - 1];
    if (m[1]) {
      if (top.tag !== m[1].toLowerCase())
        throw new Error(`</${m[1]}> closes <${top.tag}>`);
      stack.pop();
    } else if (m[2]) {
      const attrs = {};
      const ar = /([^\s=>\/]+)(?:\s*=\s*"([^"]*)")?/g;
      let a;
      while ((a = ar.exec(m[3]))) attrs[a[1]] = a[2] ?? '';
      const el = { tag: m[2].toLowerCase(), attrs, children: [] };
      top.children.push(el);
      if (!m[4] && !VOID.has(el.tag)) stack.push(el);
    } else if (m[5] !== undefined) {
      top.children.push({ text: m[5] });
    }
  }
  if (stack.length !== 1) throw new Error(`unclosed <${stack.pop().tag}>`);
  return root;
}

const lit = s =>
  '"' +
  s
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/\\/g, '\\\\')
    .replace(/"/g, '\\"')
    .replace(/\{/g, '{{')
    .replace(/\}/g, '}}') +
  '"';

function slotFor(el) {
  if (el.attrs.id && SLOTS[`#${el.attrs.id}`]) return SLOTS[`#${el.attrs.id}`];
  if (el.attrs.class && SLOTS[`.${el.attrs.class}`])
    return SLOTS[`.${el.attrs.class}`];
  return null;
}

function emit(el, ind, used) {
  const pad = '    '.repeat(ind);
  const slot = slotFor(el);
  if (slot) {
    used.add(slot);
    return [`${pad}${slot}`];
  }
  if (el.tag === 'i' && 'data-feather' in el.attrs) {
    const cls = el.attrs.class ? `, class: ${lit(el.attrs.class)}` : '';
    return [`${pad}Icon { name: ${lit(el.attrs['data-feather'])}${cls} }`];
  }
  const lines = [`${pad}${el.tag} {`];
  const attrs = { ...el.attrs };
  if (STYLES[attrs.id]) {
    if (attrs.style) throw new Error(`#${attrs.id} already has a style`);
    attrs.style = STYLES[attrs.id];
  }
  for (const [k, v] of Object.entries(attrs)) {
    const name = RUST_ATTR[k] || (/^[a-z]+$/.test(k) ? k : null);
    lines.push(`${pad}    ${name || lit(k)}: ${lit(v)},`);
  }
  if (el.tag === 'button' && el.attrs.id)
    lines.push(`${pad}    onclick: move |_| board::click(${lit(el.attrs.id)}),`);
  lines.push(...children(el, ind + 1, used));
  lines.push(`${pad}}`);
  return lines;
}

// Whitespace between elements becomes one space, as the browser renders it;
// whitespace at the start or end of an element renders as nothing.
function children(el, ind, used) {
  const kids = el.children.map(c =>
    c.text !== undefined ? { text: c.text.replace(/\s+/g, ' ') } : c
  );
  while (kids.length && kids[0].text !== undefined && !kids[0].text.trim())
    kids.shift();
  while (kids.length && kids.at(-1).text !== undefined && !kids.at(-1).text.trim())
    kids.pop();
  if (kids.length && kids[0].text !== undefined) kids[0].text = kids[0].text.trimStart();
  if (kids.length && kids.at(-1).text !== undefined)
    kids.at(-1).text = kids.at(-1).text.trimEnd();
  const pad = '    '.repeat(ind);
  return kids.flatMap(k =>
    k.text !== undefined ? [`${pad}${lit(k.text)}`] : emit(k, ind, used)
  );
}

const html = fs.readFileSync(SRC, 'utf8');
const start = html.indexOf('<main class="main-content">');
const end = html.indexOf('</main>', start) + '</main>'.length;
if (start < 0 || end < start) throw new Error('main-content not found');
const main = parse(html.slice(start, end)).children[0];
const used = new Set();
const body = emit(main, 2, used);
const missing = Object.values(SLOTS).filter(s => !used.has(s));
if (missing.length) throw new Error(`slots not found: ${missing.join(', ')}`);

fs.writeFileSync(
  OUT,
  `//! GENERATED by scripts/html-to-rsx.js from src/index.html: do not edit.
//! The static part of the main content; the slots are in board.rs.

#![allow(non_snake_case)]

use crate::board;
use crate::icons::Icon;
use dioxus::prelude::*;

pub fn MainContent() -> Element {
    rsx! {
${body.join('\n')}
    }
}
`
);
console.log(`wrote ${path.relative(ROOT, OUT)} (${body.length} lines)`);
