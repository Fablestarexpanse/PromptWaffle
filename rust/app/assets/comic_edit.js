// The Edit tab's canvas: selection tools over the chosen take.
// The selection is one mask the size of the picture, 0-255 per pixel. Every
// tool makes a shape mask and the mode combines it into the selection, as in
// Krita: replace, add (Shift), subtract (Alt), intersect (Shift+Alt), either.

function editBoxBlur(src, w, h, r) {
  if (r < 1) return src;
  const tmp = new Float32Array(w * h), out = new Uint8Array(w * h), n = 2 * r + 1;
  for (let y = 0; y < h; y++) {
    let sum = 0;
    for (let x = -r; x <= r; x++) sum += src[y * w + Math.min(w - 1, Math.max(0, x))];
    for (let x = 0; x < w; x++) {
      tmp[y * w + x] = sum / n;
      sum += src[y * w + Math.min(w - 1, x + r + 1)] - src[y * w + Math.max(0, x - r)];
    }
  }
  for (let x = 0; x < w; x++) {
    let sum = 0;
    for (let y = -r; y <= r; y++) sum += tmp[Math.min(h - 1, Math.max(0, y)) * w + x];
    for (let y = 0; y < h; y++) {
      out[y * w + x] = Math.round(sum / n);
      sum += tmp[Math.min(h - 1, y + r + 1) * w + x] - tmp[Math.max(0, y - r) * w + x];
    }
  }
  return out;
}

// A soft edge: three box blurs come close to a Gaussian.
function editFeather(mask, w, h, px) {
  const r = Math.max(1, Math.round(px / 3));
  return editBoxBlur(editBoxBlur(editBoxBlur(mask, w, h, r), w, h, r), w, h, r);
}

// Grow (positive) or shrink (negative) by px, in a circle: blur, then cut.
function editGrow(mask, w, h, px) {
  if (!px) return mask;
  const hard = mask.map(v => v >= 128 ? 255 : 0);
  const soft = editBoxBlur(editBoxBlur(hard, w, h, Math.ceil(Math.abs(px) / 2)), w, h, Math.ceil(Math.abs(px) / 2));
  return soft.map(v => px > 0 ? (v > 0 ? 255 : 0) : (v >= 255 ? 255 : 0));
}

function editCombine(sel, shape, mode) {
  const out = new Uint8Array(sel.length);
  for (let i = 0; i < sel.length; i++) {
    const a = sel[i], b = shape[i];
    out[i] = mode === "add" ? Math.max(a, b)
      : mode === "subtract" ? Math.round(a * (255 - b) / 255)
      : mode === "intersect" ? Math.min(a, b)
      : mode === "either" ? Math.abs(a - b)
      : b;
  }
  return out;
}

// Colour select: the touching area (or, not contiguous, the whole picture)
// within `threshold` of the clicked colour on any channel.
function editColourSelect(pixels, w, h, x, y, threshold, contiguous) {
  const out = new Uint8Array(w * h), at = (y * w + x) * 4;
  const r = pixels[at], g = pixels[at + 1], b = pixels[at + 2];
  const near = i => Math.max(Math.abs(pixels[i * 4] - r), Math.abs(pixels[i * 4 + 1] - g), Math.abs(pixels[i * 4 + 2] - b)) <= threshold;
  if (!contiguous) {
    for (let i = 0; i < w * h; i++) if (near(i)) out[i] = 255;
    return out;
  }
  const stack = [y * w + x];
  out[y * w + x] = 255;
  while (stack.length) {
    const i = stack.pop(), px = i % w, py = (i - px) / w;
    for (const j of [px > 0 ? i - 1 : -1, px < w - 1 ? i + 1 : -1, py > 0 ? i - w : -1, py < h - 1 ? i + w : -1]) {
      if (j >= 0 && !out[j] && near(j)) { out[j] = 255; stack.push(j); }
    }
  }
  return out;
}

// The frame the art actually has round a point: walk out to the white
// gutters, then step back in past the ink line. Models draw their own panel
// borders, so the layout's rectangles are only a hint.
function editSnapPanel(pixels, w, h, cx, cy) {
  const lum = i => (pixels[i * 4] * 299 + pixels[i * 4 + 1] * 587 + pixels[i * 4 + 2] * 114) / 1000;
  const whiteRow = y => { let n = 0; for (let x = 0; x < w; x++) if (lum(y * w + x) > 225) n++; return n / w > .985; };
  let top = cy, bottom = cy;
  while (top > 0 && !whiteRow(top)) top--;
  while (bottom < h - 1 && !whiteRow(bottom)) bottom++;
  const whiteCol = x => { let n = 0; for (let y = top; y < bottom; y++) if (lum(y * w + x) > 225) n++; return n / Math.max(1, bottom - top) > .985; };
  let left = cx, right = cx;
  while (left > 0 && !whiteCol(left)) left--;
  while (right < w - 1 && !whiteCol(right)) right++;
  const inkCol = x => { let n = 0; for (let y = top; y < bottom; y++) if (lum(y * w + x) < 110) n++; return n / Math.max(1, bottom - top); };
  const inkRow = y => { let n = 0; for (let x = left; x < right; x++) if (lum(y * w + x) < 110) n++; return n / Math.max(1, right - left); };
  const inward = (v, step, ink, limit) => {
    let i = v;
    while (ink(i) < .5 && i !== limit) i += step;
    if (i === limit) return v;                     // no frame line: keep the gutter
    while (ink(i) >= .2 && i !== limit) i += step;
    return i;
  };
  return [inward(left, 1, inkCol, cx), inward(top, 1, inkRow, cy), inward(right, -1, inkCol, cx), inward(bottom, -1, inkRow, cy)];
}

function startComicEdit(layer, plan) {
  const image = layer.parentElement.querySelector("#comicRenderImage");
  const input = layer.querySelector("textarea[hidden]");
  if (!image || !input) return;
  image.draggable = false;
  const sync = () => Object.assign(layer.style, { left: image.offsetLeft + "px", top: image.offsetTop + "px",
    width: image.offsetWidth + "px", height: image.offsetHeight + "px" });
  if (!layer.editObserver) {
    layer.editObserver = new ResizeObserver(sync);
    layer.editObserver.observe(image);
  }
  sync();
  image.decode().then(() => {
    if (!layer.isConnected) return;
    const w = image.naturalWidth, h = image.naturalHeight;
    // The same picture under the same name keeps its selection.
    if (layer.editState?.src === image.src && layer.editState.w === w) return layer.editState.redraw();
    const read = document.createElement("canvas");
    read.width = w; read.height = h;
    const rctx = read.getContext("2d", { willReadFrequently: true });
    // The colour tools and Panel read what is seen: the take and its layers.
    let seen = null;
    const pixels = () => {
      if (!seen) {
        rctx.clearRect(0, 0, w, h);
        rctx.drawImage(image, 0, 0, w, h);
        rctx.drawImage(comp, 0, 0);
        seen = rctx.getImageData(0, 0, w, h).data;
      }
      return seen;
    };
    const view = document.createElement("canvas");
    view.width = w; view.height = h;
    view.className = "comic-edit-view";
    // Under the selection: the edit layers, drawn over the take.
    const comp = document.createElement("canvas");
    comp.width = w; comp.height = h;
    comp.className = "comic-edit-comp";
    comp.setAttribute("aria-hidden", "true");
    layer.querySelectorAll("canvas").forEach(c => c.remove());
    layer.prepend(view);
    layer.prepend(comp);
    const ctx = view.getContext("2d");
    const xf = w / plan.width, yf = h / plan.height;
    const state = layer.editState = {
      src: image.src, w, h, sel: new Uint8Array(w * h), last: null, history: [], future: [],
      tool: "rect", mode: "replace", draft: null, overlay: false,
    };
    const opt = id => document.getElementById(id);
    const num = (id, fallback) => { const v = parseFloat(opt(id)?.value); return Number.isFinite(v) ? v : fallback; };
    const send = event => { input.value = JSON.stringify(event); input.dispatchEvent(new Event("input", { bubbles: true })); };
    const report = () => {
      let n = 0, x0 = w, y0 = h, x1 = -1, y1 = -1;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (state.sel[y * w + x] >= 128) {
        n++; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
      }
      send({ kind: "selection", pixels: n, box: n ? [x0, y0, x1 + 1, y1 + 1] : null, undo: state.history.length, redo: state.future.length });
    };
    const set = (next, remember = true) => {
      if (remember) { state.history.push(state.sel); if (state.history.length > 40) state.history.shift(); state.future = []; }
      state.sel = next; redraw(); report();
    };
    // Marching ants without the march: the edge in black and white dashes,
    // or the whole selection as a red mask.
    const redraw = state.redraw = () => {
      const out = ctx.createImageData(w, h), d = out.data, s = state.sel;
      if (state.overlay) {
        for (let i = 0; i < w * h; i++) if (s[i]) { d[i * 4] = 220; d[i * 4 + 1] = 40; d[i * 4 + 2] = 40; d[i * 4 + 3] = Math.round(s[i] * .5); }
      } else {
        // Dim what is not selected, so the selection reads at a glance.
        const any = s.some(v => v >= 128);
        for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
          const i = y * w + x, inside = s[i] >= 128;
          const edge = inside && (x === 0 || y === 0 || x === w - 1 || y === h - 1 || s[i - 1] < 128 || s[i + 1] < 128 || s[i - w] < 128 || s[i + w] < 128);
          if (edge) { const on = ((x + y) >> 2) & 1; d[i * 4] = d[i * 4 + 1] = d[i * 4 + 2] = on ? 255 : 0; d[i * 4 + 3] = 255; }
          else if (!inside && any) d[i * 4 + 3] = 70;
        }
      }
      ctx.putImageData(out, 0, 0);
      if (state.draft) {
        ctx.save(); ctx.lineWidth = Math.max(2, w / 500); ctx.strokeStyle = "#fff"; ctx.setLineDash([8, 6]);
        state.draft(ctx); ctx.stroke(); ctx.strokeStyle = "#000"; ctx.lineDashOffset = 7; ctx.stroke(); ctx.restore();
      }
    };
    const shapeMask = draw => {
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d");
      g.imageSmoothingEnabled = true;
      const smooth = opt("editSmooth")?.checked ?? true;
      g.fillStyle = "#fff"; g.strokeStyle = "#fff"; draw(g);
      const data = g.getImageData(0, 0, w, h).data, m = new Uint8Array(w * h);
      for (let i = 0; i < w * h; i++) m[i] = smooth ? data[i * 4 + 3] : (data[i * 4 + 3] >= 128 ? 255 : 0);
      return m;
    };
    const apply = (shape, mode) => {
      const feather = num("editFeather", 0);
      if (feather > 0) shape = editFeather(shape, w, h, feather);
      set(editCombine(state.sel, shape, mode));
    };
    const modeFor = e => e.shiftKey && e.altKey ? "intersect" : e.shiftKey ? "add" : e.altKey ? "subtract" : state.mode;
    const toPage = e => { const b = layer.getBoundingClientRect(); return [(e.clientX - b.left) * w / b.width, (e.clientY - b.top) * h / b.height]; };
    let poly = null;
    // The frame the art has round the layout panel nearest a point.
    const panelBox = (x, y) => {
      const f = plan.panels.reduce((best, p) => {
        const px = p.x * xf, py = p.y * yf, pw = p.w * xf, ph = p.h * yf;
        const d = Math.hypot(Math.max(px - x, 0, x - px - pw), Math.max(py - y, 0, y - py - ph));
        return !best || d < best.d ? { d, cx: px + pw / 2, cy: py + ph / 2 } : best;
      }, null);
      return f && editSnapPanel(pixels(), w, h, Math.round(f.cx), Math.round(f.cy));
    };
    const samJobs = new Map();
    // SAM 3's mask for one panel, put where the panel is and added to the
    // selection; the number of pixels found.
    layer.editSamRequest = id => samJobs.get(id)?.request ?? null;
    layer.editSamResult = async (id, src) => {
      view.classList.remove("finding");
      const job = samJobs.get(id);
      if (!job) return -1;
      samJobs.delete(id);
      const img = await load(src);
      const [l, t, r, b] = job.box;
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      c.getContext("2d").drawImage(img, l, t, r - l, b - t);
      const d = c.getContext("2d").getImageData(0, 0, w, h).data, shape = new Uint8Array(w * h);
      let n = 0;
      for (let i = 0; i < w * h; i++) if (d[i * 4] > 127 && d[i * 4 + 3]) { shape[i] = 255; n++; }
      if (n) apply(shape, job.mode);
      return n;
    };
    const finishPolygon = () => {
      if (!poly || poly.points.length < 3) { poly = null; state.draft = null; redraw(); return; }
      const pts = poly.points, mode = poly.mode; poly = null; state.draft = null;
      apply(shapeMask(g => { g.beginPath(); pts.forEach(([x, y], i) => i ? g.lineTo(x, y) : g.moveTo(x, y)); g.closePath(); g.fill(); }), mode);
    };
    view.addEventListener("pointerdown", e => {
      if (e.button !== 0) return;
      e.preventDefault();
      const [x, y] = toPage(e), mode = modeFor(e), tool = state.tool;
      if (tool === "polygon") {
        if (!poly) poly = { points: [[x, y]], mode };
        else {
          const [fx, fy] = poly.points[0];
          if (Math.hypot(fx - x, fy - y) < w / 80 && poly.points.length > 2) return finishPolygon();
          poly.points.push([x, y]);
        }
        state.draft = g => { g.beginPath(); poly.points.forEach(([px, py], i) => i ? g.lineTo(px, py) : g.moveTo(px, py)); };
        return redraw();
      }
      if (tool === "wand" || tool === "similar") {
        return apply(editColourSelect(pixels(), w, h, Math.floor(x), Math.floor(y), num("editThreshold", 40), tool === "wand"), mode);
      }
      if (tool === "panel") {
        const box = panelBox(x, y);
        if (!box) return;
        const [l, t, r, b] = box;
        return apply(shapeMask(g => g.fillRect(l + 2, t + 2, r - l - 4, b - t - 4)), mode);
      }
      if (tool === "object" || tool === "words") {
        const words = tool === "words" ? (opt("editWords")?.value || "").trim() : "";
        if (tool === "words" && !words) { opt("editWords")?.focus(); return; }
        // SAM 3 searches one panel: a whole page finds too little.
        const box = panelBox(x, y) ?? [0, 0, w, h];
        const [l, t, r, b] = box;
        const c = document.createElement("canvas"); c.width = r - l; c.height = b - t;
        const g = c.getContext("2d");
        g.drawImage(image, l, t, r - l, b - t, 0, 0, r - l, b - t);
        g.drawImage(comp, l, t, r - l, b - t, 0, 0, r - l, b - t);
        const id = String(Date.now()) + Math.random().toString(16).slice(2, 6);
        // The picture goes by eval when the app asks: too big for an input event.
        samJobs.set(id, { box, mode, request: { image: c.toDataURL("image/png"), words, points: tool === "object" ? [[x - l, y - t]] : [] } });
        view.classList.add("finding");
        return send({ kind: "sam", job: id });
      }
      view.setPointerCapture(e.pointerId);
      const start = [x, y], path = [[x, y]];
      const size = num("editBrush", 40);
      const brushMask = () => shapeMask(g => {
        g.lineWidth = size; g.lineCap = "round"; g.lineJoin = "round"; g.beginPath();
        path.forEach(([px, py], i) => i ? g.lineTo(px, py) : g.moveTo(px, py));
        if (path.length === 1) g.lineTo(path[0][0] + .1, path[0][1]);
        g.stroke();
      });
      const box = (ev, at) => {
        let [x0, y0] = start, [x1, y1] = at;
        if (ev.shiftKey && (x1 !== x0 || y1 !== y0) && dragged) {       // Shift while dragging: square or round
          const s = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0));
          x1 = x0 + Math.sign(x1 - x0 || 1) * s; y1 = y0 + Math.sign(y1 - y0 || 1) * s;
        }
        return [Math.min(x0, x1), Math.min(y0, y1), Math.abs(x1 - x0), Math.abs(y1 - y0)];
      };
      let dragged = false, last = [x, y];
      const outline = (g, ev) => {
        g.beginPath();
        if (tool === "rect") g.rect(...box(ev, last));
        else if (tool === "ellipse") { const [bx, by, bw, bh] = box(ev, last); g.ellipse(bx + bw / 2, by + bh / 2, bw / 2, bh / 2, 0, 0, Math.PI * 2); }
        else path.forEach(([px, py], i) => i ? g.lineTo(px, py) : g.moveTo(px, py));
      };
      const move = ev => {
        last = toPage(ev); dragged = true;
        if (tool === "lasso" || tool === "brush" || tool === "erase") path.push(last);
        if (tool === "brush" || tool === "erase") {
          state.draft = g => { g.beginPath(); g.arc(last[0], last[1], size / 2, 0, Math.PI * 2); };
        } else state.draft = g => outline(g, ev);
        redraw();
        if (tool === "brush" || tool === "erase") {
          ctx.save(); ctx.globalAlpha = .45; ctx.strokeStyle = tool === "erase" ? "#222" : "#e33"; ctx.lineWidth = size; ctx.lineCap = ctx.lineJoin = "round";
          ctx.beginPath(); path.forEach(([px, py], i) => i ? ctx.lineTo(px, py) : ctx.moveTo(px, py)); ctx.stroke(); ctx.restore();
        }
      };
      const up = ev => {
        view.removeEventListener("pointermove", move); view.removeEventListener("pointerup", up); view.removeEventListener("pointercancel", up);
        state.draft = null;
        if (tool === "brush") return apply(brushMask(), state.mode === "replace" && !ev.shiftKey && !ev.altKey && state.sel.some(v => v) ? "add" : mode);
        if (tool === "erase") return apply(brushMask(), "subtract");
        if (!dragged) {                                                  // a click without a drag clears, as in Krita
          if (mode === "replace") set(new Uint8Array(w * h)); else redraw();
          return;
        }
        if (tool === "lasso" && path.length < 3) return redraw();
        apply(shapeMask(g => { outline(g, ev); tool === "lasso" ? (g.closePath(), g.fill()) : g.fill(); }), mode);
      };
      view.addEventListener("pointermove", move); view.addEventListener("pointerup", up); view.addEventListener("pointercancel", up);
    });
    view.addEventListener("dblclick", e => { if (state.tool === "polygon") { e.preventDefault(); finishPolygon(); } });
    // The tool box, the mode buttons and the Select menu live outside the
    // canvas; they say what to do through data- attributes.
    const press = (selector, attr, value) => document.querySelectorAll(selector).forEach(b => b.setAttribute("aria-pressed", String(b.dataset[attr] === value)));
    layer.editCommand = (name, amount) => {
      const a = Math.max(1, Math.round(amount || num("editAmount", 10)));
      const s = state.sel;
      switch (name) {
        case "all": return set(new Uint8Array(w * h).fill(255));
        case "none": state.last = s; return set(new Uint8Array(w * h));
        case "reselect": return state.last && set(state.last);
        case "invert": return set(s.map(v => 255 - v));
        case "grow": return set(editGrow(s, w, h, a));
        case "shrink": return set(editGrow(s, w, h, -a));
        case "border": { const out = editGrow(s, w, h, Math.ceil(a / 2)), inner = editGrow(s, w, h, -Math.floor(a / 2)); return set(editCombine(out, inner, "subtract")); }
        case "feather": return set(editFeather(s, w, h, a));
        case "smooth": return set(editFeather(s, w, h, 6).map(v => v >= 128 ? 255 : 0));
        case "overlay": state.overlay = !state.overlay; press("[data-edit-cmd=overlay]", "editCmd", state.overlay ? "overlay" : ""); return redraw();
        case "undo": if (state.history.length) { state.future.push(s); state.sel = state.history.pop(); redraw(); report(); } return;
        case "redo": if (state.future.length) { state.history.push(s); state.sel = state.future.pop(); redraw(); report(); } return;
      }
    };
    layer.editTool = tool => { if (poly) finishPolygon(); state.tool = tool; view.dataset.tool = tool; press("[data-edit-tool]", "editTool", tool); };
    layer.editMode = mode => { state.mode = mode; press("[data-edit-mode]", "editMode", mode); };
    // For the next step: the selection as a PNG mask, white = selected.
    layer.editMaskPng = () => {
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d"), out = g.createImageData(w, h);
      for (let i = 0; i < w * h; i++) { out.data[i * 4] = out.data[i * 4 + 1] = out.data[i * 4 + 2] = state.sel[i]; out.data[i * 4 + 3] = 255; }
      g.putImageData(out, 0, 0); return c.toDataURL("image/png");
    };
    if (!layer.editWired) {
      layer.editWired = true;
      document.addEventListener("click", e => {
        const t = e.target.closest("[data-edit-tool],[data-edit-mode],[data-edit-cmd]");
        if (!t || !layer.isConnected) return;
        if (t.dataset.editTool) layer.editTool(t.dataset.editTool);
        else if (t.dataset.editMode) layer.editMode(t.dataset.editMode);
        else layer.editCommand(t.dataset.editCmd);
        t.closest("details")?.removeAttribute("open");
      });
      document.addEventListener("keydown", e => {
        if (!layer.isConnected || e.target.closest?.("input,textarea,select,[contenteditable]")) return;
        if (e.key === "Escape" && poly) { poly = null; state.draft = null; redraw(); e.preventDefault(); return; }
        if (e.key === "Enter" && poly) { finishPolygon(); e.preventDefault(); return; }
        const key = (e.ctrlKey || e.metaKey) ? (e.shiftKey ? "S+" : "") + e.key.toLowerCase() : null;
        const cmd = { a: "all", "S+a": "none", "S+d": "reselect", i: "invert", h: "overlay" }[key];
        if (cmd) { e.preventDefault(); e.stopPropagation(); layer.editCommand(cmd); }
      }, true);
    }
    // Layers: [{id, visible, opacity, src?}], bottom first. A picture is
    // sent once; later lists only say how to show it.
    const images = layer.editImages ??= new Map();
    let shown = [], preview = null;
    const drawComp = () => {
      seen = null;
      const g = comp.getContext("2d");
      g.clearRect(0, 0, w, h);
      for (const l of shown) {
        const img = images.get(l.id);
        if (l.visible && img) { g.globalAlpha = l.opacity; g.drawImage(img, 0, 0, w, h); }
      }
      g.globalAlpha = 1;
      if (preview) g.drawImage(preview, 0, 0, w, h);
    };
    const load = src => new Promise((ok, fail) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => fail(new Error("A layer picture would not load")); i.src = src; });
    layer.editLayers = async list => {
      for (const l of list) if (l.src) images.set(l.id, await load(l.src));
      shown = list; drawComp();
    };
    layer.editPreview = async src => { preview = src ? await load(src) : null; drawComp(); };
    // What the model sees: the take with the visible layers, round the
    // selection. The square is padded as Krita AI Diffusion does it.
    const bounds = sel => {
      let x0 = w, y0 = h, x1 = -1, y1 = -1;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (sel[y * w + x] >= 128) {
        if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
      }
      return x1 < 0 ? null : [x0, y0, x1 + 1, y1 + 1];
    };
    const maskCanvas = (mask, size) => {
      const c = document.createElement("canvas"); c.width = c.height = size;
      const g = c.getContext("2d"), out = g.createImageData(size, size);
      for (let i = 0; i < size * size; i++) { out.data[i * 4] = out.data[i * 4 + 1] = out.data[i * 4 + 2] = mask[i]; out.data[i * 4 + 3] = 255; }
      g.putImageData(out, 0, 0); return c;
    };
    const cropMask = (mask, bx, by, side) => {
      const out = new Uint8Array(side * side);
      for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) out[y * side + x] = mask[(by + y) * w + bx + x];
      return out;
    };
    const jobs = layer.editJobs ??= new Map();
    layer.editPrepare = () => {
      const sel = state.sel, b = bounds(sel);
      if (!b) throw new Error("Select the part to change first.");
      const [x0, y0, x1, y1] = b, bw = x1 - x0, bh = y1 - y0;
      const pad = Math.max(Math.max(w, h) / 16, (bw + bh) / 4);
      let side = Math.floor(Math.min(Math.min(w, h), Math.max(512, Math.max(bw, bh) + 2 * pad)));
      side -= side % 16;
      const cx = (x0 + x1) >> 1, cy = (y0 + y1) >> 1;
      const bx = Math.min(Math.max(0, cx - (side >> 1)), w - side), by = Math.min(Math.max(0, cy - (side >> 1)), h - side);
      const full = document.createElement("canvas"); full.width = w; full.height = h;
      const fg = full.getContext("2d");
      fg.drawImage(image, 0, 0, w, h); fg.drawImage(comp, 0, 0);
      const size = 1024, crop = document.createElement("canvas"); crop.width = crop.height = size;
      const cg = crop.getContext("2d"); cg.imageSmoothingQuality = "high";
      cg.drawImage(full, bx, by, side, side, 0, 0, size, size);
      const soft = maskCanvas(cropMask(editFeather(editGrow(sel, w, h, 8), w, h, 6), bx, by, side), side);
      const m = document.createElement("canvas"); m.width = m.height = size;
      const mg = m.getContext("2d"); mg.imageSmoothingQuality = "high"; mg.drawImage(soft, 0, 0, size, size);
      const id = String(Date.now()) + Math.random().toString(16).slice(2, 6);
      // Pasted back with the selection as it was when Fix was pressed.
      jobs.set(id, { bx, by, side, alpha: editFeather(editGrow(sel, w, h, 6), w, h, 3), near: editGrow(sel, w, h, 40), crop });
      return { job: id, image: crop.toDataURL("image/png"), mask: m.toDataURL("image/png") };
    };
    // "changed": for a model that redraws the whole square (Ideogram), keep
    // only what it changed near the selection; otherwise cut at the selection.
    const changedNear = (job, img) => {
      const size = job.crop.width, c = document.createElement("canvas"); c.width = c.height = size;
      const g = c.getContext("2d"); g.drawImage(img, 0, 0, size, size);
      const after = g.getImageData(0, 0, size, size).data, before = job.crop.getContext("2d").getImageData(0, 0, size, size).data;
      let diff = new Uint8Array(size * size);
      for (let i = 0; i < size * size; i++) diff[i] = Math.max(Math.abs(after[i * 4] - before[i * 4]), Math.abs(after[i * 4 + 1] - before[i * 4 + 1]), Math.abs(after[i * 4 + 2] - before[i * 4 + 2]));
      diff = editBoxBlur(diff, size, size, 2).map(v => v > 12 ? 255 : 0);
      diff = editGrow(editGrow(diff, size, size, 5), size, size, -2);
      // Back to page size, inside the square only.
      const m = maskCanvas(diff, size), full = document.createElement("canvas"); full.width = w; full.height = h;
      full.getContext("2d").drawImage(m, job.bx, job.by, job.side, job.side);
      const d = full.getContext("2d").getImageData(0, 0, w, h).data, out = new Uint8Array(w * h);
      for (let i = 0; i < w * h; i++) out[i] = Math.min(d[i * 4], job.near[i]);
      return editFeather(out, w, h, 3);
    };
    layer.editPaste = async (id, src, mode) => {
      const job = jobs.get(id);
      if (!job) throw new Error("This result's selection is gone.");
      jobs.delete(id);
      const img = await load(src);
      if (mode === "changed") job.alpha = changedNear(job, img);
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d"); g.imageSmoothingQuality = "high";
      g.drawImage(img, job.bx, job.by, job.side, job.side);
      const data = g.getImageData(0, 0, w, h);
      for (let i = 0; i < w * h; i++) data.data[i * 4 + 3] = Math.min(data.data[i * 4 + 3], job.alpha[i]);
      g.putImageData(data, 0, 0);
      // A small picture of the changed square, over what is under it.
      const t = document.createElement("canvas"); t.width = t.height = 96;
      const tg = t.getContext("2d"); tg.imageSmoothingQuality = "high";
      for (const source of [image, comp, c]) tg.drawImage(source, job.bx, job.by, job.side, job.side, 0, 0, 96, 96);
      return { layer: c.toDataURL("image/png"), thumb: t.toDataURL("image/png") };
    };
    // The page as seen, for a new take: the picture with its visible layers.
    layer.editFlatten = () => {
      preview = null; drawComp();
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d"); g.drawImage(image, 0, 0, w, h); g.drawImage(comp, 0, 0);
      return c.toDataURL("image/png");
    };
    layer.editTool(state.tool); layer.editMode(state.mode);
    layer.editLayers(plan.layers || []);
    redraw(); report();
  });
}
