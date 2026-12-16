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
  // Left on Auto, a piece is lettered in the bundled comic faces. A chosen
  // family is one installed on the computer; a missing one falls back.
  const chosen = /^[\w -]{1,60}$/.test(style.font ?? "") ? style.font : comicAutoFont(row.kind);
  // Bangers has one weight; asking for more makes the browser smear a fake bold.
  const weight = chosen === "Bangers" ? 400
    : style.treatment?.includes("bold") ? 800 : style.treatment ? 400 : effect ? 800 : 600;
  const italic = style.treatment?.includes("italic") ? "italic " : "";
  const font = italic + weight + " " + size + `px "${chosen}", Inter, 'Segoe UI', sans-serif`;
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
opacity: style.opacity, blend: style.blend,
    w: fixedWidth ? width : (measure + 2 * padding) / inset,
    h: fixedHeight ? height : (lines.length * lineHeight + 2 * padding) / vInset };
}

function comicClamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

// Convert the pointer delta into the box's axes. The opposite corner or
// edge stays anchored, including on a rotated piece.
function resizeComicBox(label, panel, dx, dy, fx, fy, pageWidth, pageHeight, scale) {
  const radians = label.rotation * Math.PI / 180;
  const cos = Math.cos(radians), sin = Math.sin(radians);
  const horizontal = fx === 0 ? -1 : 1;
  const vertical = fy === .5 ? 0 : fy === 0 ? -1 : 1;
  const u = dx * cos + dy * sin, v = dy * cos - dx * sin;
  const percent = (pixels, reference, available) =>
    comicClamp(Math.round(pixels / reference * 100), 2, Math.max(2, Math.min(400, Math.floor(available / reference * 100))));
  const width = percent(label.w + horizontal * u, panel.w, pageWidth - 8 * scale);
  const height = percent(label.h + vertical * v, panel.h, pageHeight - 8 * scale);
  const w = panel.w * width / 100, h = panel.h * height / 100;
  const x = horizontal * (w - label.w) / 2, y = vertical * (h - label.h) / 2;
  return {
    width, height,
    x: (label.x + label.w / 2 + x * cos - y * sin - panel.x) / panel.w,
    y: (label.y + label.h / 2 + x * sin + y * cos - panel.y) / panel.h,
  };
}

function comicPanelMargin(panel, scale) {
  return Math.max(4 * scale, Math.min(panel.w, panel.h) * .035);
}

// A canvas draws with a fallback face until the chosen one has loaded, so
// every face the page uses is loaded before the first stroke.
function comicAutoFont(kind) {
  return kind === "sfx" ? "Bangers" : "Comic Neue";
}

function comicFonts(plan) {
  const families = new Set(["Inter", "Comic Neue", "Bangers"]);
  for (const panel of plan.panels ?? []) for (const row of panel.rows ?? []) {
    if (/^[\w -]{1,60}$/.test(row.style?.font ?? "")) families.add(row.style.font);
  }
  return Promise.all([...families].flatMap(family => ["400", "600", "800", "italic 400", "italic 800"]
    .map(face => document.fonts.load(`${face} 27px "${family}"`).catch(() => {}))));
}

// `page` is the whole page's size; without one the panel's own far corner
// stands in, so a placed piece is held to the panel.
function comicLabels(ctx, rows, panel, scale, number, page = {w: panel.x + panel.w, h: panel.y + panel.h}, faces = []) {
  const gap = 7 * scale;
  const margin = comicPanelMargin(panel, scale);
  const left = panel.x + margin, right = panel.x + panel.w - margin;
  const top = panel.y + margin, bottom = panel.y + panel.h - margin;
  // Lettering the user has placed may sit anywhere on the page: over a
  // border, in a gutter, across two panels. Only its own page edge holds it.
  const edge = 4 * scale;
  const free = { left: edge, right: page.w - edge, top: edge, bottom: page.h - edge };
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
  // Heads in this panel (found by SAM 3 when the take was lettered):
  // automatic lettering keeps off them while there is room elsewhere.
  const heads = faces.filter(f => f.x < panel.x + panel.w && f.x + f.w > panel.x && f.y < panel.y + panel.h && f.y + f.h > panel.y);
  const onHead = (x, y, label, avoid) => avoid.some(f =>
    x < f.x + f.w && x + label.w > f.x && y < f.y + f.h && y + label.h > f.y);
  // The speaker's head: theirs, where SAM 3 told whose each head is (by
  // full or first name); else, of the heads big enough to be a speaker (a
  // quarter of the biggest, so a far crowd is passed over), the nearest
  // to the speaker's side.
  const biggest = Math.max(0, ...heads.map(f => f.w * f.h));
  const nearest = (list, across) => list
    .sort((a, b) => Math.abs(a.x + a.w / 2 - across) - Math.abs(b.x + b.w / 2 - across))[0];
  const speakerHead = (row, across) => {
    const name = speaker(row);
    const own = name ? heads.filter(f => f.who && [f.who.toLocaleLowerCase(), f.who.toLocaleLowerCase().split(/\s+/)[0]].includes(name)) : [];
    if (own.length) return nearest(own, across);
    // Someone else's head is not the speaker's.
    return nearest(heads.filter(f => f.w * f.h >= biggest * .25 && !(name && f.who)), across);
  };
  // A tail that points at that head's mouth and stops just short of it:
  // under the chin from below, beside the face, or over the head from above.
  const towardHead = (f, box) => {
    const pad = 6 * scale, mouthX = f.x + f.w / 2;
    const tip = box.y >= f.y + f.h * .6
      ? { x: mouthX, y: Math.min(f.y + f.h + pad, box.y - 12 * scale) }
      : box.y + box.h <= f.y + f.h * .4
        ? { x: mouthX, y: comicClamp(f.y - pad, box.y + box.h + 17 * scale, box.y + box.h + 150 * scale) }
        : { x: box.x + box.w / 2 < mouthX ? f.x - pad : f.x + f.w + pad, y: f.y + f.h * .65 };
    return { x: comicClamp(tip.x, panel.x, panel.x + panel.w), y: comicClamp(tip.y, panel.y, panel.y + panel.h) };
  };
  for (const [index, row] of rows.entries()) {
    const style = styles[index];
    const effect = row.kind === "sfx";
    const side = sides.get(row);
    const sideX = panel.x + panel.w * (side ?? (effect ? .8 : .22));
    const preferredY = effect ? panel.y + panel.h * .70 : top;
    const prior = labels.at(-1);
    // Read left to right, then down: a piece left of the one before it goes
    // under it (else the reply on the left read first); if it cannot fit
    // there, a step below its top.
    const behind = prior && sideX <= prior.x + prior.w / 2;
    const earliests = effect || !prior || prior.kind === "sfx" ? [top]
      : behind ? [prior.y + prior.h + gap, prior.y + gap] : [prior.y];
    const maxWidth = right - left;
    const widest = row.position ? free.right - free.left : maxWidth;
    // In a narrow panel a share of its width is a column of one or two
    // words a line that covers the figures; a balloon is at least this wide.
    const least = Math.min(maxWidth, 190 * scale);
    const widths = style.width ? [Math.min(widest, panel.w * comicClamp(style.width, style.fit_to_box ? 2 : 10, 400) / 100)]
      : effect || side === undefined ? [maxWidth]
      : [Math.max(least, maxWidth * (tails.length < 2 ? .68 : .48)), Math.max(least, maxWidth * .75), maxWidth];
    const tallest = row.position ? free.bottom - free.top : bottom - top;
    const height = style.height ? Math.min(tallest, panel.h*comicClamp(style.height, style.fit_to_box ? 2 : 5, 400)/100) : tallest;
    const requestedSize = style.font_size ? comicClamp(style.font_size, 8, 180) : null;
    const sizes = style.fit_to_box ?
      [Math.min(Math.round((requestedSize ?? 180) * scale), Math.floor(height / 1.16)), Math.ceil(4 * scale)] :
      requestedSize === null ?
        [Math.floor((effect ? 36 : 27)*scale), Math.ceil(12*scale)] :
        [Math.round(requestedSize*scale), Math.round(requestedSize*scale)];
    let result;
    for (const avoid of heads.length && !row.position ? [heads, []] : [[]]) {
    for (const earliest of earliests) {
    // Keeping off a head is worth a smaller font, not a tiny one.
    const smallest = Math.max(1, sizes[1], avoid.length ? Math.round(sizes[0] * .8) : 0);
    for (let size = Math.max(1, sizes[0]); size >= smallest && !result; size--) {
      for (const width of widths) {
        const label = fitComicLabel(ctx, row, style, width, height, scale, size, style.width, style.height);
        if (!label) continue;
        const center = row.position ? panel.x + row.position.x * panel.w
          : side !== undefined || effect ? sideX : left + label.w / 2;
        if (row.position && label.w > free.right - free.left) continue;
        const placed = row.position ? comicClamp(center - label.w / 2, free.left, free.right - label.w)
          : comicClamp(center - label.w / 2, left, right - label.w);
        // Off a head: the same height at the panel's left or right edge too.
        const xs = avoid.length ? [placed, left, right - label.w].filter((nx, i, all) => all.indexOf(nx) === i) : [placed];
        const limit = bottom - label.h - (side === undefined ? 0 : gap);
        const y = row.position ? comicClamp(panel.y + row.position.y * panel.h - label.h / 2, free.top, free.bottom - label.h)
          : Math.min(limit, Math.max(earliest, preferredY));
        const heights = row.position ? [y] : [
          y, ...labels.map(other => occupiedBottom(other) + gap)
            .concat(avoid.map(f => f.y + f.h + gap))
            .filter(other => other >= y).sort((a,b) => a-b),
        ];
        let x = placed, available;
        for (const at of heights) {
          if (!row.position && !(at >= top && at >= earliest && at <= limit)) continue;
          const fits = xs.find(nx => row.position || (!collides(nx, at, label) && !onHead(nx, at, label, avoid)));
          if (fits !== undefined) { x = fits; available = at; break; }
        }
        if (available === undefined) continue;
        const tip = side === undefined ? null : row.tip ? {
          x: comicClamp(panel.x + row.tip.x * panel.w, free.left, free.right),
          y: comicClamp(panel.y + row.tip.y * panel.h, free.top, free.bottom),
        } : row.off_panel ? {
          // Said from out of the picture: the tail goes to the panel's side.
          x: x + label.w / 2 < panel.x + panel.w / 2 ? panel.x : panel.x + panel.w,
          y: comicClamp(available + label.h * .6, panel.y, panel.y + panel.h),
        } : speakerHead(row, row.position ? x + label.w / 2 : sideX)
          ? towardHead(speakerHead(row, row.position ? x + label.w / 2 : sideX), { x, y: available, w: label.w, h: label.h })
          : {
          x: row.position ? comicClamp(x + label.w * .3, free.left, free.right) : comicClamp(sideX, left, right),
          y: Math.min(row.position ? free.bottom : bottom, available + label.h + 17 * scale),
        };
        result = { ...label, x, y: available, tip, autoTip: tip !== null && !row.tip,
          free: Boolean(row.position), text: row.text,
          // Only a piece with no tail turns: a tail has to keep pointing at its speaker.
          rotation: tip ? 0 : (row.rotation || 0),
          tailOrigin: row.tail_origin, tailStyle: style.tail_style,
          tailWidth: comicClamp(style.tail_width || 12, 2, 80) * scale, row: row.index ?? index };
        break;
      }
    }
    if (result) break;
    }
    if (result) break;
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

const COMIC_BLENDS = ["multiply", "screen", "overlay", "darken", "lighten", "color-dodge",
  "color-burn", "hard-light", "soft-light", "difference", "luminosity"];

// A piece with an opacity or a blend mode is painted whole on its own sheet
// first, then laid on the page: its fill, outline and words show through
// as one, not each over the other.
function paintComicLabel(ctx, label, scale) {
  const opacity = Number.isInteger(label.opacity) ? comicClamp(label.opacity, 0, 100) / 100 : 1;
  const blend = COMIC_BLENDS.includes(label.blend) ? label.blend : "";
  if (opacity >= 1 && !blend) return paintComicLabelOn(ctx, label, scale);
  const sheet = document.createElement("canvas");
  sheet.width = ctx.canvas.width;
  sheet.height = ctx.canvas.height;
  paintComicLabelOn(sheet.getContext("2d"), label, scale);
  ctx.save();
  ctx.globalAlpha = opacity;
  if (blend) ctx.globalCompositeOperation = blend;
  ctx.drawImage(sheet, 0, 0);
  ctx.restore();
}

function paintComicLabelOn(ctx, label, scale) {
  const { x, y, w, h, shape, tip, padding, font, lines, lineHeight, align, ink, fill, inset, outline, outlineColor } = label;
  ctx.save();
  if (label.rotation) {
    ctx.translate(x+w/2, y+h/2);
    ctx.rotate(label.rotation * Math.PI / 180);
    ctx.translate(-x-w/2, -y-h/2);
  }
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
  // The art goes under the lettering, and again on each redraw (a drag).
  canvas.comicArt = image;
  const scale = Math.sqrt(width * height / (1024 * 1536));
  const xf = width / plan.width;
  const yf = height / plan.height;
  const faces = (plan.faces || []).map(f => ({...f, x:f.x * xf, y:f.y * yf, w:f.w * xf, h:f.h * yf}));
  const panels = plan.panels.map(({number, panel, bounds, rows}) => {
    const { x, y, w, h } = {x:bounds.x * xf, y:bounds.y * yf, w:bounds.w * xf, h:bounds.h * yf};
    if (!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= width + .01 && y + h <= height + .01)) {
      throw new Error("Panel " + number + " does not fit the saved image.");
    }
    const labels = comicLabels(ctx, rows, {x,y,w,h}, scale, number, {w:width, h:height}, faces);
    return { x, y, w, h, panel, number, labels };
  });
  drawComicPanels(ctx, panels, scale);
  return panels;
}

function drawComicPanels(ctx, panels, scale) {
  if (ctx.canvas.comicArt) ctx.drawImage(ctx.canvas.comicArt, 0, 0, ctx.canvas.width, ctx.canvas.height);
  for (const panel of panels) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(panel.x, panel.y, panel.w, panel.h);
    ctx.clip();
    panel.labels.forEach(label => label.free || paintComicLabel(ctx, label, scale));
    ctx.restore();
    // Placed lettering is not cut off at its panel's border.
    panel.labels.forEach(label => label.free && paintComicLabel(ctx, label, scale));
  }
}

async function loadComicImage(source, plan) {
  await comicFonts(plan);
  const image = new Image();
  image.src = source;
  await image.decode();
  return image;
}

async function drawComicLettering(source, plan) {
  const image = await loadComicImage(source, plan);
  const canvas = document.createElement("canvas");
  paintComicLettering(canvas, plan, image.naturalWidth, image.naturalHeight, image);
  return canvas.toDataURL("image/png").split(",")[1];
}

async function previewComicLettering(layer, plan) {
  layer.pendingPlan = plan;
  if (layer.previewDragging) return;
  const image = layer.parentElement.querySelector("#comicRenderImage");
  const input = layer.querySelector("textarea[hidden]");
  const status = layer.querySelector("[role=status]");
  if (!image || !input) return;
  image.draggable = false;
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
    await Promise.all([image.decode(), comicFonts(plan)]);
    if (layer.previewToken !== token || !layer.isConnected || layer.previewDragging) return;
    const width = image.naturalWidth, height = image.naturalHeight;
    const canvas = document.createElement("canvas");
    canvas.setAttribute("aria-hidden", "true");
    // A piece blended with the art needs the art under it on this sheet
    // too; otherwise the sheet stays clear over the picture.
    const blended = plan.panels.some(p => p.rows.some(row => COMIC_BLENDS.includes(row.style?.blend)));
    const panels = paintComicLettering(canvas, plan, width, height, blended ? image : null);
    const focused = layer.querySelector(".comic-proof-handle:focus")?.dataset.control;
    layer.querySelectorAll("canvas,.comic-proof-handle,.comic-letter-ui").forEach(node => node.remove());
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
    const toPage = event => {
      const box = layer.getBoundingClientRect();
      return [(event.clientX - box.left) * width / box.width, (event.clientY - box.top) * height / box.height];
    };
    const xf = width / plan.width, yf = height / plan.height;
    const frames = plan.frames.map((f, panel) => ({panel, x:f.x*xf, y:f.y*yf, w:f.w*xf, h:f.h*yf}));
    // The panel a point is in, or the nearest one from a gutter.
    const frameAt = (x, y) => frames.reduce((best, f) => {
      const d = Math.hypot(Math.max(f.x - x, 0, x - f.x - f.w), Math.max(f.y - y, 0, y - f.y - f.h));
      return !best || d < best.d ? {...f, d} : best;
    }, null);
    // Wait for one click on the page. Esc cancels.
    const pickPoint = (message, returnTo, done, stopped) => {
      layer.cancelTailAim?.();
      const listeners = new AbortController();
      const stop = () => {
        listeners.abort();
        layer.classList.remove("aiming-tail");
        layer.cancelTailAim = null;
        status.textContent = "";
        stopped?.();
        returnTo?.focus({preventScroll:true});
      };
      layer.cancelTailAim = stop;
      layer.classList.add("aiming-tail");
      status.textContent = message;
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
        stop();
        done(...toPage(event));
      }, options);
    };
    layer.aimTail = (panelIndex, row, button) => {
      const panel = panels.find(panel => panel.panel === panelIndex);
      if (!panel?.labels.some(label => label.row === row && label.tip)) return;
      pickPoint("Click the speaker to aim the tail. Esc cancels.", button, (x, y) =>
        sendEvent({kind:"tip",panel:panelIndex,row,x:(x-panel.x)/panel.w,y:(y-panel.y)/panel.h}));
    };
    // Words are typed on the page, where they will sit. Enter keeps them.
    const openEditor = (x, y, text, commit) => {
      layer.querySelector(".comic-letter-editor")?.remove();
      const box = document.createElement("textarea");
      box.className = "comic-letter-editor";
      box.value = text;
      box.rows = 2;
      box.placeholder = "Type the words, then Enter";
      box.setAttribute("aria-label", "Lettering words. Enter keeps them, Esc cancels.");
      box.style.left = comicClamp(x / width, .12, .88) * 100 + "%";
      box.style.top = comicClamp(y / height, .04, .96) * 100 + "%";
      let closed = false;
      const close = keep => {
        if (closed) return;
        closed = true;
        const words = box.value.trim();
        box.remove();
        if (keep && words && words !== text) commit(words);
      };
      box.addEventListener("keydown", event => {
        event.stopPropagation();
        if (event.key === "Enter" && !event.shiftKey) {
          event.preventDefault();
          close(true);
        } else if (event.key === "Escape") close(false);
      });
      box.addEventListener("pointerdown", event => event.stopPropagation());
      box.addEventListener("blur", () => close(true));
      layer.append(box);
      box.focus({preventScroll:true});
      box.select();
    };
    const drop = (kind, x, y, shape) => {
      const frame = frameAt(x, y);
      if (!frame) return;
      openEditor(x, y, "", text => {
        layer.selectedLetter = frame.panel + "-new";
        sendEvent({kind:"add", lettering:kind, shape, panel:frame.panel, text,
          x:(x-frame.x)/frame.w, y:(y-frame.y)/frame.h});
      });
    };
    // A tool is dragged onto the page, or clicked and then the page is clicked.
    layer.startTool = (tool, event) => {
      if (event.button !== 0) return;
      const kind = tool.dataset.letterKind, shape = tool.dataset.letterShape;
      const ghost = document.createElement("div");
      ghost.className = "comic-letter-ghost";
      ghost.textContent = tool.textContent.trim();
      const follow = at => Object.assign(ghost.style, {left: at.clientX + "px", top: at.clientY + "px"});
      follow(event);
      const start = {x:event.clientX, y:event.clientY};
      const drag = new AbortController();
      const options = {signal:drag.signal, capture:true};
      const far = at => Math.hypot(at.clientX-start.x, at.clientY-start.y) > 5;
      window.addEventListener("pointermove", at => {
        if (far(at) && !ghost.isConnected) document.body.append(ghost);
        follow(at);
      }, options);
      window.addEventListener("pointerup", at => {
        drag.abort();
        ghost.remove();
        const box = layer.getBoundingClientRect();
        if (!far(at)) {
          tool.setAttribute("aria-pressed", "true");
          pickPoint("Click on the page where it goes. Esc cancels.", null,
            (x, y) => drop(kind, x, y, shape), () => tool.setAttribute("aria-pressed", "false"));
        } else if (at.clientX >= box.left && at.clientX <= box.right && at.clientY >= box.top && at.clientY <= box.bottom) {
          drop(kind, ...toPage(at), shape);
        }
      }, options);
      window.addEventListener("pointercancel", () => { drag.abort(); ghost.remove(); }, options);
    };
    const stage = layer.parentElement;
    stage.querySelectorAll("[data-letter-kind]").forEach(tool => {
      if (tool.letterBound) return;
      tool.letterBound = true;
      tool.addEventListener("pointerdown", event =>
        document.getElementById("comicLetteringLayer")?.startTool?.(tool, event));
    });
    if (!stage.letterBound) {
      stage.letterBound = true;
      stage.addEventListener("pointerdown", event => {
        if (!event.target.closest("#comicLetteringLayer,.comic-letter-tools")) {
          document.getElementById("comicLetteringLayer")?.deselectLetter?.();
        }
      });
    }
    layer.deselectLetter = () => {
      layer.selectedLetter = null;
      layer.querySelectorAll(".comic-letter-box").forEach(node => node.remove());
    };
    const scale = Math.sqrt(width * height / (1024 * 1536));
    const handles = new Map();
    const editWords = (panel, label) => openEditor(label.x+label.w/2, label.y+label.h/2, label.text,
      text => sendEvent({kind:"text", panel:panel.panel, row:label.row, text}));
    const removeLetter = (panel, label) => {
      layer.deselectLetter();
      sendEvent({kind:"delete", panel:panel.panel, row:label.row});
    };
    // The box around the chosen piece: side grips set its width, corner
    // grips scale it, and the bar edits its words or removes it.
    const selectLetter = (panel, label) => {
      layer.querySelectorAll(".comic-letter-box").forEach(node => node.remove());
      layer.selectedLetter = `${panel.panel}-${label.row}`;
      const box = document.createElement("div");
      box.className = "comic-letter-ui comic-letter-box";
      const place = (x, y, w, h) => Object.assign(box.style, {left: x/width*100+"%", top: y/height*100+"%",
        width: w/width*100+"%", height: h/height*100+"%"});
      place(label.x, label.y, label.w, label.h);
      const turn = degrees => { box.style.transform = degrees ? `rotate(${degrees}deg)` : ""; };
      turn(label.rotation);
      const cx = label.x + label.w/2, cy = label.y + label.h/2;
      const ctx = canvas.getContext("2d");
      const sourceRow = plan.panels.find(p => p.panel === panel.panel)?.rows.find(row => row.index === label.row);
      const render = () => {
        ctx.clearRect(0, 0, width, height);
        drawComicPanels(ctx, panels, scale);
      };
      for (const [name, fx, fy] of [["nw",0,0],["ne",1,0],["se",1,1],["sw",0,1],["e",1,.5],["w",0,.5]]) {
        const grip = document.createElement("button");
        grip.type = "button";
        grip.className = "comic-letter-grip " + name;
        grip.style.left = fx*100 + "%";
        grip.style.top = fy*100 + "%";
        grip.title = fy === .5 ? "Drag to change width and reflow the text" : "Drag to reshape the box and fit its text";
        grip.setAttribute("aria-label", grip.title);
        grip.addEventListener("pointerdown", event => {
          if (event.button !== 0 || !sourceRow || layer.previewDragging) return;
          event.preventDefault();
          event.stopPropagation();
          layer.previewDragging = true;
          const [startX, startY] = toPage(event);
          const original = {...label};
          const drag = new AbortController();
          const options = {signal:drag.signal, capture:true};
          let next, pending, frame;
          const sample = () => {
            if (!pending || !layer.isConnected) return;
            const [x, y] = toPage(pending);
            const box = resizeComicBox(original, panel, x-startX, y-startY, fx, fy, width, height, scale);
            pending = null;
            const row = {...sourceRow, position:{x:box.x, y:box.y},
              style:{...sourceRow.style, width:box.width, height:box.height, fit_to_box:true}};
            try {
              // Use the same fit and placement as the saved lettering.
              const [fitted] = comicLabels(ctx, [row], panel, scale, panel.number, {w:width, h:height});
              if (original.autoTip && original.tip) {
                fitted.tip = original.tip;
                fitted.autoTip = false;
              }
              next = box;
              Object.assign(label, fitted);
              place(label.x, label.y, label.w, label.h);
              render();
            } catch {
              // Keep the last readable shape if the pointer makes the box too small.
            }
          };
          const end = cancelled => {
            drag.abort();
            cancelAnimationFrame(frame);
            if (!cancelled) sample();
            layer.previewDragging = false;
            if (!cancelled && next) {
              if (original.autoTip && original.tip) {
                next.tip = {x:(original.tip.x-panel.x)/panel.w, y:(original.tip.y-panel.y)/panel.h};
              }
              sendEvent({kind:"resize", panel:panel.panel, row:original.row, ...next});
            } else {
              Object.assign(label, original);
              place(label.x, label.y, label.w, label.h);
              render();
            }
          };
          window.addEventListener("pointermove", at => {
            if (!(at.buttons & 1) || !layer.isConnected) return end(true);
            pending = at;
            cancelAnimationFrame(frame);
            frame = requestAnimationFrame(sample);
          }, options);
          window.addEventListener("pointerup", () => end(false), options);
          window.addEventListener("pointercancel", () => end(true), options);
          window.addEventListener("blur", () => end(true), {signal:drag.signal});
        });
        box.append(grip);
      }
      if (!label.tip) {
        const grip = document.createElement("button");
        grip.type = "button";
        grip.className = "comic-letter-grip rotate";
        grip.title = "Drag to turn it. It settles level near 0 degrees.";
        grip.setAttribute("aria-label", grip.title);
        grip.addEventListener("pointerdown", event => {
          if (event.button !== 0) return;
          event.preventDefault();
          event.stopPropagation();
          const drag = new AbortController();
          const options = {signal:drag.signal, capture:true};
          let degrees;
          window.addEventListener("pointermove", at => {
            const [x, y] = toPage(at);
            degrees = Math.round(Math.atan2(cx-x, y-cy) * 180 / Math.PI);
            if (Math.abs(degrees) < 4) degrees = 0;
            turn(degrees);
          }, options);
          window.addEventListener("pointerup", () => {
            drag.abort();
            if (degrees !== undefined) sendEvent({kind:"rotate", panel:panel.panel, row:label.row, x:degrees});
          }, options);
          window.addEventListener("pointercancel", () => { drag.abort(); turn(label.rotation); }, options);
        });
        box.append(grip);
      }
      const bar = document.createElement("div");
      bar.className = label.y / height < .07 ? "comic-letter-bar below" : "comic-letter-bar";
      for (const [text, title, act] of [
        ["Edit words", "Edit the words (or double-click the lettering)", () => editWords(panel, label)],
        ["Delete", "Remove this lettering (Delete key)", () => removeLetter(panel, label)],
      ]) {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = text;
        button.title = title;
        button.addEventListener("pointerdown", event => event.stopPropagation());
        button.addEventListener("click", act);
        bar.append(button);
      }
      box.append(bar);
      layer.append(box);
    };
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
      handle.title = kind === "position" ? accessibleName + " (drag to move, double-click to edit the words)" : accessibleName;
      handle.setAttribute("aria-label", accessibleName);
      const showAt = (x, y) => {
        handle.style.left = x / width * 100 + "%";
        handle.style.top = y / height * 100 + "%";
      };
      handles.set(id,showAt);
      const send = (x, y) => {
        const bounds = kind === "origin" ? label : panel;
        const within = kind === "origin" ? value => comicClamp(value, 0, 1) : value => value;
        sendEvent({panel: panel.panel, row: label.row, kind,
          x: within((x-bounds.x) / bounds.w), y: within((y-bounds.y) / bounds.h)});
      };
      if (kind === "position") {
        handle.style.width = label.w / width * 100 + "%";
        handle.style.height = label.h / height * 100 + "%";
      }
      showAt(px,py);
      let from;
      let moved = false;
      let tracking;
      const original = {x: label.x, y: label.y, tip: label.tip, tailOrigin: label.tailOrigin, free: label.free};
      const margin = 4 * scale;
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
            x:comicClamp(x,margin,width-margin),
            y:comicClamp(y,margin,height-margin),
          };
        } else if (kind === "origin") {
          label.tailOrigin = {
            x:comicClamp((x-label.x)/label.w,0,1), y:comicClamp((y-label.y)/label.h,0,1),
          };
        } else {
          label.x = comicClamp(x-label.w/2,margin,width-margin-label.w);
          label.y = comicClamp(y-label.h/2,margin,height-margin-label.h);
          label.free = true;
          if (label.autoTip) label.tip = {
            x:comicClamp(label.x+label.w*.3,margin,width-margin), y:Math.min(height-margin,label.y+label.h+17*scale),
          };
        }
        refresh();
      };
      handle.addEventListener("pointerdown", event => {
        if (event.button !== 0 || layer.previewDragging) return;
        // Without this the browser can take the drag for one of its own
        // (the picture underneath is draggable) and cancel ours part-way.
        event.preventDefault();
        handle.focus({preventScroll:true});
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
        return [comicClamp(px + (event.clientX-from.x)*width/box.width,0,width),
          comicClamp(py + (event.clientY-from.y)*height/box.height,0,height)];
      };
      const track = event => {
        if (!layer.isConnected || !(event.buttons & 1)) return cancel();
        layer.querySelectorAll(".comic-letter-box").forEach(node => node.remove());
        paintAt(...move(event));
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
          if (kind === "position") layer.selectedLetter = `${panel.panel}-${label.row}`;
          paintAt(...next);
          send(...next);
          // A dragged piece is the chosen one: the right panel follows it.
          if (kind === "position") sendEvent({kind:"select",panel:panel.panel,row:label.row});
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
        if (kind === "position" && (event.key === "Delete" || event.key === "Backspace")) {
          event.preventDefault();
          event.stopPropagation();
          return removeLetter(panel, label);
        }
        if (kind === "position" && (event.key === "Enter" || event.key === "F2")) {
          event.preventDefault();
          return editWords(panel, label);
        }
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
        if (!moved) {
          if (kind === "position") selectLetter(panel, label);
          sendEvent({kind:"select",panel:panel.panel,row:label.row});
        }
        moved = false;
      });
      if (kind === "position") handle.addEventListener("dblclick", () => editWords(panel, label));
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
    // Keep the chosen piece chosen across a redraw; a piece just added is
    // the last one in its panel.
    const [chosenPanel, chosenRow] = (layer.selectedLetter ?? "").split("-");
    const inPanel = panels.find(panel => String(panel.panel) === chosenPanel);
    const chosen = chosenRow === "new" ? inPanel?.labels.reduce((last, label) => !last || label.row > last.row ? label : last, null)
      : inPanel?.labels.find(label => String(label.row) === chosenRow);
    if (chosen) selectLetter(inPanel, chosen);
    else layer.selectedLetter = null;
    // The list beside the page chooses a piece by its panel and row.
    layer.pickLetter = (index, row) => {
      const panel = panels.find(panel => panel.panel === index);
      const label = panel?.labels.find(label => label.row === row);
      if (label) selectLetter(panel, label);
    };
  } catch (error) {
    if (layer.previewToken === token && layer.isConnected) {
      layer.pinLettering = null;
      layer.aimTail = null;
      layer.cancelTailAim?.();
      layer.querySelectorAll("canvas,.comic-proof-handle,.comic-letter-ui").forEach(node => node.remove());
      status.textContent = error.message || String(error);
    }
  }
}
