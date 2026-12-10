/* Draw the selected page's lettering at image resolution.
 * The font, ordering, panel bounds and source image determine every pixel.
 */

function wrapComicText(ctx, text, width, maxLines) {
  const lines = [];
  const clusters = new Intl.Segmenter(undefined, { granularity: "grapheme" });
  for (const paragraph of text.split(/\r\n|\n|\r/)) {
    let line = "";
    let lastSpace = 0;
    for (const { segment } of clusters.segment(paragraph)) {
      if (line && ctx.measureText(line + segment).width > width) {
        if (lines.length + 1 >= maxLines) return null;
        if (lastSpace > 0) {
          lines.push(line.slice(0, lastSpace).trimEnd());
          line = line.slice(lastSpace).trimStart();
        } else {
          lines.push(line);
          line = "";
        }
        lastSpace = 0;
      }
      line += segment;
      if (/\s/u.test(segment)) lastSpace = line.length;
    }
    if (lines.length >= maxLines) return null;
    lines.push(line);
  }
  return lines;
}

function comicStyle(row) {
  const style = row.style ?? {};
  const shapes = ["oval", "rounded", "box", "cloud", "burst", "plain"];
  const tailStyles = ["straight", "curved", "dots", "none"];
  return {
    ...style,
    shape: shapes.includes(style.shape) ? style.shape :
      ({balloon:"rounded", thought:"cloud", caption:"box", sfx:"plain"})[row.kind],
    tail_style: tailStyles.includes(style.tail_style) ? style.tail_style :
      (row.kind === "thought" ? "dots" : "straight"),
  };
}

function fitComicLabel(ctx, row, style, width, height, scale, size, fixedWidth, fixedHeight) {
  const effect = row.kind === "sfx";
  const outline = (style.outline_width ?? (effect && style.shape === "plain" ? 5 : 0)) * scale;
  const padding = Math.max((style.shape === "plain" ? 5 : 9) * scale, outline/2+scale);
  const inset = ({oval:.75, cloud:.86, burst:.70})[style.shape] ?? 1;
  const usable = width * inset - 2 * padding;
  const weight = style.treatment?.includes("bold") ? 800 : style.treatment ? 400 : effect ? 800 : 600;
  const italic = style.treatment?.includes("italic") ? "italic " : "";
  const font = italic + weight + " " + size + "px Inter, 'Segoe UI', sans-serif";
  ctx.font = font;
  const lineHeight = Math.ceil(size * 1.16);
  const vInset = style.shape === "oval" || style.shape === "burst" ? .78 : 1;
  const maxLines = Math.floor((height * vInset - 2 * padding) / lineHeight);
  if (maxLines < 1 || usable < 1) return null;
  const text = row.text.trim();
  const lines = effect && !/\s/u.test(text)
    ? [text] : wrapComicText(ctx, text, usable, maxLines);
  if (!lines) return null;
  const measure = Math.max(...lines.map(line => ctx.measureText(line).width));
  if (measure > usable) return null;
  return { lines, lineHeight, font, padding, inset, kind: row.kind, shape: style.shape,
    align: ["left", "center", "right"].includes(style.align) ? style.align :
      (effect || row.kind === "caption" ? "left" : "center"),
    ink: /^#[0-9a-f]{6}$/i.test(style.ink) ? style.ink : (effect ? "#fff4ce" : "#161319"),
    fill: /^#[0-9a-f]{6}$/i.test(style.fill) ? style.fill : (row.kind === "caption" ? "#fff0ca" : "#fffdf7"),
    outline,
    outlineColor: /^#[0-9a-f]{6}$/i.test(style.outline_color) ? style.outline_color : "#231e22",
    w: fixedWidth ? width : (measure + 2 * padding) / inset,
    h: fixedHeight ? height : (lines.length * lineHeight + 2 * padding) / vInset };
}

function comicClamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function comicPanelMargin(panel, scale) {
  return Math.max(4 * scale, Math.min(panel.w, panel.h) * .035);
}

function comicLabels(ctx, rows, panel, scale, number) {
  const gap = 7 * scale;
  const margin = comicPanelMargin(panel, scale);
  const left = panel.x + margin, right = panel.x + panel.w - margin;
  const top = panel.y + margin, bottom = panel.y + panel.h - margin;
  const styles = rows.map(comicStyle);
  const tails = rows.filter((row, index) => (row.kind === "balloon" || row.kind === "thought")
    && styles[index].shape !== "plain" && styles[index].tail_style !== "none");
  const sides = new Map();
  const anchors = { left: .25, center: .5, right: .75 };
  const speaker = row => row.speaker?.trim().toLocaleLowerCase();
  for (const row of tails) {
    const name = speaker(row);
    if (name && anchors[row.tail] !== undefined && !sides.has(name)) sides.set(name, anchors[row.tail]);
  }
  let turn = 0;
  for (const row of tails) {
    const name = speaker(row);
    const side = anchors[row.tail] ?? (name ? sides.get(name) : undefined)
      ?? (tails.length === 1 ? .28 : [ .25, .75 ][turn++ % 2]);
    if (name) sides.set(name, side);
    sides.set(row, side);
  }

  const labels = [];
  const occupiedBottom = label => Math.max(label.y + label.h, label.autoTip ? label.tip.y : 0);
  const collides = (x, y, label) => labels.some(other =>
    x < other.x + other.w + gap && x + label.w + gap > other.x
    && y < occupiedBottom(other) + gap && y + label.h + gap > other.y);
  for (const [index, row] of rows.entries()) {
    const style = styles[index];
    const effect = row.kind === "sfx";
    const side = sides.get(row);
    const sideX = panel.x + panel.w * (side ?? (effect ? .8 : .22));
    const preferredY = effect ? panel.y + panel.h * .70 : top;
    const prior = labels.at(-1);
    const earliest = effect || !prior || prior.kind === "sfx" ? top :
      prior.y + (sideX <= prior.x + prior.w / 2 ? gap : 0);
    const maxWidth = right - left;
    const widths = style.width ? [Math.min(maxWidth, panel.w * comicClamp(style.width, 10, 100) / 100)]
      : effect || side === undefined ? [maxWidth]
      : [maxWidth * (tails.length < 2 ? .68 : .48), maxWidth * .75, maxWidth];
    const height = style.height ? Math.min(bottom-top, panel.h*comicClamp(style.height, 5, 100)/100) : bottom-top;
    const requestedSize = style.font_size ? comicClamp(style.font_size, 8, 180) : null;
    const sizes = requestedSize === null ?
      [Math.floor((effect ? 36 : 27)*scale), Math.ceil(12*scale)] :
      [Math.round(requestedSize*scale), Math.round(requestedSize*scale)];
    let result;
    for (let size = Math.max(1, sizes[0]); size >= Math.max(1, sizes[1]) && !result; size--) {
      for (const width of widths) {
        const label = fitComicLabel(ctx, row, style, width, height, scale, size, style.width, style.height);
        if (!label) continue;
        const center = row.position ? panel.x + row.position.x * panel.w
          : side !== undefined || effect ? sideX : left + label.w / 2;
        const x = comicClamp(center - label.w / 2, left, right - label.w);
        const limit = bottom - label.h - (side === undefined ? 0 : gap);
        const y = row.position ? comicClamp(panel.y + row.position.y * panel.h - label.h / 2, top, bottom - label.h)
          : Math.min(limit, Math.max(earliest, preferredY));
        const heights = row.position ? [y] : [
          y, ...labels.map(other => occupiedBottom(other) + gap).filter(other => other >= y).sort((a,b) => a-b),
        ];
        const available = heights.find(at => at >= top && (row.position || (at >= earliest && at <= limit && !collides(x, at, label))));
        if (available === undefined) continue;
        const tip = side === undefined ? null : row.tip ? {
          x: comicClamp(panel.x + row.tip.x * panel.w, left, right),
          y: comicClamp(panel.y + row.tip.y * panel.h, top, bottom),
        } : {
          x: comicClamp(sideX, left, right),
          y: Math.min(bottom, available + label.h + 17 * scale),
        };
        result = { ...label, x, y: available, tip, autoTip: tip !== null && !row.tip,
          tailOrigin: row.tail_origin, tailStyle: style.tail_style,
          tailWidth: comicClamp(style.tail_width || 12, 2, 80) * scale, row: row.index ?? index };
        break;
      }
    }
    if (!result) throw new Error(`Lettering ${(row.index ?? index)+1} in panel ${number} does not fit. Adjust its size or width, or shorten a line.`);
    labels.push(result);
  }
  return labels;
}

function comicTailBase(label, scale) {
  const {x, y, w, h, tip, tailOrigin, shape} = label;
  const midX = x + w / 2, midY = y + h / 2;
  let vx = (tailOrigin ? (tailOrigin.x - .5) * w : tip.x - midX) / (w / 2);
  let vy = (tailOrigin ? (tailOrigin.y - .5) * h : tip.y - midY) / (h / 2);
  if (Math.hypot(vx, vy) < .001) { vx = 0; vy = 1; }
  let distance;
  if (shape === "oval") {
    distance = 1 / Math.hypot(vx, vy);
  } else if (shape === "burst") {
    const step = Math.PI / 12;
    const angle = (Math.atan2(vy,vx) + Math.PI * 2) % (Math.PI * 2);
    const i = Math.floor(angle / step);
    const r1 = i % 2 ? .77 : 1, r2 = i % 2 ? 1 : .77;
    const local = angle - i * step;
    distance = r1*r2*Math.sin(step) / (r2*Math.sin(step-local) + r1*Math.sin(local)) / Math.hypot(vx,vy);
  } else {
    // Find the edge of the same rounded rectangle used to paint the body.
    const radius = shape === "rounded" ? Math.min(h*.37,w*.24) : shape === "box" ? 2*scale : 0;
    let outer = 1 / Math.max(Math.abs(vx), Math.abs(vy));
    let inner = 0;
    for (let i = 0; i < 20; i++) {
      const test = (inner + outer) / 2;
      const edgeX = Math.max(0, Math.abs(vx*test)*w/2 - (w/2-radius));
      const edgeY = Math.max(0, Math.abs(vy*test)*h/2 - (h/2-radius));
      if (Math.hypot(edgeX,edgeY) <= radius) inner = test;
      else outer = test;
    }
    distance = outer;
  }
  const base = { x:midX + vx * distance * w/2, y:midY + vy * distance * h/2 };
  // The width of the tail mouth runs across the direction from the body to the tip.
  const length = Math.hypot(base.x-midX,base.y-midY) || 1;
  return { ...base, dx: -(base.y-midY)/length, dy: (base.x-midX)/length };
}

function comicCloud(ctx, x, y, width, height, scale) {
  const edges = [
    [x, y, x + width, y, 0, -1],
    [x + width, y, x + width, y + height, 1, 0],
    [x + width, y + height, x, y + height, 0, 1],
    [x, y + height, x, y, -1, 0],
  ];
  ctx.beginPath();
  ctx.moveTo(x, y);
  for (const [ax, ay, bx, by, nx, ny] of edges) {
    const segments = Math.max(2, Math.ceil(Math.hypot(bx - ax, by - ay) / (32 * scale)));
    for (let index = 0; index < segments; index++) {
      const mid = (index + .5) / segments;
      const end = (index + 1) / segments;
      ctx.quadraticCurveTo(ax + (bx - ax) * mid + nx * 9 * scale,
        ay + (by - ay) * mid + ny * 9 * scale, ax + (bx - ax) * end, ay + (by - ay) * end);
    }
  }
  ctx.closePath();
}

function comicBodyPath(ctx, label, scale) {
  const {x,y,w,h,shape} = label;
  if (shape === "cloud") {
    const inset = 4 * scale;
    comicCloud(ctx,x+inset,y+inset,w-2*inset,h-2*inset,scale);
    return;
  }
  ctx.beginPath();
  if (shape === "oval") {
    ctx.ellipse(x+w/2,y+h/2,w/2,h/2,0,0,Math.PI*2);
  } else if (shape === "burst") {
    for (let i=0;i<24;i++) {
      const radius = i%2 ? .77 : 1;
      const angle = i*Math.PI/12;
      const at = [x+w/2+Math.cos(angle)*w/2*radius, y+h/2+Math.sin(angle)*h/2*radius];
      if (i===0) ctx.moveTo(...at);
      else ctx.lineTo(...at);
    }
    ctx.closePath();
  } else {
    ctx.roundRect(x,y,w,h,shape === "box" ? 2*scale : Math.min(h*.37,w*.24));
  }
}

function paintComicTail(ctx, label, base, scale, coverSeam) {
  const { tip, tailStyle, tailWidth, w, h } = label;
  const spread = Math.min(tailWidth/2,w*.28,h*.44);
  const dx = base.dx * spread, dy = base.dy * spread;
  const distance = Math.hypot(tip.x-base.x,tip.y-base.y);
  if (tailStyle === "dots") {
    if (coverSeam) return;
    const radius = Math.min(spread*.64,distance*.12);
    for (const [step, factor] of [[.33,1],[.68,.68],[1,.42]]) {
      ctx.beginPath();
      ctx.arc(base.x+(tip.x-base.x)*step,base.y+(tip.y-base.y)*step,radius*factor,0,Math.PI*2);
      ctx.fill();
      ctx.stroke();
    }
    return;
  }
  const vx = (tip.x-base.x)/(distance || 1), vy = (tip.y-base.y)/(distance || 1);
  // Extend the filled tail a little into the body after stroking it, to clear the join.
  const overlap = coverSeam ? 3*scale : 1.5*scale;
  const x = base.x-vx*overlap, y = base.y-vy*overlap;
  ctx.beginPath();
  ctx.moveTo(x-dx,y-dy);
  if (tailStyle === "curved") {
    const curve = Math.min(distance*.23,20*scale);
    const cx = (base.x+tip.x)/2 + base.dx*curve, cy = (base.y+tip.y)/2 + base.dy*curve;
    ctx.quadraticCurveTo(cx-dx*.55,cy-dy*.55,tip.x,tip.y);
    ctx.quadraticCurveTo(cx+dx*.55,cy+dy*.55,x+dx,y+dy);
  } else {
    ctx.lineTo(tip.x,tip.y);
    ctx.lineTo(x+dx,y+dy);
  }
  ctx.closePath();
  ctx.fill();
  if (!coverSeam) ctx.stroke();
}

function paintComicLabel(ctx, label, scale) {
  const { x, y, w, h, shape, tip, padding, font, lines, lineHeight, align, ink, fill, inset, outline, outlineColor } = label;
  ctx.save();
  ctx.lineWidth = 2.3 * scale;
  ctx.lineJoin = "round";
  ctx.strokeStyle = "#231e22";
  ctx.fillStyle = fill;
  const base = tip ? comicTailBase(label, scale) : null;
  const visibleTip = tip && (tip.x < x || tip.x > x+w || tip.y < y || tip.y > y+h);
  if (visibleTip) paintComicTail(ctx,label,base,scale,false);
  if (shape !== "plain") {
    comicBodyPath(ctx,label,scale);
    ctx.fill();
    ctx.stroke();
  }
  if (visibleTip) paintComicTail(ctx,label,base,scale,true);

  ctx.font = font;
  ctx.textAlign = align;
  ctx.textBaseline = "middle";
  ctx.fillStyle = ink;
  const edge = (1-inset)*w/2 + padding;
  const textX = align === "left" ? x+edge : align === "right" ? x+w-edge : x+w/2;
  const textTop = y + (h-lines.length*lineHeight)/2;
  lines.forEach((line, index) => {
    const textY = textTop + (index + .53) * lineHeight;
    if (outline > 0) {
      ctx.lineWidth = outline;
      ctx.strokeStyle = outlineColor;
      ctx.strokeText(line, textX, textY);
    }
    ctx.fillText(line, textX, textY);
  });
  ctx.restore();
}

function paintComicLettering(canvas, plan, width, height, image) {
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (image) ctx.drawImage(image, 0, 0);
  const scale = Math.min(width / 1024, height / 1536);
  const xf = width / plan.width;
  const yf = height / plan.height;
  const panels = plan.panels.map(({number, panel, bounds, rows}) => {
    const { x, y, w, h } = {x:bounds.x * xf, y:bounds.y * yf, w:bounds.w * xf, h:bounds.h * yf};
    if (!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= width + .01 && y + h <= height + .01)) {
      throw new Error("Panel " + number + " does not fit the saved image.");
    }
    const labels = comicLabels(ctx, rows, {x,y,w,h}, scale, number);
    return { x, y, w, h, panel, number, labels };
  });
  drawComicPanels(ctx, panels, scale);
  return panels;
}

function drawComicPanels(ctx, panels, scale) {
  for (const panel of panels) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(panel.x, panel.y, panel.w, panel.h);
    ctx.clip();
    panel.labels.forEach(label => paintComicLabel(ctx, label, scale));
    ctx.restore();
  }
}

async function loadComicImage(source) {
  await Promise.all([document.fonts.load("600 27px Inter"), document.fonts.load("800 36px Inter")]);
  const image = new Image();
  image.src = source;
  await image.decode();
  return image;
}

async function drawComicLettering(source, plan) {
  const image = await loadComicImage(source);
  const canvas = document.createElement("canvas");
  paintComicLettering(canvas, plan, image.naturalWidth, image.naturalHeight, image);
  return canvas.toDataURL("image/png").split(",")[1];
}

async function previewComicLettering(layer, plan) {
  layer.pendingPlan = plan;
  if (layer.previewDragging) return;
  const image = layer.parentElement.querySelector("#comicRenderImage");
  const input = layer.querySelector("textarea");
  const status = layer.querySelector("[role=status]");
  if (!image || !input) return;
  const token = {};
  layer.previewToken = token;
  const sync = () => {
    if (!layer.isConnected) {
      observer.disconnect();
      return;
    }
    Object.assign(layer.style, { left: image.offsetLeft + "px", top: image.offsetTop + "px",
      width: image.offsetWidth + "px", height: image.offsetHeight + "px" });
  };
  const observer = layer.previewObserver ?? new ResizeObserver(sync);
  if (!layer.previewObserver) {
    layer.previewObserver = observer;
    observer.observe(image);
    sync();
  }
  try {
    await Promise.all([image.decode(), document.fonts.load("600 27px Inter"), document.fonts.load("800 36px Inter")]);
    if (layer.previewToken !== token || !layer.isConnected || layer.previewDragging) return;
    const width = image.naturalWidth, height = image.naturalHeight;
    const canvas = document.createElement("canvas");
    canvas.setAttribute("aria-hidden", "true");
    const panels = paintComicLettering(canvas, plan, width, height);
    const focused = layer.querySelector(".comic-proof-handle:focus")?.dataset.control;
    layer.querySelectorAll("canvas,.comic-proof-handle").forEach(node => node.remove());
    layer.prepend(canvas);
    status.textContent = plan.editable ? "" : "Preview uses this render’s original panel layout.";
    if (!plan.editable) return;
    const sendEvent = event => {
      input.value = JSON.stringify(event);
      input.dispatchEvent(new Event("input",{bubbles:true}));
    };
    layer.pinLettering = index => {
      const panel = panels.find(panel => panel.panel === index);
      if (!panel) return;
      sendEvent({kind:"pin",panel:index,positions:panel.labels.map(label => [
        label.row,{x:(label.x+label.w/2-panel.x)/panel.w,y:(label.y+label.h/2-panel.y)/panel.h},
      ])});
    };
    layer.aimTail = (panelIndex, row, button) => {
      const panel = panels.find(panel => panel.panel === panelIndex);
      if (!panel?.labels.some(label => label.row === row && label.tip)) return;
      layer.cancelTailAim?.();
      const listeners = new AbortController();
      const stop = () => {
        listeners.abort();
        layer.classList.remove("aiming-tail");
        layer.cancelTailAim = null;
        status.textContent = "";
        button?.focus({preventScroll:true});
      };
      layer.cancelTailAim = stop;
      layer.classList.add("aiming-tail");
      status.textContent = "Click the speaker in this panel to aim the tail. Esc cancels.";
      layer.tabIndex = -1;
      layer.focus({preventScroll:true});
      const options = {capture:true, signal:listeners.signal};
      layer.addEventListener("pointerdown", event => event.stopPropagation(), options);
      layer.addEventListener("keydown", event => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        stop();
      }, options);
      layer.addEventListener("click", event => {
        event.stopPropagation();
        const bounds = layer.getBoundingClientRect();
        const x = ((event.clientX - bounds.left) * width / bounds.width - panel.x) / panel.w;
        const y = ((event.clientY - bounds.top) * height / bounds.height - panel.y) / panel.h;
        if (x < 0 || x > 1 || y < 0 || y > 1) return;
        stop();
        sendEvent({kind:"tip",panel:panelIndex,row,x,y});
      }, options);
    };
    const scale = Math.min(width / 1024, height / 1536);
    const handles = new Map();
    const addHandle = (panel, label, kind, px, py) => {
      const handle = document.createElement("button");
      const id = `${panel.panel}-${label.row}-${kind}`;
      const name = kind === "tip" ? "Tail tip" : kind === "origin" ? "Tail origin" :
        label.kind === "sfx" ? "Sound effect" : "Lettering";
      handle.type = "button";
      handle.className = "comic-proof-handle " + kind;
      handle.dataset.control = id;
      const wording = label.lines.join(" ");
      const accessibleName = `${name}, panel ${panel.number}: ${wording}`;
      handle.title = kind === "position" ? accessibleName + " (drag to move, scroll to resize)" : accessibleName;
      handle.setAttribute("aria-label", accessibleName);
      const showAt = (x, y) => {
        handle.style.left = x / width * 100 + "%";
        handle.style.top = y / height * 100 + "%";
      };
      handles.set(id,showAt);
      const send = (x, y) => {
        const bounds = kind === "origin" ? label : panel;
        sendEvent({panel: panel.panel, row: label.row, kind,
          x: comicClamp((x-bounds.x) / bounds.w, 0, 1),
          y: comicClamp((y-bounds.y) / bounds.h, 0, 1)});
      };
      if (kind === "position") {
        handle.style.width = label.w / width * 100 + "%";
        handle.style.height = label.h / height * 100 + "%";
      }
      showAt(px,py);
      let from;
      let moved = false;
      let tracking;
      const original = {x: label.x, y: label.y, tip: label.tip, tailOrigin: label.tailOrigin};
      const margin = comicPanelMargin(panel,scale);
      const refresh = () => {
        const ctx = canvas.getContext("2d");
        ctx.clearRect(0,0,width,height);
        drawComicPanels(ctx,panels,scale);
        const key = `${panel.panel}-${label.row}-`;
        handles.get(key+"position")(label.x+label.w/2,label.y+label.h/2);
        if (label.tip) {
          const base = comicTailBase(label,scale);
          handles.get(key+"origin")(base.x,base.y);
          handles.get(key+"tip")(label.tip.x,label.tip.y);
        }
      };
      const paintAt = (x,y) => {
        if (kind === "tip") {
          label.tip = {
            x:comicClamp(x,panel.x+margin,panel.x+panel.w-margin),
            y:comicClamp(y,panel.y+margin,panel.y+panel.h-margin),
          };
        } else if (kind === "origin") {
          label.tailOrigin = {
            x:comicClamp((x-label.x)/label.w,0,1), y:comicClamp((y-label.y)/label.h,0,1),
          };
        } else {
          label.x = comicClamp(x-label.w/2,panel.x+margin,panel.x+panel.w-margin-label.w);
          label.y = comicClamp(y-label.h/2,panel.y+margin,panel.y+panel.h-margin-label.h);
          if (label.autoTip) label.tip = {
            x:original.tip.x, y:Math.min(panel.y+panel.h-margin,label.y+label.h+17*scale),
          };
        }
        refresh();
      };
      handle.addEventListener("pointerdown", event => {
        if (event.button !== 0 || layer.previewDragging) return;
        from = {x:event.clientX, y:event.clientY};
        moved = false;
        layer.previewDragging = true;
        tracking = new AbortController();
        const options = { signal: tracking.signal, capture: true };
        window.addEventListener("pointermove", track, options);
        window.addEventListener("pointerup", finish, options);
        window.addEventListener("pointercancel", cancel, options);
        window.addEventListener("blur", cancel, { signal: tracking.signal });
      });
      const move = event => {
        const box = layer.getBoundingClientRect();
        return [comicClamp(px + (event.clientX-from.x)*width/box.width,panel.x,panel.x+panel.w),
          comicClamp(py + (event.clientY-from.y)*height/box.height,panel.y,panel.y+panel.h)];
      };
      const track = event => {
        if (!layer.isConnected || !(event.buttons & 1)) cancel();
        else paintAt(...move(event));
      };
      const release = () => {
        tracking.abort();
        from = null;
        layer.previewDragging = false;
      };
      const finish = event => {
        const next = move(event);
        release();
        if (Math.hypot(next[0]-px,next[1]-py) > 1) {
          moved = true;
          paintAt(...next);
          send(...next);
        } else if (layer.pendingPlan !== plan) {
          previewComicLettering(layer,layer.pendingPlan);
        }
      };
      const cancel = () => {
        release();
        Object.assign(label,original);
        refresh();
        if (layer.isConnected && layer.pendingPlan !== plan) previewComicLettering(layer,layer.pendingPlan);
      };
      handle.addEventListener("keydown", event => {
        const direction = {ArrowLeft:[-1,0], ArrowRight:[1,0], ArrowUp:[0,-1], ArrowDown:[0,1]}[event.key];
        if (!direction) return;
        event.preventDefault();
        const step = event.shiftKey ? 12 : 3;
        send(px+direction[0]*step,py+direction[1]*step);
      });
      // The wheel over a piece of lettering sets its type size, in page pixels.
      if (kind === "position") handle.addEventListener("wheel", event => {
        event.preventDefault();
        const now = parseInt(/(\d+)px/.exec(label.font)?.[1] ?? "0", 10) / scale;
        if (!now || !event.deltaY) return;
        const step = Math.max(1, Math.round(now * .08));
        sendEvent({kind:"size", panel:panel.panel, row:label.row,
          x:comicClamp(Math.round(now + (event.deltaY < 0 ? step : -step)), 8, 180)});
      }, {passive:false});
      handle.addEventListener("click", () => {
        if (!moved) sendEvent({kind:"select",panel:panel.panel,row:label.row});
        moved = false;
      });
      layer.append(handle);
      if (id === focused) handle.focus({preventScroll:true});
    };
    for (const panel of panels) {
      for (const label of panel.labels) {
        addHandle(panel,label,"position",label.x+label.w/2,label.y+label.h/2);
        if (label.tip) {
          const base = comicTailBase(label,scale);
          addHandle(panel,label,"origin",base.x,base.y);
          addHandle(panel,label,"tip",label.tip.x,label.tip.y);
        }
      }
    }
  } catch (error) {
    if (layer.previewToken === token && layer.isConnected) {
      layer.pinLettering = null;
      layer.aimTail = null;
      layer.cancelTailAim?.();
      layer.querySelectorAll("canvas,.comic-proof-handle").forEach(node => node.remove());
      status.textContent = error.message || String(error);
    }
  }
}
