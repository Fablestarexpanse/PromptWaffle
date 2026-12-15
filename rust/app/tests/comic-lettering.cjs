const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const test = require("node:test");

const source = fs.readFileSync(require.resolve("../assets/comic_lettering.js"), "utf8");
const layout = vm.runInNewContext(source + "\ncomicLabels");
const tailBase = vm.runInNewContext(source + "\ncomicTailBase");
const ctx = {
  font: "",
  measureText(text) {
    return { width: Array.from(text).length * Number(this.font.match(/(\d+)px/)[1]) * .52 };
  },
};
const panel = { x: 16, y: 900, w: 992, h: 320 };
const speech = (tail, text) => ({ kind: "balloon", tail, text });

test("a long exchange fits in separate balloons with consistent speaker sides", () => {
  const rows = [
    speech("right", "They’ve been… patient. Given the circumstances. But the Jarl requires a peace offering."),
    speech("right", "To demonstrate our continued goodwill. Our ongoing compliance."),
    speech("left", "Children of suitable age. Twelve, this time. For service in Gorruk’s hall."),
  ];
  const labels = layout(ctx, rows, panel, 1, 4);
  assert.equal(labels.length, 3);
  assert.ok(labels[0].tip.x > 512 && labels[1].tip.x > 512);
  assert.ok(labels[2].tip.x < 512);
  assert.ok(labels[0].y < labels[1].y);
  for (let i = 0; i < labels.length; i++) {
    assert.equal(labels[i].lines.join(" "), rows[i].text);
  }
});

test("SHUKK stays on one line and manual position and tail overrides are independent", () => {
  const [effect] = layout(ctx, [{ kind: "sfx", text: "SHUKK" }], { x: 16, y: 16, w: 199, h: 420 }, 1, 2);
  assert.equal(effect.lines.length, 1);
  assert.equal(effect.lines[0], "SHUKK");
  const [balloon] = layout(ctx, [{
    ...speech("left", "Aye."),
    position: { x: .7, y: .45 },
    tip: { x: .25, y: .8 },
  }], panel, 1, 4);
  assert.ok(Math.abs(balloon.x + balloon.w / 2 - (panel.x + panel.w * .7)) < 1);
  assert.equal(balloon.tip.x, panel.x + panel.w * .25);
});

test("an explicit speaker side applies to that speaker's earlier and later automatic rows", () => {
  const [first, interruption, last] = layout(ctx, [
    { ...speech("auto", "Before you slept."), speaker: "Elder" },
    { ...speech("left", "Aye."), speaker: "Ash" },
    { ...speech("right", "You came back wrong."), speaker: " elder " },
  ], panel, 1, 3);
  assert.equal(first.tip.x, last.tip.x);
  assert.ok(first.tip.x > interruption.tip.x && first.y < last.y);
});

test("explicit shape, box dimensions, type and tail origin survive layout", () => {
  const [label] = layout(ctx, [{
    ...speech("right", "You noticed."),
    position: {x:.57, y:.53},
    tip: {x:.78, y:.93},
    tail_origin: {x:0, y:.5},
    style: {shape:"oval", font_size:30, width:36, height:30, align:"right", tail_style:"curved", tail_width:22},
  }], panel, 1, 4);
  assert.equal(label.shape,"oval");
  assert.match(label.font,/30px/);
  assert.equal(label.w,panel.w*.36);
  assert.equal(label.h,panel.h*.30);
  assert.equal(label.align,"right");
  assert.equal(label.tailStyle,"curved");
  assert.equal(label.tailWidth,22);
  const base=tailBase(label,1);
  assert.ok(Math.abs(base.x-label.x)<.01);
  assert.ok(Math.abs(base.y-label.y-label.h/2)<.01);
  assert.equal(label.tip.x,panel.x+panel.w*.78);
});

test("plain dialogue can suppress its tail and long titles can use display type", () => {
  const [label] = layout(ctx, [{
    ...speech("left", "THE HOLLOW FEAST"),
    style: {shape:"plain", font_size:72, align:"center", treatment:"bold", ink:"#fff3e0", outline_width:6, outline_color:"#120e24"},
  }], panel, 1, 4);
  assert.equal(label.tip,null);
  assert.equal(label.shape,"plain");
  assert.match(label.font,/800 72px/);
  assert.equal(label.ink,"#fff3e0");
  assert.equal(label.outline,6);
  assert.equal(label.outlineColor,"#120e24");
});
const resizeBox = vm.runInNewContext(source + "\nresizeComicBox");
test("a corner can change one axis while keeping the other and the opposite corner fixed", () => {
  const box = { x: 220, y: 970, w: panel.w * .25, h: panel.h * .25, rotation: 0 };
  const wider = resizeBox(box, panel, panel.w * .12, 0, 1, 1, 1024, 1536, 1);
  const taller = resizeBox(box, panel, 0, panel.h * .20, 1, 1, 1024, 1536, 1);
  assert.equal(wider.width, 37);
  assert.equal(wider.height, 25);
  assert.equal(taller.width, 25);
  assert.equal(taller.height, 45);
  for (const next of [wider, taller]) {
    assert.ok(Math.abs(panel.x + (next.x - next.width / 200) * panel.w - box.x) < .01);
    assert.ok(Math.abs(panel.y + (next.y - next.height / 200) * panel.h - box.y) < .01);
  }
});

test("a narrow reshaped balloon wraps and shrinks capped text instead of clipping it", () => {
  const row = {
    ...speech("left", "The tide is coming in faster than we thought."),
    position: {x: .5, y: .5},
    style: {width: 18, height: 20, font_size: 30, fit_to_box: true},
  };
  const [narrow] = layout(ctx, [row], panel, 1, 1);
  const [wide] = layout(ctx, [{...row, style: {...row.style, width: 43}}], panel, 1, 1);
  assert.equal(narrow.h, wide.h);
  assert.equal(narrow.w, panel.w * .18);
  assert.equal(wide.w, panel.w * .43);
  assert.ok(Number(narrow.font.match(/(\d+)px/)[1]) < Number(wide.font.match(/(\d+)px/)[1]));
  assert.equal(narrow.lines.join(" "), row.text);
});

test("automatic lettering keeps off a head while there is room", () => {
  const tall = { x: 0, y: 0, w: 600, h: 900 };
  const page = { w: 600, h: 900 };
  const head = { x: 60, y: 20, w: 260, h: 260 };
  const [plain] = layout(ctx, [speech("left", "Where is my coffee?")], tall, 1, 1, page);
  const overlaps = (l, f) => l.x < f.x + f.w && l.x + l.w > f.x && l.y < f.y + f.h && l.y + l.h > f.y;
  assert.ok(overlaps(plain, head), "the test head sits where the balloon goes without it");
  const [kept] = layout(ctx, [speech("left", "Where is my coffee?")], tall, 1, 1, page, [head]);
  assert.ok(!overlaps(kept, head), JSON.stringify(kept));
  assert.equal(kept.lines.join(" "), "Where is my coffee?");
});

test("a head that fills the panel still gets its lettering", () => {
  const small = { x: 0, y: 0, w: 400, h: 300 };
  const [label] = layout(ctx, [speech("left", "Hello there.")], small, 1, 1, { w: 400, h: 300 }, [{ x: 0, y: 0, w: 400, h: 300 }]);
  assert.equal(label.lines.join(" "), "Hello there.");
});

test("a placed balloon stays where it was put, head or not", () => {
  const tall = { x: 0, y: 0, w: 600, h: 900 };
  const row = { ...speech("left", "Here."), position: { x: .3, y: .1 } };
  const [a] = layout(ctx, [row], tall, 1, 1, { w: 600, h: 900 });
  const [b] = layout(ctx, [row], tall, 1, 1, { w: 600, h: 900 }, [{ x: 0, y: 0, w: 600, h: 300 }]);
  assert.deepEqual([a.x, a.y], [b.x, b.y]);
});

test("a tail points at the speaker's head, not past it", () => {
  const tall = { x: 0, y: 0, w: 600, h: 900 };
  const page = { w: 600, h: 900 };
  const head = { x: 60, y: 20, w: 260, h: 260 };
  const [kept] = layout(ctx, [speech("left", "Where is my coffee?")], tall, 1, 1, page, [head]);
  // Below the head: the tip is under the chin, above the balloon.
  assert.ok(kept.tip.y < kept.y && kept.tip.y > head.y + head.h * .8, JSON.stringify(kept.tip));
  assert.ok(Math.abs(kept.tip.x - (head.x + head.w / 2)) < 1);
});

test("of two heads the tail picks the one on the speaker's side", () => {
  const wide = { x: 0, y: 0, w: 900, h: 600 };
  const heads = [{ x: 80, y: 250, w: 160, h: 160 }, { x: 640, y: 250, w: 160, h: 160 }];
  const [right] = layout(ctx, [speech("right", "Mine.")], wide, 1, 1, { w: 900, h: 600 }, heads);
  assert.ok(right.tip.x > 600, JSON.stringify(right.tip));
  const [left] = layout(ctx, [speech("left", "No, mine.")], wide, 1, 1, { w: 900, h: 600 }, heads);
  assert.ok(left.tip.x < 300, JSON.stringify(left.tip));
});

test("a tail goes to its speaker's own head when the heads are named", () => {
  const wide = { x: 0, y: 0, w: 900, h: 600 };
  const heads = [{ x: 80, y: 250, w: 160, h: 160, who: "Rosa Quintero" }, { x: 380, y: 250, w: 160, h: 160, who: "Dex Okafor" },
    { x: 640, y: 250, w: 160, h: 160, who: "Mira Hale" }];
  // Dex is said to stand right, where Mira is: his own head wins.
  const [dex] = layout(ctx, [{ ...speech("right", "Maybe they locked it."), speaker: "Dex" }], wide, 1, 1, { w: 900, h: 600 }, heads);
  assert.ok(dex.tip.x > 380 && dex.tip.x < 540, JSON.stringify(dex.tip));
});
