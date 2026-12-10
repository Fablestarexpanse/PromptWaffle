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
