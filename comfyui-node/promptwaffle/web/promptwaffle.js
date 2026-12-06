// The PromptWaffle Prompt node's face: the board's prompt as coloured
// sections, redrawn whenever PromptWaffle sends a change. The node's
// `text` widget holds the same prompt as plain text (what runs and what a
// saved workflow keeps); it is hidden behind the sections.
import { app } from "../../scripts/app.js";
import { api } from "../../scripts/api.js";

const NODE = "PromptWafflePrompt";
// What PromptWaffle last sent: {text, sections: [{text, color, joined}]}.
let state = { text: "", sections: [] };
const faces = new Set();

// Black or white, whichever reads better on the section's colour.
function ink(color) {
  const m = /^#([0-9a-f]{6})$/i.exec(color || "");
  if (!m) return "#fff";
  const n = parseInt(m[1], 16);
  const lum = 0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255);
  return lum > 150 ? "#000" : "#fff";
}

function draw(face) {
  const { box, node } = face;
  const text = node.widgets?.find((w) => w.name === "text");
  // Sections only describe the text they were sent with; a node holding
  // other text (a saved workflow, PromptWaffle closed) shows that, plain.
  const live = state.sections.length > 0;
  if (live && text && text.value !== state.text) {
    text.value = state.text;
    text.callback?.(state.text);
  }
  box.replaceChildren();
  if (!live) {
    const plain = document.createElement("span");
    plain.textContent = text?.value || "Open a board in PromptWaffle";
    plain.style.opacity = text?.value ? "1" : "0.6";
    box.append(plain);
    return;
  }
  state.sections.forEach((s, i) => {
    if (i > 0) box.append(s.joined ? " " : ", ");
    const span = document.createElement("span");
    span.textContent = s.text;
    span.style.cssText = `background:${s.color};color:${ink(s.color)};border-radius:3px;padding:1px 4px;box-decoration-break:clone;-webkit-box-decoration-break:clone;`;
    box.append(span);
  });
}

function redraw() {
  for (const face of faces) {
    if (face.box.isConnected || face.node.graph) draw(face);
    else faces.delete(face);
  }
}

api.addEventListener("promptwaffle.prompt", (e) => {
  // PromptWaffle repeats itself every few seconds; only a change redraws.
  if (JSON.stringify(e.detail) === JSON.stringify(state)) return;
  state = e.detail;
  redraw();
});

app.registerExtension({
  name: "PromptWaffle.Prompt",
  async setup() {
    try {
      const r = await api.fetchApi("/promptwaffle/prompt");
      if (r.ok) state = await r.json();
    } catch {}
    redraw();
  },
  nodeCreated(node) {
    if (node.comfyClass !== NODE) return;
    const box = document.createElement("div");
    box.style.cssText =
      "font:13px/1.7 ui-monospace,Consolas,monospace;padding:6px 8px;overflow:auto;white-space:pre-wrap;word-break:break-word;height:100%;box-sizing:border-box;";
    const widget = node.addDOMWidget("sections", "promptwaffle-sections", box, {
      serialize: false,
      hideOnZoom: false,
      getMinHeight: () => 90,
    });
    widget.serialize = false;
    const text = node.widgets?.find((w) => w.name === "text");
    if (text) {
      text.hidden = true;
      text.options = { ...text.options, hidden: true };
      text.computeSize = () => [0, -4];
    }
    const face = { box, node };
    faces.add(face);
    // After the workflow's saved text is put back into the widget.
    setTimeout(() => draw(face), 0);
    node.setSize?.([Math.max(node.size?.[0] || 0, 360), Math.max(node.size?.[1] || 0, 160)]);
  },
});
