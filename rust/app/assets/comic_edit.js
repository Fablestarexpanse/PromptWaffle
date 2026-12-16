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
  // A frame line sits just inside the gutter and is a few pixels thick.
  // Looked for only that close, so dark art is never taken for one (it
  // shrank a dark panel to a sliver round the click).
  const near = Math.max(6, Math.round(Math.min(w, h) * .03));
  const inward = (v, step, ink, limit) => {
    let i = v, n = 0;
    while (ink(i) < .5 && i !== limit && n < near) { i += step; n++; }
    if (i === limit || n >= near) return v;        // no frame line: keep the gutter
    n = 0;
    while (ink(i) >= .2 && i !== limit && n < near) { i += step; n++; }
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
    // The picture can move without changing size (the Assistant panel
    // opening narrows the space round it): follow its box's size too.
    layer.editObserver.observe(layer.parentElement);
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
        rctx.drawImage(clean, 0, 0);
        seen = rctx.getImageData(0, 0, w, h).data;
      }
      return seen;
    };
    const view = document.createElement("canvas");
    view.width = w; view.height = h;
    view.className = "comic-edit-view"; view.dataset.tool = "rect";
    // Under the selection: the edit layers, drawn over the take.
    const comp = document.createElement("canvas");
    comp.width = w; comp.height = h;
    comp.className = "comic-edit-comp";
    comp.setAttribute("aria-hidden", "true");
    layer.querySelectorAll("canvas, .comic-edit-wipe").forEach(c => c.remove());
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
      send({ kind: "selection", pixels: n, box: n ? [x0, y0, x1 + 1, y1 + 1] : null, undo: state.history.length, redo: state.future.length, panel: state.panel ?? null });
    };
    // One undo list for the selection and for painted pixels. A pixel step
    // holds a whole layer or mask, so only the last 12 of those are kept.
    const remember_ = entry => {
      state.history.push(entry); state.future = [];
      if (state.history.length > 40) state.history.shift();
      const px = state.history.filter(e => e.px);
      if (px.length > 12) state.history.splice(state.history.indexOf(px[0]), 1);
    };
    const set = (next, remember = true, edge = false) => {
      if (remember) remember_({ sel: state.sel });
      // Any change but the Edge slider's own starts it again from 0.
      if (!edge) { state.edgeBase = null; const e = opt("editEdge"); if (e) { e.value = "0"; opt("editEdgeValue").textContent = "0 px"; } }
      state.sel = next; state.panel = state.panelNext ?? null; state.panelNext = null; redraw(); report();
    };
    // Edge: the selection as it was before the slider moved, grown or
    // shrunk by the slider; one undo step for the whole drag.
    layer.editEdge = px => {
      if (!state.edgeBase) { if (!state.sel.some(v => v)) return; state.edgeBase = state.sel; remember_({ sel: state.sel }); }
      opt("editEdgeValue").textContent = `${px > 0 ? "+" : ""}${px} px`;
      set(px ? editGrow(state.edgeBase, w, h, px) : state.edgeBase, false, true);
    };
    // Marching ants without the march: the edge in black and white dashes
    // over a light violet wash, so what Find picked shows as a shape and
    // not just a line (left off while an answer is looked at), or the whole
    // selection as a red mask.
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
          else if (inside && !state.previewing) { d[i * 4] = 167; d[i * 4 + 1] = 139; d[i * 4 + 2] = 250; d[i * 4 + 3] = 75; }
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
    // Painting: on the chosen layer, or on its mask (paint hides, the
    // eraser shows again). A selection keeps strokes inside it.
    const targetCanvas = () => state.target && (state.target.mask ? masks : images).get(state.target.id);
    const selCanvas = () => {
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d"), out = g.createImageData(w, h);
      for (let i = 0; i < w * h; i++) { out.data[i * 4] = out.data[i * 4 + 1] = out.data[i * 4 + 2] = 255; out.data[i * 4 + 3] = state.sel[i]; }
      g.putImageData(out, 0, 0); return c;
    };
    const hasSel = () => state.sel.some(v => v >= 128);
    // Put `stroke` (white or a colour, alpha = how much) on the target:
    // `add` paints it on (or shows, on a mask), otherwise it takes away.
    const putOnTarget = (stroke, add) => {
      const t = targetCanvas();
      if (!t) return false;
      const g = t.getContext("2d");
      remember_({ px: state.target.id, mask: state.target.mask, before: g.getImageData(0, 0, w, h) });
      g.save(); g.globalCompositeOperation = add ? "source-over" : "destination-out"; g.drawImage(stroke, 0, 0); g.restore();
      drawComp(); changed(state.target.id, state.target.mask); report();
      return true;
    };
    // Softness: how far the brush's edge fades, as a share of its radius.
    const soften = (g, size) => { const soft = num("editSoft", 0); if (soft > 0) g.filter = `blur(${size * soft / 400}px)`; };
    const paintStroke = (paint, path, size) => {
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d");
      soften(g, size);
      g.lineWidth = size; g.lineCap = g.lineJoin = "round";
      g.strokeStyle = state.target.mask || !paint ? "#fff" : (opt("editColour")?.value || "#000");
      g.beginPath(); path.forEach(([px, py], i) => i ? g.lineTo(px, py) : g.moveTo(px, py));
      if (path.length === 1) g.lineTo(path[0][0] + .1, path[0][1]);
      g.stroke();
      if (hasSel()) { g.globalCompositeOperation = "destination-in"; g.drawImage(selCanvas(), 0, 0); }
      // On a layer, paint adds; on a mask, paint hides.
      putOnTarget(c, state.target.mask ? !paint : paint);
      redraw();
      // Live: the stroke's area, with room round it, is drawn again from
      // the prompt (as shares of the page, so Again can redo it).
      if (paint && !state.target.mask && opt("editLive")?.checked) {
        let x0 = w, y0 = h, x1 = 0, y1 = 0;
        for (const [px, py] of path) { x0 = Math.min(x0, px); y0 = Math.min(y0, py); x1 = Math.max(x1, px); y1 = Math.max(y1, py); }
        const room = size + Math.max(x1 - x0, y1 - y0) * 0.25;
        x0 = Math.max(0, x0 - room); y0 = Math.max(0, y0 - room); x1 = Math.min(w, x1 + room); y1 = Math.min(h, y1 + room);
        send({ kind: "live", place: [x0 / w, y0 / h, (x1 - x0) / w, (y1 - y0) / h] });
      }
    };
    // Stamp: a stroke copies the picture from the spot Alt+click chose,
    // kept at the same distance for every stroke after (so a line of grass
    // goes on being grass), onto the chosen layer.
    const stampSource = () => {
      if (opt("editSample")?.value === "layer") return layerCanvas();
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d"); g.drawImage(image, 0, 0, w, h); g.drawImage(clean, 0, 0);
      return c;
    };
    const stampStroke = (path, size, source, [dx, dy]) => {
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d");
      soften(g, size);
      g.lineWidth = size; g.lineCap = g.lineJoin = "round"; g.strokeStyle = "#fff";
      g.beginPath(); path.forEach(([px, py], i) => i ? g.lineTo(px, py) : g.moveTo(px, py));
      if (path.length === 1) g.lineTo(path[0][0] + .1, path[0][1]);
      g.stroke(); g.filter = "none";
      g.globalCompositeOperation = "source-in"; g.drawImage(source, -dx, -dy);
      if (hasSel()) { g.globalCompositeOperation = "destination-in"; g.drawImage(selCanvas(), 0, 0); }
      putOnTarget(c, true);
      redraw();
    };
    const fillMask = hide => {
      if (!state.target?.mask) return send({ kind: "say", text: "Choose a layer's mask first: its Mask button." });
      if (!hasSel()) return send({ kind: "say", text: "Select what to hide or show first." });
      putOnTarget(selCanvas(), !hide);
    };
    const isLocked = () => !!shown.find(l => l.id === state.target?.id)?.locked;
    // The chosen layer as it shows (its mask applied), for Select from
    // layer and the colour tools.
    const layerCanvas = () => {
      const id = state.target?.id, img = id && images.get(id);
      if (!img) return null;
      const c = blank(), g = c.getContext("2d");
      g.drawImage(img, 0, 0);
      if (masks.has(id)) { g.globalCompositeOperation = "destination-in"; g.drawImage(masks.get(id), 0, 0); }
      return c;
    };
    const fromLayer = mode => {
      const c = layerCanvas();
      if (!c) return send({ kind: "say", text: "Choose a layer first." });
      const d = c.getContext("2d").getImageData(0, 0, w, h).data, m = new Uint8Array(w * h);
      for (let i = 0; i < w * h; i++) m[i] = d[i * 4 + 3];
      apply(m, mode);
    };

    // Bezier: click for a corner, press and drag for a smooth point; click
    // the first point, double-click or Enter to close.
    let curve = null;
    const curvePath = (g, pts, closed) => {
      g.beginPath();
      pts.forEach((p, i) => {
        if (!i) return g.moveTo(p.x, p.y);
        const q = pts[i - 1];
        g.bezierCurveTo(q.x + q.hx, q.y + q.hy, p.x - p.hx, p.y - p.hy, p.x, p.y);
      });
      if (closed && pts.length > 2) {
        const q = pts[pts.length - 1], p = pts[0];
        g.bezierCurveTo(q.x + q.hx, q.y + q.hy, p.x - p.hx, p.y - p.hy, p.x, p.y);
      }
    };
    const finishCurve = () => {
      const c = curve; curve = null; state.draft = null;
      if (!c || c.points.length < 3) return redraw();
      apply(shapeMask(g => { curvePath(g, c.points, true); g.fill(); }), c.mode);
    };
    const curveDown = (e, x, y, mode) => {
      if (!curve) curve = { points: [], mode };
      else if (curve.points.length > 2 && Math.hypot(curve.points[0].x - x, curve.points[0].y - y) < w / 80) return finishCurve();
      const p = { x, y, hx: 0, hy: 0 };
      curve.points.push(p);
      view.setPointerCapture(e.pointerId);
      const move = ev => { const [mx, my] = toPage(ev); p.hx = mx - x; p.hy = my - y; draw(); };
      const draw = () => { state.draft = g => { curvePath(g, curve.points, false); }; redraw(); };
      const up = () => { view.removeEventListener("pointermove", move); view.removeEventListener("pointerup", up); };
      view.addEventListener("pointermove", move); view.addEventListener("pointerup", up);
      draw();
    };

    // Magnetic lasso: click points; between them the line follows the
    // strongest edges of what is seen (the cheapest path where the picture
    // changes most). Close as with the polygon.
    let magnet = null, edgeCost = null;
    const costs = () => {
      if (edgeCost) return edgeCost;
      const p = pixels(), g = new Float32Array(w * h), c = new Float32Array(w * h);
      for (let i = 0; i < w * h; i++) g[i] = (p[i * 4] * 3 + p[i * 4 + 1] * 6 + p[i * 4 + 2]) / 10;
      let max = 1;
      for (let y = 1; y < h - 1; y++) for (let x = 1; x < w - 1; x++) {
        const i = y * w + x;
        const gx = g[i - w + 1] + 2 * g[i + 1] + g[i + w + 1] - g[i - w - 1] - 2 * g[i - 1] - g[i + w - 1];
        const gy = g[i + w - 1] + 2 * g[i + w] + g[i + w + 1] - g[i - w - 1] - 2 * g[i - w] - g[i - w + 1];
        c[i] = Math.hypot(gx, gy); if (c[i] > max) max = c[i];
      }
      for (let i = 0; i < w * h; i++) c[i] = 1 - c[i] / max + .02;
      return edgeCost = c;
    };
    // Dijkstra from a to b inside their box (padded), 8-connected.
    const liveWire = (a, b) => {
      const pad = 24, cost = costs();
      const x0 = Math.max(0, Math.min(a[0], b[0]) - pad | 0), y0 = Math.max(0, Math.min(a[1], b[1]) - pad | 0);
      const x1 = Math.min(w - 1, Math.max(a[0], b[0]) + pad | 0), y1 = Math.min(h - 1, Math.max(a[1], b[1]) + pad | 0);
      const bw = x1 - x0 + 1, bh = y1 - y0 + 1, n = bw * bh;
      const dist = new Float32Array(n).fill(Infinity), from = new Int32Array(n).fill(-1), done = new Uint8Array(n);
      const at = ([x, y]) => (Math.round(y) - y0) * bw + (Math.round(x) - x0);
      const start = at(a), goal = at(b);
      const heap = [[0, start]]; dist[start] = 0;
      const push = (d, i) => { heap.push([d, i]); let k = heap.length - 1; while (k) { const pk = (k - 1) >> 1; if (heap[pk][0] <= heap[k][0]) break; [heap[pk], heap[k]] = [heap[k], heap[pk]]; k = pk; } };
      const pop = () => { const top = heap[0], last = heap.pop(); if (heap.length) { heap[0] = last; let k = 0; for (;;) { const l = 2 * k + 1, r = l + 1; let m = k; if (l < heap.length && heap[l][0] < heap[m][0]) m = l; if (r < heap.length && heap[r][0] < heap[m][0]) m = r; if (m === k) break; [heap[m], heap[k]] = [heap[k], heap[m]]; k = m; } } return top; };
      while (heap.length) {
        const [d, i] = pop();
        if (done[i]) continue;
        done[i] = 1;
        if (i === goal) break;
        const ix = i % bw, iy = (i / bw) | 0;
        for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
          if (!dx && !dy) continue;
          const nx = ix + dx, ny = iy + dy;
          if (nx < 0 || ny < 0 || nx >= bw || ny >= bh) continue;
          const j = ny * bw + nx;
          if (done[j]) continue;
          const nd = d + cost[(ny + y0) * w + nx + x0] * (dx && dy ? 1.414 : 1);
          if (nd < dist[j]) { dist[j] = nd; from[j] = i; push(nd, j); }
        }
      }
      const out = [];
      for (let i = goal; i >= 0; i = from[i]) { out.push([i % bw + x0, ((i / bw) | 0) + y0]); if (i === start) break; }
      return out.reverse();
    };
    const finishMagnet = () => {
      const m = magnet; magnet = null; state.draft = null;
      if (!m || m.path.length < 3) return redraw();
      const pts = m.path.concat(liveWire(m.path[m.path.length - 1], m.path[0]));
      apply(shapeMask(g => { g.beginPath(); pts.forEach(([x, y], i) => i ? g.lineTo(x, y) : g.moveTo(x, y)); g.closePath(); g.fill(); }), m.mode);
    };
    const magneticDown = (x, y, mode) => {
      if (!magnet) { magnet = { path: [[x, y]], anchors: [[x, y]], mode, tail: [] }; }
      else {
        const [fx, fy] = magnet.anchors[0];
        if (magnet.anchors.length > 2 && Math.hypot(fx - x, fy - y) < w / 80) return finishMagnet();
        magnet.path.push(...liveWire(magnet.anchors[magnet.anchors.length - 1], [x, y]).slice(1));
        magnet.anchors.push([x, y]); magnet.tail = [];
      }
      state.draft = g => { g.beginPath(); magnet.path.concat(magnet.tail).forEach(([px, py], i) => i ? g.lineTo(px, py) : g.moveTo(px, py)); };
      redraw();
    };
    let wirePending = false;
    view.addEventListener("pointermove", e => {
      if (state.tool !== "magnetic" || !magnet || wirePending) return;
      wirePending = true;
      requestAnimationFrame(() => {
        wirePending = false;
        if (!magnet) return;
        magnet.tail = liveWire(magnet.anchors[magnet.anchors.length - 1], toPage(e)).slice(1);
        redraw();
      });
    });

    // Transform: drag inside the selection to move it; drag a corner of its
    // box to scale it from the opposite corner (Shift keeps its shape).
    const transformDown = (e, x, y) => {
      const b = bounds(state.sel);
      if (!b) return send({ kind: "say", text: "Select something to move first." });
      const [l, t, r, btm] = b, near = Math.max(10, w / 60);
      const corners = [[l, t, r, btm], [r, t, l, btm], [l, btm, r, t], [r, btm, l, t]];
      const corner = corners.find(([cx, cy]) => Math.hypot(cx - x, cy - y) < near);
      const src = selCanvas();
      view.setPointerCapture(e.pointerId);
      let place = [l, t, r - l, btm - t];
      const move = ev => {
        const [mx, my] = toPage(ev);
        if (corner) {
          const [, , ax, ay] = corner;
          let sw = Math.abs(mx - ax), sh = Math.abs(my - ay);
          if (ev.shiftKey) { const k = Math.max(sw / (r - l), sh / (btm - t)); sw = (r - l) * k; sh = (btm - t) * k; }
          place = [mx < ax ? ax - sw : ax, my < ay ? ay - sh : ay, Math.max(1, sw), Math.max(1, sh)];
        } else place = [l + mx - x, t + my - y, r - l, btm - t];
        state.draft = g => { g.beginPath(); g.rect(...place); };
        redraw();
      };
      const up = () => {
        view.removeEventListener("pointermove", move); view.removeEventListener("pointerup", up);
        state.draft = null;
        const c = blank(), g = c.getContext("2d");
        g.drawImage(src, l, t, r - l, btm - t, ...place);
        const d = g.getImageData(0, 0, w, h).data, m = new Uint8Array(w * h);
        for (let i = 0; i < w * h; i++) m[i] = d[i * 4 + 3];
        set(m);
      };
      view.addEventListener("pointermove", move); view.addEventListener("pointerup", up);
    };

    // The frame the art has round the layout panel nearest a point.
    const panelBox = (x, y) => {
      const f = plan.panels.reduce((best, p) => {
        const px = p.x * xf, py = p.y * yf, pw = p.w * xf, ph = p.h * yf;
        const d = Math.hypot(Math.max(px - x, 0, x - px - pw), Math.max(py - y, 0, y - py - ph));
        return !best || d < best.d ? { d, i: plan.panels.indexOf(p), cx: px + pw / 2, cy: py + ph / 2, box: [px, py, px + pw, py + ph] } : best;
      }, null);
      if (!f) return null;
      state.panelNext = f.i;
      const snapped = editSnapPanel(pixels(), w, h, Math.round(f.cx), Math.round(f.cy));
      // Gutters drawn as dark lines, not white, snap out to the page's own
      // edge: a box that takes in another panel's middle is the frame instead.
      const [l, t, r, b] = snapped;
      const others = plan.panels.some((p, i) => {
        const x = (p.x + p.w / 2) * xf, y = (p.y + p.h / 2) * yf;
        return i !== f.i && x > l && x < r && y > t && y < b;
      });
      return others ? f.box.map(Math.round) : snapped;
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
    // SAM 3 searches one panel: a whole page finds too little.
    const find = (tool, x, y, mode, words) => {
      // A box too small to search is the whole page instead.
      const found = panelBox(x, y);
      const box = found && found[2] - found[0] > 16 && found[3] - found[1] > 16 ? found : [0, 0, w, h];
      const [l, t, r, b] = box;
      const c = document.createElement("canvas"); c.width = r - l; c.height = b - t;
      const g = c.getContext("2d");
      g.drawImage(image, l, t, r - l, b - t, 0, 0, r - l, b - t);
      g.drawImage(clean, l, t, r - l, b - t, 0, 0, r - l, b - t);
      const id = String(Date.now()) + Math.random().toString(16).slice(2, 6);
      // The picture goes by eval when the app asks: too big for an input event.
      samJobs.set(id, { box, mode, request: { image: c.toDataURL("image/png"), words, points: tool === "object" ? [[x - l, y - t]] : [] } });
      view.classList.add("finding");
      return send({ kind: "sam", job: id });
    };
    let asking = null;
    const askWords = (x, y, mode) => {
      asking?.remove();
      const box = document.createElement("form");
      box.className = "comic-edit-ask";
      box.style.left = `${x / w * 100}%`; box.style.top = `${y / h * 100}%`;
      box.innerHTML = '<input type="text" placeholder="What to find here, e.g. the cat" aria-label="What to find in this panel"><button type="submit" class="control-btn">Find</button><button type="button" class="comic-icon-btn" aria-label="Close" title="Close (Esc)">×</button>';
      const input = box.querySelector("input");
      input.value = opt("editWords")?.value || "";
      const close = () => { box.remove(); if (asking === box) asking = null; };
      box.addEventListener("submit", e => {
        e.preventDefault();
        const words = input.value.trim();
        if (!words) return input.focus();
        if (opt("editWords")) opt("editWords").value = words;
        close();
        find("words", x, y, mode, words);
      });
      box.querySelector('button[type="button"]').addEventListener("click", close);
      input.addEventListener("keydown", e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); } });
      box.addEventListener("pointerdown", e => e.stopPropagation());
      layer.append(box);
      asking = box;
      input.focus(); input.select();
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
        const fromLayer = opt("editSample")?.value === "layer";
        if (fromLayer && !layerCanvas()) return send({ kind: "say", text: "Choose a layer to read colours from." });
        const data = fromLayer ? layerCanvas().getContext("2d").getImageData(0, 0, w, h).data : pixels();
        return apply(editColourSelect(data, w, h, Math.floor(x), Math.floor(y), num("editThreshold", 40), tool === "wand"), mode);
      }
      if (tool === "curve") return curveDown(e, x, y, mode);
      if (tool === "magnetic") return magneticDown(x, y, mode);
      if (tool === "panel") {
        const box = panelBox(x, y);
        if (!box) return;
        const [l, t, r, b] = box;
        return apply(shapeMask(g => g.fillRect(l + 2, t + 2, r - l - 4, b - t - 4)), mode);
      }
      // By words: a box opens where you clicked; what you type there is
      // looked for in that panel when you press Enter.
      if (tool === "words") return askWords(x, y, mode);
      if (tool === "object") return find(tool, x, y, mode, "");
      if (tool === "stamp" && e.altKey) {
        state.stampFrom = [x, y]; state.stampOffset = null;
        redraw(); ctx.save(); ctx.lineWidth = Math.max(2, w / 400); ctx.strokeStyle = "#fff";
        const r = num("editBrush", 40) / 2;
        ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2); ctx.moveTo(x - r, y); ctx.lineTo(x + r, y); ctx.moveTo(x, y - r); ctx.lineTo(x, y + r);
        ctx.stroke(); ctx.restore();
        return send({ kind: "say", text: "Stamp copies from here. Now paint where it should go.", ok: true });
      }
      const painting = tool === "paint" || tool === "rub" || tool === "stamp";
      if (painting && !targetCanvas()) {
        return send({ kind: "say", text: "Choose a layer to paint on, or press Paint layer at the top of Layers." });
      }
      if (painting && isLocked()) return send({ kind: "say", text: "This layer is locked. Unlock it to paint on it." });
      if (tool === "stamp" && state.target.mask) return send({ kind: "say", text: "Stamp copies the picture onto a layer: choose the layer, not its mask." });
      if (tool === "stamp" && !state.stampFrom) return send({ kind: "say", text: "Alt+click the spot to copy from first, then paint where it should go." });
      if (tool === "stamp" && opt("editSample")?.value === "layer" && !layerCanvas()) return send({ kind: "say", text: "Choose a layer to copy from." });
      if (tool === "transform") return transformDown(e, x, y);
      view.setPointerCapture(e.pointerId);
      const start = [x, y], path = [[x, y]];
      const size = num("editBrush", 40);
      // The first stroke after Alt+click fixes how far the copy is taken from.
      if (tool === "stamp") state.stampOffset ??= [state.stampFrom[0] - x, state.stampFrom[1] - y];
      const source = tool === "stamp" ? stampSource() : null, offset = state.stampOffset;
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
        if (tool === "lasso" || tool === "brush" || tool === "erase" || tool === "heal" || painting) path.push(last);
        if (tool === "brush" || tool === "erase" || tool === "heal" || painting) {
          state.draft = g => { g.beginPath(); g.arc(last[0], last[1], size / 2, 0, Math.PI * 2); };
        } else state.draft = g => outline(g, ev);
        redraw();
        if (tool === "stamp") {
          // The copy as it will land, and a ring where it is taken from.
          const pg = scratch.getContext("2d");
          pg.clearRect(0, 0, w, h); pg.lineWidth = size; pg.lineCap = pg.lineJoin = "round"; pg.strokeStyle = "#fff";
          pg.beginPath(); path.forEach(([px, py], i) => i ? pg.lineTo(px, py) : pg.moveTo(px, py)); pg.stroke();
          pg.globalCompositeOperation = "source-in"; pg.drawImage(source, -offset[0], -offset[1]); pg.globalCompositeOperation = "source-over";
          ctx.save(); ctx.drawImage(scratch, 0, 0);
          ctx.lineWidth = Math.max(2, w / 400); ctx.strokeStyle = "#fff";
          ctx.beginPath(); ctx.arc(last[0] + offset[0], last[1] + offset[1], size / 2, 0, Math.PI * 2); ctx.stroke(); ctx.restore();
        } else if (tool === "brush" || tool === "erase" || tool === "heal" || painting) {
          const onMask = state.target?.mask;
          ctx.save(); ctx.globalAlpha = painting ? .8 : .45; ctx.lineWidth = size; ctx.lineCap = ctx.lineJoin = "round";
          ctx.strokeStyle = !painting ? (tool === "erase" ? "#222" : tool === "heal" ? "#2dd4bf" : "#e33")
            : onMask ? (tool === "paint" ? "#111" : "#fff") : (tool === "paint" ? (opt("editColour")?.value || "#000") : "#888");
          ctx.beginPath(); path.forEach(([px, py], i) => i ? ctx.lineTo(px, py) : ctx.moveTo(px, py)); ctx.stroke(); ctx.restore();
        }
      };
      const up = ev => {
        view.removeEventListener("pointermove", move); view.removeEventListener("pointerup", up); view.removeEventListener("pointercancel", up);
        state.draft = null;
        if (tool === "stamp") return stampStroke(path, size, source, offset);
        if (painting) return paintStroke(tool === "paint", path, size);
        // Clean up: what was brushed over becomes the selection, and the
        // model draws it again without the specks.
        if (tool === "heal") { apply(brushMask(), "replace"); return send({ kind: "cleanup" }); }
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
    view.addEventListener("dblclick", e => {
      if (state.tool === "polygon") { e.preventDefault(); finishPolygon(); }
      if (state.tool === "curve" && curve) { e.preventDefault(); curve.points.pop(); finishCurve(); }
      if (state.tool === "magnetic" && magnet) { e.preventDefault(); finishMagnet(); }
    });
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
        case "undo": case "redo": {
          const from = name === "undo" ? state.history : state.future, to = name === "undo" ? state.future : state.history;
          const entry = from.pop();
          if (!entry) return;
          if (entry.sel) { to.push({ sel: state.sel }); state.sel = entry.sel; state.panel = null; }
          else {
            const target = (entry.mask ? masks : images).get(entry.px);
            if (target) {
              const g = target.getContext("2d");
              to.push({ px: entry.px, mask: entry.mask, before: g.getImageData(0, 0, w, h) });
              g.putImageData(entry.before, 0, 0); drawComp(); changed(entry.px, entry.mask);
            }
          }
          redraw(); report(); return;
        }
        case "hide_sel": case "show_sel": return fillMask(name === "hide_sel");
        case "from_layer": return fromLayer(state.mode);
      }
    };
    layer.editTool = tool => { if (poly) finishPolygon(); if (curve) finishCurve(); if (magnet) finishMagnet(); state.tool = tool; view.dataset.tool = tool; press("[data-edit-tool]", "editTool", tool); };
    layer.editMode = mode => { state.mode = mode; press("[data-edit-mode]", "editMode", mode); };
    // For the next step: the selection as a PNG mask, white = selected.
    layer.editMaskPng = (sel = state.sel) => {
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d"), out = g.createImageData(w, h);
      for (let i = 0; i < w * h; i++) { out.data[i * 4] = out.data[i * 4 + 1] = out.data[i * 4 + 2] = sel[i]; out.data[i * 4 + 3] = 255; }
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
      // The answers strip: dragged by its grip, and always kept inside the
      // part of the page view that is on screen.
      const keepIn = reel => {
        const move = reel.parentElement;
        let view = move.parentElement;
        while (view && view !== document.body && getComputedStyle(view).overflow === "visible") view = view.parentElement;
        const v = (view || document.body).getBoundingClientRect(), r = reel.getBoundingClientRect();
        const [dx, dy] = (move.dataset.shift || "0,0").split(",").map(Number);
        const nx = dx + Math.max(0, v.left + 6 - r.left) - Math.max(0, r.right - v.right + 6);
        const ny = dy + Math.max(0, v.top + 6 - r.top) - Math.max(0, r.bottom - v.bottom + 6);
        if (nx !== dx || ny !== dy) { move.dataset.shift = `${nx},${ny}`; move.style.translate = `${nx}px ${ny}px`; }
      };
      new MutationObserver(() => document.querySelectorAll(".comic-edit-reel").forEach(keepIn))
        .observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["style", "class"] });
      document.addEventListener("pointerdown", e => {
        const grip = e.target.closest(".comic-edit-reel-grip");
        if (grip) {
          e.preventDefault();
          const move = grip.closest(".comic-edit-reel-move"), reel = grip.parentElement;
          const [dx, dy] = (move.dataset.shift || "0,0").split(",").map(Number), sx = e.clientX, sy = e.clientY;
          const drag = m => { move.dataset.shift = `${dx + m.clientX - sx},${dy + m.clientY - sy}`; move.style.translate = `${dx + m.clientX - sx}px ${dy + m.clientY - sy}px`; keepIn(reel); };
          const stop = () => { removeEventListener("pointermove", drag); removeEventListener("pointerup", stop); };
          addEventListener("pointermove", drag); addEventListener("pointerup", stop);
          return;
        }
        // A slider, box or button in a layer row works as itself: the row
        // is not dragged to a new place while one is held.
        const row = e.target.closest(".comic-edit-layer[draggable='true']");
        if (row && e.target.closest("input, select, textarea, button")) {
          row.draggable = false;
          addEventListener("pointerup", () => { row.draggable = true; }, { once: true });
        }
      }, true);
      document.addEventListener("dblclick", e => {
        const move = e.target.closest(".comic-edit-reel-grip")?.closest(".comic-edit-reel-move");
        if (move) { move.dataset.shift = "0,0"; move.style.translate = ""; keepIn(move.firstElementChild); }
      });
      document.addEventListener("input", e => {
        if (e.target.id === "editEdge" && layer.isConnected) layer.editEdge(parseInt(e.target.value, 10) || 0);
      });
      document.addEventListener("keydown", e => {
        if (!layer.isConnected || e.target.closest?.("input,textarea,select,[contenteditable]")) return;
        if (e.key === "Escape" && (poly || curve || magnet)) { poly = curve = magnet = null; state.draft = null; redraw(); e.preventDefault(); return; }
        if (e.key === "Enter" && (poly || curve || magnet)) { poly ? finishPolygon() : curve ? finishCurve() : finishMagnet(); e.preventDefault(); return; }
        // Answers on the page: 1-8 shows one, Enter keeps it, Esc goes back.
        const reel = layer.querySelector(".comic-edit-reel");
        if (reel && !e.ctrlKey && !e.metaKey && !e.altKey) {
          const hit = /^[1-8]$/.test(e.key) ? reel.querySelector(`[data-try-pick="${e.key}"]`)
            : e.key === "Enter" ? document.getElementById("editTryKeep")
            : e.key === "Escape" && reel.querySelector('[aria-pressed="true"]') ? document.getElementById("editTryBack") : null;
          if (hit && !hit.disabled) { e.preventDefault(); e.stopPropagation(); hit.click(); return; }
        }
        // Esc with nothing else to go back from drops the selection.
        if (e.key === "Escape" && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey
            && state.sel.some(v => v) && !document.querySelector('[role="dialog"], [aria-modal="true"], dialog[open]')) {
          e.preventDefault(); e.stopPropagation(); layer.editCommand("none"); return;
        }
        // [ and ] make the brush smaller and bigger.
        if (!e.ctrlKey && !e.metaKey && (e.key === "[" || e.key === "]") && opt("editBrush")) {
          const b = opt("editBrush"), v = Math.round(num("editBrush", 40) * (e.key === "]" ? 1.25 : 0.8));
          b.value = Math.max(2, Math.min(400, v)); b.dispatchEvent(new Event("input", { bubbles: true }));
          e.preventDefault(); e.stopPropagation(); return;
        }
        // A letter picks a tool (each tool's tip names its key).
        if (!e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && /^[a-z]$/i.test(e.key)) {
          const tool = document.querySelector(`[data-edit-key="${e.key.toLowerCase()}"]`);
          if (tool) { e.preventDefault(); e.stopPropagation(); tool.click(); return; }
        }
        const key = (e.ctrlKey || e.metaKey) ? (e.shiftKey ? "S+" : "") + e.key.toLowerCase() : null;
        const cmd = { a: "all", "S+a": "none", "S+d": "reselect", i: "invert", h: "overlay" }[key];
        if (cmd) { e.preventDefault(); e.stopPropagation(); layer.editCommand(cmd); }
      }, true);
    }
    // Layers: [{id, visible, opacity, src?}], bottom first. A picture is
    // sent once; later lists only say how to show it.
    // Each layer is a canvas; a mask is a canvas whose alpha is how much
    // of its layer shows (saved as a grey PNG, white = shown).
    const images = new Map(), masks = new Map();
    const scratch = document.createElement("canvas"); scratch.width = w; scratch.height = h;
    let shown = [], preview = null, wipe = null;
    // The layers without the answer being looked at: what Fix, Object and
    // the colour tools see. An answer not kept is not part of the page.
    const clean = document.createElement("canvas"); clean.width = w; clean.height = h;
    const drawComp = () => {
      seen = null; edgeCost = null;
      const g = comp.getContext("2d");
      g.clearRect(0, 0, w, h);
      // A blend mode mixes with what is under it, the take included, so
      // then the take is drawn here too.
      if (shown.some(l => l.visible && l.blend)) g.drawImage(image, 0, 0, w, h);
      for (const l of shown) {
        const img = images.get(l.id);
        if (!l.visible || !img) continue;
        g.globalCompositeOperation = l.blend || "source-over";
        let src = img;
        const mask = masks.get(l.id);
        if (mask) {
          const sg = scratch.getContext("2d");
          sg.globalCompositeOperation = "copy"; sg.drawImage(img, 0, 0);
          sg.globalCompositeOperation = "destination-in"; sg.drawImage(mask, 0, 0);
          sg.globalCompositeOperation = "source-over";
          src = scratch;
        }
        g.globalAlpha = l.opacity; g.drawImage(src, 0, 0, w, h);
      }
      g.globalAlpha = 1; g.globalCompositeOperation = "source-over";
      const cg = clean.getContext("2d"); cg.clearRect(0, 0, w, h); cg.drawImage(comp, 0, 0);
      if (preview) {
        if (wipe && wipe.at > 0) {
          const cut = (wipe.place[0] + wipe.place[2] * wipe.at) * w;
          g.save(); g.beginPath(); g.rect(cut, 0, w - cut, h); g.clip(); g.drawImage(preview, 0, 0, w, h); g.restore();
        } else g.drawImage(preview, 0, 0, w, h);
      }
    };
    const load = src => new Promise((ok, fail) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => fail(new Error("A layer picture would not load")); i.src = src; });
    const blank = () => { const c = document.createElement("canvas"); c.width = w; c.height = h; return c; };
    const changed = (id, mask) => send({ kind: "layer_changed", id, mask: !!mask });
    // While an opacity slider is dragged: show it, save nothing.
    layer.editOpacity = (id, opacity) => {
      const l = shown.find(l => l.id === id);
      if (l) { l.opacity = opacity; drawComp(); }
    };
    layer.editLayers = async list => {
      for (const l of list) {
        if (l.src) { const c = blank(); c.getContext("2d").drawImage(await load(l.src), 0, 0, w, h); images.set(l.id, c); }
        if (!images.has(l.id)) { images.set(l.id, blank()); changed(l.id, false); }
        if (l.maskSrc) {
          const c = blank(), g = c.getContext("2d");
          g.drawImage(await load(l.maskSrc), 0, 0, w, h);
          const d = g.getImageData(0, 0, w, h);
          for (let i = 0; i < w * h; i++) { d.data[i * 4 + 3] = d.data[i * 4]; d.data[i * 4] = d.data[i * 4 + 1] = d.data[i * 4 + 2] = 255; }
          g.putImageData(d, 0, 0); masks.set(l.id, c);
        }
        if (l.mask && !masks.has(l.id)) {
          const c = blank(), g = c.getContext("2d"); g.fillStyle = "#fff"; g.fillRect(0, 0, w, h);
          masks.set(l.id, c); changed(l.id, true);
        }
        if (!l.mask) masks.delete(l.id);
      }
      shown = list; drawComp();
    };
    layer.editTarget = (id, mask) => { state.target = id ? { id, mask: !!mask } : null; };
    // A layer or its mask as a PNG, for the app to keep.
    layer.editLayerPng = (id, mask) => {
      if (!mask) return images.get(id)?.toDataURL("image/png") ?? null;
      const m = masks.get(id);
      if (!m) return null;
      const c = blank(), g = c.getContext("2d"), d = m.getContext("2d").getImageData(0, 0, w, h);
      for (let i = 0; i < w * h; i++) { const a = d.data[i * 4 + 3]; d.data[i * 4] = d.data[i * 4 + 1] = d.data[i * 4 + 2] = a; d.data[i * 4 + 3] = 255; }
      g.putImageData(d, 0, 0); return c.toDataURL("image/png");
    };
    // Merge a layer into the one under it, as it shows (mask, opacity and
    // blend baked in); the lower one's own mask and opacity are baked first.
    layer.editMerge = (upper, lower) => {
      const u = shown.find(l => l.id === upper), d = shown.find(l => l.id === lower);
      const ui = images.get(upper), di = images.get(lower);
      if (!u || !d || !ui || !di) return false;
      const baked = (img, id, opacity) => {
        const c = blank(), g = c.getContext("2d");
        g.globalAlpha = opacity; g.drawImage(img, 0, 0); g.globalAlpha = 1;
        if (masks.has(id)) { g.globalCompositeOperation = "destination-in"; g.drawImage(masks.get(id), 0, 0); }
        return c;
      };
      const out = baked(di, lower, d.opacity), g = out.getContext("2d");
      g.globalCompositeOperation = u.blend || "source-over";
      g.drawImage(baked(ui, upper, u.opacity), 0, 0);
      images.set(lower, out); images.delete(upper); masks.delete(upper); masks.delete(lower);
      state.history = state.history.filter(e => !e.px || (e.px !== upper && e.px !== lower)); state.future = [];
      changed(lower, false); report();
      return true;
    };
    // Put a kept selection (a grey PNG) back, combined by `mode`.
    layer.editLoadSel = async (src, mode) => {
      const c = blank(), g = c.getContext("2d");
      g.drawImage(await load(src), 0, 0, w, h);
      const d = g.getImageData(0, 0, w, h).data, m = new Uint8Array(w * h);
      for (let i = 0; i < w * h; i++) m[i] = d[i * 4];
      set(editCombine(state.sel, m, mode || state.mode));
    };
    // An answer shown on the page. place is its square as shares of the
    // page; a line across it wipes between the page (left) and the answer.
    const wipeLine = document.createElement("div");
    wipeLine.className = "comic-edit-wipe"; wipeLine.hidden = true;
    wipeLine.title = "Drag to compare: the page on the left, the answer on the right";
    wipeLine.innerHTML = '<span class="l">page</span><span class="r">answer</span><b></b>';
    layer.appendChild(wipeLine);
    const placeWipe = () => {
      wipeLine.hidden = !wipe;
      if (!wipe) return;
      const [x, y, pw, ph] = wipe.place;
      wipeLine.style.left = ((x + pw * wipe.at) * 100) + "%";
      wipeLine.style.top = (y * 100) + "%"; wipeLine.style.height = (ph * 100) + "%";
    };
    wipeLine.addEventListener("pointerdown", e => {
      e.preventDefault(); e.stopPropagation(); wipeLine.setPointerCapture(e.pointerId);
      const move = m => {
        const r = layer.getBoundingClientRect(), [x, , pw] = wipe.place;
        wipe.at = Math.min(1, Math.max(0, ((m.clientX - r.left) / r.width - x) / pw));
        placeWipe(); drawComp();
      };
      const up = () => { wipeLine.removeEventListener("pointermove", move); wipeLine.removeEventListener("pointerup", up); };
      wipeLine.addEventListener("pointermove", move); wipeLine.addEventListener("pointerup", up);
    });
    layer.editPreview = async (src, place) => {
      preview = src ? await load(src) : null;
      if (state.previewing !== !!preview) { state.previewing = !!preview; redraw(); }
      wipe = preview && place ? { place, at: wipe && wipe.place.join() === place.join() ? wipe.at : 0 } : null;
      placeWipe(); drawComp();
    };
    // Over the page, the mouse wheel steps through the answers on it.
    layer.addEventListener("wheel", e => {
      const b = layer.querySelector(`[data-try-step="${e.deltaY > 0 ? 1 : -1}"]`);
      if (b) { e.preventDefault(); b.click(); }
    }, { passive: false });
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
      for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) {
        const px = bx + x, py = by + y;
        out[y * side + x] = px >= 0 && py >= 0 && px < w && py < h ? mask[py * w + px] : 0;
      }
      return out;
    };
    const jobs = layer.editJobs ??= new Map();
    // detail: a tight square at the page's own pixels, which ComfyUI
    // enlarges before Krea 2 draws it (a Detail pass); otherwise a roomy
    // square scaled to 1024 here.
    // Extend: what is in the selection's box is made smaller,
    // the room goes to the sides asked for (split evenly on an axis with
    // none), and the model draws the new strips. The smaller original is
    // laid back over the answer so it stays sharp.
    const extendPrepare = ({ left, right, top, bottom, amount }) => {
      // A whole page of panels is not extended: Krea 2 took it for a sheet
      // of paper and drew a giant face behind it. Ctrl+A still asks for it.
      if (!hasSel()) throw new Error("Select a panel to extend first (the Panel tool, F), or Ctrl+A for a one-picture page.");
      const sel = state.sel;
      const [x0, y0, x1, y1] = bounds(sel), bw = x1 - x0, bh = y1 - y0;
      const f = 1 - Math.min(0.5, Math.max(0.05, amount));
      const cw = bw * f, ch = bh * f;
      const cx = left && !right ? bw - cw : right && !left ? 0 : (bw - cw) / 2;
      const cy = top && !bottom ? bh - ch : bottom && !top ? 0 : (bh - ch) / 2;
      const box = document.createElement("canvas"); box.width = bw; box.height = bh;
      const bg = box.getContext("2d"); bg.drawImage(image, x0, y0, bw, bh, 0, 0, bw, bh); bg.drawImage(clean, x0, y0, bw, bh, 0, 0, bw, bh);
      // The model works near a megapixel, in steps of 16.
      const s = Math.sqrt(1024 * 1024 / (bw * bh)), mw = Math.round(bw * s / 16) * 16, mh = Math.round(bh * s / 16) * 16;
      const k = mw / bw, edge = Math.max(12, Math.round(Math.min(cw, ch) * 0.08));
      // The room starts as the picture's own edges pulled outwards and
      // blurred, so the sky and the floor carry on into it; a blurred copy
      // of the whole read as a picture in a frame, and the model drew one.
      const crop = document.createElement("canvas"); crop.width = mw; crop.height = mh;
      const cg = crop.getContext("2d"); cg.imageSmoothingQuality = "high";
      const [px, py, pw, ph] = [cx * k, cy * k, cw * k, ch * k], R = mw, B = mh;
      const pull = (sx, sy, sw, sh, dx, dy, dw, dh) => { if (dw > 0 && dh > 0) cg.drawImage(box, sx, sy, sw, sh, dx, dy, dw, dh); };
      pull(0, 0, 1, bh, 0, py, px, ph); pull(bw - 1, 0, 1, bh, px + pw, py, R - px - pw, ph);
      pull(0, 0, bw, 1, px, 0, pw, py); pull(0, bh - 1, bw, 1, px, py + ph, pw, B - py - ph);
      pull(0, 0, 1, 1, 0, 0, px, py); pull(bw - 1, 0, 1, 1, px + pw, 0, R - px - pw, py);
      pull(0, bh - 1, 1, 1, 0, py + ph, px, B - py - ph); pull(bw - 1, bh - 1, 1, 1, px + pw, py + ph, R - px - pw, B - py - ph);
      cg.drawImage(box, px, py, pw, ph);
      const soft = document.createElement("canvas"); soft.width = mw; soft.height = mh;
      const sg2 = soft.getContext("2d"); sg2.filter = "blur(16px)"; sg2.drawImage(crop, 0, 0);
      cg.drawImage(soft, 0, 0); cg.drawImage(box, px, py, pw, ph);
      const m = document.createElement("canvas"); m.width = mw; m.height = mh;
      const mg = m.getContext("2d"); mg.fillStyle = "#fff"; mg.fillRect(0, 0, mw, mh);
      mg.filter = `blur(${Math.round(edge * k / 2)}px)`; mg.fillStyle = "#000";
      mg.fillRect((cx + edge) * k, (cy + edge) * k, (cw - 2 * edge) * k, (ch - 2 * edge) * k); mg.filter = "none";
      // The smaller original at page size, fading out over the same band.
      const inner = document.createElement("canvas"); inner.width = w; inner.height = h;
      const ig = inner.getContext("2d"); ig.imageSmoothingQuality = "high";
      ig.drawImage(box, x0 + cx, y0 + cy, cw, ch);
      ig.globalCompositeOperation = "destination-in"; ig.filter = `blur(${Math.round(edge / 2)}px)`; ig.fillStyle = "#000";
      ig.fillRect(x0 + cx + edge, y0 + cy + edge, cw - 2 * edge, ch - 2 * edge); ig.filter = "none";
      const id = String(Date.now()) + Math.random().toString(16).slice(2, 6);
      jobs.set(id, { bx: x0, by: y0, dw: bw, dh: bh, alpha: editFeather(sel, w, h, 2), inner, crop });
      return { job: id, image: crop.toDataURL("image/png"), mask: m.toDataURL("image/png"), sel: layer.editMaskPng(sel), place: [x0 / w, y0 / h, bw / w, bh / h] };
    };
    // `region` (shares of the page) stands in for the selection: Live.
    // tight: for a model that takes no mask, the selection's own box with a
    // little room, at its own shape, scaled near a megapixel.
    const tightPrepare = sel => {
      const b = bounds(sel);
      if (!b) throw new Error("Select the part to change first.");
      const [x0, y0, x1, y1] = b, pad = Math.max(16, Math.round(Math.max(x1 - x0, y1 - y0) * 0.08));
      const bx = Math.max(0, x0 - pad), by = Math.max(0, y0 - pad);
      const dw = Math.min(w, x1 + pad) - bx, dh = Math.min(h, y1 + pad) - by;
      const s = Math.min(2, Math.sqrt(1024 * 1024 / (dw * dh)));
      const cw = Math.max(64, Math.round(dw * s / 16) * 16), ch = Math.max(64, Math.round(dh * s / 16) * 16);
      const full = document.createElement("canvas"); full.width = w; full.height = h;
      const fg = full.getContext("2d"); fg.drawImage(image, 0, 0, w, h); fg.drawImage(clean, 0, 0);
      const crop = document.createElement("canvas"); crop.width = cw; crop.height = ch;
      const cg = crop.getContext("2d"); cg.imageSmoothingQuality = "high";
      cg.drawImage(full, bx, by, dw, dh, 0, 0, cw, ch);
      const edge = Math.round(Math.min(48, Math.max(6, Math.max(x1 - x0, y1 - y0) * 0.12)));
      const fade = editFeather(editGrow(sel, w, h, Math.max(8, edge >> 1)), w, h, edge);
      const m = document.createElement("canvas"); m.width = cw; m.height = ch;
      const sub = new Uint8Array(dw * dh);
      for (let y = 0; y < dh; y++) for (let x = 0; x < dw; x++) sub[y * dw + x] = fade[(by + y) * w + bx + x];
      const mc = document.createElement("canvas"); mc.width = dw; mc.height = dh;
      const mcg = mc.getContext("2d"), out = mcg.createImageData(dw, dh);
      for (let i = 0; i < dw * dh; i++) { out.data[i * 4] = out.data[i * 4 + 1] = out.data[i * 4 + 2] = sub[i]; out.data[i * 4 + 3] = 255; }
      mcg.putImageData(out, 0, 0);
      m.getContext("2d").drawImage(mc, 0, 0, cw, ch);
      const id = String(Date.now()) + Math.random().toString(16).slice(2, 6);
      jobs.set(id, { bx, by, side: dw, dw, dh, alpha: fade, near: editGrow(sel, w, h, 40), crop });
      // Where the selection stands in the picture sent: a model with no
      // mask is told, or it changes whoever it likes.
      // The middle of the selected pixels, not of their box: two people
      // standing close share one box.
      let sx = 0, sy = 0, n = 0;
      for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) if (sel[y * w + x] >= 128) { sx += x; sy += y; n++; }
      const mx = (sx / n - bx) / dw, my = (sy / n - by) / dh;
      const across = mx < .45 ? "on the left of" : mx > .55 ? "on the right of" : "";
      const down = my < .4 ? "at the top of" : my > .6 ? "at the bottom of" : "";
      const side = across || down;
      return { side, job: id, image: crop.toDataURL("image/png"), mask: m.toDataURL("image/png"), sel: layer.editMaskPng(sel), place: [x0 / w, y0 / h, (x1 - x0) / w, (y1 - y0) / h] };
    };
    layer.editPrepare = (detail, region, extend, grow, tight) => {
      if (extend) return extendPrepare(extend);
      let sel = state.sel;
      if (grow > 0 && !region) sel = editGrow(sel, w, h, Math.round(Math.max(w, h) * grow));
      if (region) {
        sel = new Uint8Array(w * h);
        const [rx, ry, rw, rh] = [region[0] * w, region[1] * h, region[2] * w, region[3] * h].map(Math.round);
        for (let y = Math.max(0, ry); y < Math.min(h, ry + rh); y++) sel.fill(255, y * w + Math.max(0, rx), y * w + Math.min(w, rx + rw));
      }
      if (tight && !detail) return tightPrepare(sel);
      const b = bounds(sel);
      if (!b) throw new Error("Select the part to change first.");
      const [x0, y0, x1, y1] = b, bw = x1 - x0, bh = y1 - y0;
      const pad = detail ? Math.max(8, Math.max(bw, bh) * 0.15) : Math.max(Math.max(w, h) / 16, (bw + bh) / 4);
      // Up to the page's longer side: capped at the shorter one, a tall
      // selection (a whole standing person) lost its top and bottom, and
      // the model never saw them (a hair cap and an old shoe stayed).
      // Where the square is past the page's edge it is grey and unmasked.
      let side = Math.floor(Math.min(Math.max(w, h), Math.max(detail ? 64 : 512, Math.max(bw, bh) + 2 * pad)));
      side -= side % 16;
      const cx = (x0 + x1) >> 1, cy = (y0 + y1) >> 1;
      const place = (c, n) => side <= n ? Math.min(Math.max(0, c - (side >> 1)), n - side) : Math.max(n - side, Math.min(0, c - (side >> 1)));
      const bx = place(cx, w), by = place(cy, h);
      const full = document.createElement("canvas"); full.width = w; full.height = h;
      const fg = full.getContext("2d");
      fg.drawImage(image, 0, 0, w, h); fg.drawImage(clean, 0, 0);
      const size = 1024, crop = document.createElement("canvas"); crop.width = crop.height = detail ? side : size;
      const cg = crop.getContext("2d"); cg.imageSmoothingQuality = "high";
      cg.fillStyle = "#808080"; cg.fillRect(0, 0, crop.width, crop.height);
      const k = crop.width / side;
      cg.drawImage(full, 0, 0, w, h, -bx * k, -by * k, w * k, h * k);
      // A soft edge that grows with the selection, so a change fades into
      // what is round it instead of ending in a seam (most seen at Refine).
      // The model gets it (Differential Diffusion: less change towards the
      // edge) and the answer is pasted back with the same one.
      const edge = Math.round(Math.min(48, Math.max(6, Math.max(bw, bh) * 0.12)));
      const fade = editFeather(editGrow(sel, w, h, Math.max(8, edge >> 1)), w, h, edge);
      const soft = maskCanvas(cropMask(fade, bx, by, side), side);
      const m = document.createElement("canvas"); m.width = m.height = size;
      const mg = m.getContext("2d"); mg.imageSmoothingQuality = "high"; mg.drawImage(soft, 0, 0, size, size);
      const id = String(Date.now()) + Math.random().toString(16).slice(2, 6);
      // Pasted back with the selection as it was when Fix was pressed.
      jobs.set(id, { bx, by, side, alpha: fade, near: editGrow(sel, w, h, 40), crop });
      // The selection as it was, kept with a result so it can be redone later.
      return { job: id, image: crop.toDataURL("image/png"), mask: m.toDataURL("image/png"), sel: layer.editMaskPng(sel), place: [x0 / w, y0 / h, bw / w, bh / h] };
    };
    // "changed": for a model that redraws the whole square (Ideogram), keep
    // only what it changed near the selection; otherwise cut at the selection.
    const changedNear = (job, img) => {
      // The crop is a square, or for a tight crop the selection's own box.
      const cw = job.crop.width, ch = job.crop.height, c = document.createElement("canvas"); c.width = cw; c.height = ch;
      const g = c.getContext("2d"); g.drawImage(img, 0, 0, cw, ch);
      const after = g.getImageData(0, 0, cw, ch).data, before = job.crop.getContext("2d").getImageData(0, 0, cw, ch).data;
      let diff = new Uint8Array(cw * ch);
      for (let i = 0; i < cw * ch; i++) diff[i] = Math.max(Math.abs(after[i * 4] - before[i * 4]), Math.abs(after[i * 4 + 1] - before[i * 4 + 1]), Math.abs(after[i * 4 + 2] - before[i * 4 + 2]));
      diff = editBoxBlur(diff, cw, ch, 2).map(v => v > 12 ? 255 : 0);
      diff = editGrow(editGrow(diff, cw, ch, 5), cw, ch, -2);
      // Back to page size, inside the crop only.
      const m = document.createElement("canvas"); m.width = cw; m.height = ch;
      const mg = m.getContext("2d"), md = mg.createImageData(cw, ch);
      for (let i = 0; i < cw * ch; i++) { md.data[i * 4] = md.data[i * 4 + 1] = md.data[i * 4 + 2] = diff[i]; md.data[i * 4 + 3] = 255; }
      mg.putImageData(md, 0, 0);
      const full = document.createElement("canvas"); full.width = w; full.height = h;
      full.getContext("2d").drawImage(m, job.bx, job.by, job.dw ?? job.side, job.dh ?? job.side);
      const d = full.getContext("2d").getImageData(0, 0, w, h).data, out = new Uint8Array(w * h);
      for (let i = 0; i < w * h; i++) out[i] = Math.min(d[i * 4], job.near[i]);
      return editFeather(out, w, h, 3);
    };
    // The selected part of the page as seen (kept layers, no unkept answer),
    // cut to the selection's box: a reference picture for Ideogram.
    layer.editSelectionPng = () => {
      const b = bounds(state.sel);
      if (!b) throw new Error("Select the part to use as the reference first.");
      const [x0, y0, x1, y1] = b, c = document.createElement("canvas"); c.width = x1 - x0; c.height = y1 - y0;
      const g = c.getContext("2d");
      g.drawImage(image, x0, y0, c.width, c.height, 0, 0, c.width, c.height);
      g.drawImage(clean, x0, y0, c.width, c.height, 0, 0, c.width, c.height);
      return c.toDataURL("image/png");
    };
    layer.editDone = id => jobs.delete(id);
    layer.editPaste = async (id, src, mode) => {
      const job = jobs.get(id);
      if (!job) throw new Error("The take this answer was made for is no longer open, so it could not be put on the page.");
      // Kept for the next answer to the same Fix; dropped by editDone.
      const img = await load(src);
      const alpha = mode === "changed" ? changedNear(job, img) : job.alpha;
      const c = document.createElement("canvas"); c.width = w; c.height = h;
      const g = c.getContext("2d"); g.imageSmoothingQuality = "high";
      g.drawImage(img, job.bx, job.by, job.dw ?? job.side, job.dh ?? job.side);
      if (job.inner) g.drawImage(job.inner, 0, 0);
      const data = g.getImageData(0, 0, w, h);
      for (let i = 0; i < w * h; i++) data.data[i * 4 + 3] = Math.min(data.data[i * 4 + 3], alpha[i]);
      g.putImageData(data, 0, 0);
      // A small picture of the changed square, over what is under it.
      const t = document.createElement("canvas"); t.width = t.height = 96;
      const tg = t.getContext("2d"); tg.imageSmoothingQuality = "high";
      for (const source of [image, comp, c]) tg.drawImage(source, job.bx, job.by, job.dw ?? job.side, job.dh ?? job.side, 0, 0, 96, 96);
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
