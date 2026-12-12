// Drag handles between the Comic view's panes. Each [data-split] handle sets
// a width variable on the page root (--pw-pages, --pw-inspector,
// --pw-edit-side, --pw-assistant); CSS reads them. On letting go the widths
// are sent to #comicSplitsInput, which keeps them in app-state.json.
// Double-click puts a pane back to its usual width. Pages and the inspector
// shut to a thin strip when dragged narrow; drag the strip to open them.
function startSplits(saved) {
  const root = document.documentElement;
  const SPLITS = {
    pages: { key: "pages", el: ".comic-pages", side: "left", min: 120, max: 360, shut: 70 },
    inspector: { key: "inspector", el: ".comic-inspector", side: "right", min: 260, max: 720, shut: 160 },
    editSide: { key: "editSide", el: ".comic-edit-side", side: "right", min: 220, max: 520 },
    assistant: { key: "assistant", el: ".assistant-panel", side: "right", min: 300, max: () => window.innerWidth * 0.5 },
  };
  const STRIP = 14;
  const cssVar = key => "--pw-" + key.replace(/[A-Z]/g, c => "-" + c.toLowerCase());
  const set = (key, w) => {
    if (w == null) { root.style.removeProperty(cssVar(key)); delete root.dataset[key + "Shut"]; return; }
    root.style.setProperty(cssVar(key), Math.round(w) + "px");
    if (w <= STRIP) root.dataset[key + "Shut"] = ""; else delete root.dataset[key + "Shut"];
  };
  for (const key of Object.keys(SPLITS)) set(key, saved && typeof saved[key] === "number" ? saved[key] : null);
  if (window.pwSplitsStarted) return;
  window.pwSplitsStarted = true;
  const widths = () => {
    const out = {};
    for (const key of Object.keys(SPLITS)) {
      const v = parseFloat(root.style.getPropertyValue(cssVar(key)));
      if (!Number.isNaN(v)) out[key] = v;
    }
    return out;
  };
  const keep = () => {
    const input = document.getElementById("comicSplitsInput");
    if (!input) return;
    input.value = JSON.stringify(widths());
    input.dispatchEvent(new Event("input", { bubbles: true }));
  };
  document.addEventListener("pointerdown", e => {
    const handle = e.target.closest?.("[data-split]");
    const split = handle && SPLITS[handle.dataset.split];
    const pane = split && document.querySelector(split.el);
    if (!pane || e.button !== 0) return;
    e.preventDefault();
    handle.setPointerCapture(e.pointerId);
    const box = pane.getBoundingClientRect();
    root.classList.add("pw-splitting");
    const move = m => {
      let w = box.width + (split.side === "left" ? m.clientX - e.clientX : e.clientX - m.clientX);
      const max = typeof split.max === "function" ? split.max() : split.max;
      w = split.shut && w < split.shut ? STRIP : Math.min(max, Math.max(split.min, w));
      set(split.key, w);
    };
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", up);
      root.classList.remove("pw-splitting");
      keep();
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", up);
  });
  document.addEventListener("dblclick", e => {
    const handle = e.target.closest?.("[data-split]");
    if (!handle || !SPLITS[handle.dataset.split]) return;
    set(SPLITS[handle.dataset.split].key, null);
    keep();
  });
}
