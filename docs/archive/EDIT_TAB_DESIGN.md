# Comic Edit tab: research and design (draft, not built)

Ronan, 2026-12-11: an **Edit** tab in the Comic view, before Lettering, with our own versions of the tools in the Krita AI Diffusion plugin (github.com/Acly/krita-ai-diffusion). Krita is not used. The plugin is GPL-3 and PromptWaffle is MIT: we take features and ideas, never code.

Sources: the plugin's handbook (docs.interstice.cloud: basics, selections, control layers, regions, resolutions), its source (read as text, described here in our own words), the author's demo videos (titles only; YouTube gave no text) and its GitHub issues. A mockup picture was shown on 2026-12-11; the tab is not built.

## What the plugin does

- **One button, its label follows the situation.** No selection: Generate. Strength below 100%: Refine. A selection at 100%: the chosen fill mode (Fill, Expand, Add content, Remove content, Replace background). Auto mode picks Expand when the selection touches a full side of the canvas, otherwise Fill.
- **Strength.** Below 100% the picture is redrawn from part way through the sampling: start step = steps × (1 − strength), with the total raised so a minimum number of steps still runs. The handbook suggests 30-70% for cleaning up.
- **Context.** The model sees more than the selection: padding of the larger of (longest canvas side / 16) and half the selection's size, at least 512, near square, kept on the canvas. Below 100% strength, only the selection's box. The crop is scaled to the model's own size range (about 1 MP for Flux-class models) and back.
- **Soft edges, three masks.** Feather = feather% × strength × the selection's diagonal; grow = offset + feather/2; blend = the smaller of the blend setting and grow + feather/2. One mask says how strongly each pixel is redrawn (fading out), a smaller sharp one says what is pasted back, with a colour match to the surroundings. All three shrink as strength drops.
- **Fill per mode.** Before sampling the hole is pre-filled: Fill = blurred surroundings; Expand = continued edges; Add and Replace background = neutral; Remove = a small inpaint model (MAT or LaMa) draws the background first.
- **Guides (control layers).** Reference, style, face; and per-pixel guides: scribble, line art, soft edge, edges, depth, normal, pose (editable stick figure), segmentation, unblur, stencil. Each has a strength and a start-end range; "From image" makes the guide from the current picture.
- **Regions.** Areas with their own prompts plus a whole-page prompt; refining one region masks to it.
- **Results.** Each run adds thumbnails to a reel; hovering previews on the canvas; a click applies as a new layer (or replaces). Runs with equal settings group together; seeds count up.
- **Live.** Re-generates while you paint: checks every 0.1 s, waits 0.25 s after the last change when runs are slow, fixed seed, fast sampler. Apply writes it in.
- **Upscale.** Upscale model, then optional refining in tiles with overlap.
- **What users complain about:** too many results with no favourite/reject marks, no way to cancel a bad run early from its preview, Apply putting results in the wrong place, pre-fill choices greyed out below 100%.

## How we would build it

- **Tab:** Style Lab, Layout, Lettering, Render, **Edit**, Final proof (Ronan, 2026-12-11: "Leave lettering", so the tab order is otherwise unchanged and Edit comes after Render). Works on the chosen art take; the result is a new take "Image edit N" with a link to the take it came from. The original is never changed.
- **Selection:** see "Selection tools" below. Drawn in our own canvas layer, as the lettering layer already is. A selection is a grey mask the size of the page, so every tool can be combined with every other.
- **Layers:** see "Layers" below.
- **Crop, masks and paste-back in Rust** (the `image` crate): pick the context box by the rule above, crop, scale to the model's size, build the soft mask, and after the run paste back only the masked pixels with the soft edge. Everything outside the selection stays pixel-for-pixel the take it came from.
- **Workflows in our own JSON** with a few filled-in fields, like the bundled art and lettering workflows, sent with the existing `/upload/image` and history code. Bundled ones, one per job:
  - Fix / Refine with **Ideogram 4.6 edit** (already bundled for lettering; its Snapback node already keeps only changed pixels with a feather).
  - A fast option with **Fibo2 edit turbo** (on his ComfyUI).
  - Remove with the **MAT** inpaint model (INPAINT_InpaintWithModel), then a light refine.
  - Expand with continued edges, then fix.
  - Upscale with his upscale models (4x NMKD Superscale, OmniSR) in Final proof.
- **Guides:** sketch, line art and depth from the preprocessors on his ComfyUI; character reference from the comic's cast pictures (Ideogram edit takes reference pictures). No ControlNet or IP-Adapter models are on his ComfyUI, so guides that need them wait.
- **Results reel:** 1, 2 or 4 per run, before/after/side-by-side, keep or discard; star and reject marks (the complaint above); cancel a run from its placeholder.
- **Later:** regions, live painting, pose figures.

## Selection tools (Ronan, 2026-12-11: all of Krita's types, working the same with layers)

Every tool Krita has, plus three of ours. All of them make the same kind of mask, so they combine freely.

| Group | Tool | How it works |
|---|---|---|
| Shape | **Rectangle** | Drag. Shift keeps it square once dragging. |
| | **Ellipse** | Drag. Shift keeps it round. |
| | **Polygon** | Click corners; double-click or click the first point to close. |
| | **Lasso** (freehand) | Draw round the area; lets go to close. |
| | **Bezier curve** | Click for corners, drag for curves; close on the first point. |
| | **Magnetic lasso** | Click round an edge; the line snaps to the strongest edge nearby. Radius setting. |
| By colour | **Magic wand** (contiguous) | Click a colour; selects the touching area within a threshold (0-255). Useful on flat comic colours and inked shapes. |
| | **Similar colour** | Click; selects that colour across the whole page. |
| Paint | **Selection brush** | Paint the selection on like a mask; size and hardness. **Selection eraser** paints it off. |
| Ours | **Panel** | Click a panel: its exact shape from the layout. |
| Ours | **Object** | Click on a thing (SAM 3 on his ComfyUI): selects that object. More clicks add; Alt-click removes; or drag a box round it. |
| Ours | **By words** | Type "the cat" or "her hands" (SAM 3 with text): selects every match. |

**Modes, for every tool** (as in Krita): Replace, Add (hold Shift), Subtract (hold Alt), Intersect (Shift+Alt), and Symmetric difference. Mode buttons in the top row; the keys override them while held.

**Tool options:** anti-aliasing on or off; a feather value applied when the selection is made; threshold for the colour tools; sample from the current layer or from all visible layers (as Krita's "sample" option).

**Select menu:** Select all, Deselect, Reselect (last one), Invert, Grow by N px, Shrink by N px, Border (a ring N px wide), Feather by N px, Smooth, Select from layer (its opaque pixels; Ctrl-click a layer as in Krita), and Transform selection (move, scale or rotate the outline, not the pixels).

**Seeing it:** marching ants, or a red mask overlay (Krita's "show global selection mask"), toggled with a key.

**Saved selections:** "Save selection" adds a selection layer to the layer list; click it to load it again, paint on it to change it, combine it with the modes. They are kept with the page, so the same area can be fixed again later.

## Layers (working the same as Krita's)

The Edit tab has its own layer stack on top of the chosen take. The take itself is the locked bottom layer and is never changed.

- **Kinds of layer:** paint (draw by hand), result (each kept result lands here as a new layer, positioned where its selection was), guide (sketch, line art, depth, pose; seen by the model, never in the finished page), selection (saved selections).
- **Each layer:** show or hide, opacity, rename, lock, a layer mask to hide parts without erasing them (paint black to hide, white to show), and blend mode (Normal at first; Multiply and Screen later).
- **The list:** add, duplicate, delete, drag to reorder, merge down, Ctrl-click to select from it.
- **What the model sees:** all visible layers flattened (Krita's rule), guide layers aside.
- **Mixing results:** keep two results as layers, then hide parts of the top one with its mask to combine the best of each (the handbook's "generate and erase").
- **Finishing:** **Make take** flattens the visible layers into a new take "Image edit N" that Lettering and Final proof use. The layers stay with the page, so it can be reopened and changed.
- **Undo and redo** cover painting, selections and layer changes.

## How the canvas would be built

- A JavaScript canvas inside the page, as the lettering layer already is: one canvas per layer, plus one for the selection mask and one for the overlay. Shape, lasso, polygon, bezier, brush and colour tools run there on the page pixels, with no ComfyUI round trip. Magic wand is a flood fill with a threshold; the magnetic lasso follows the image's edges between clicks.
- Panel select reads the layout we already keep. Object and By words send the page (or the visible layers) to SAM 3 and get a mask back.
- Layers are saved per page as PNGs plus a small JSON list (order, opacity, visibility, kind). Flattening and paste-back happen in Rust.

## Checked on his ComfyUI (2026-12-11, object_info only, nothing run)

- Present: comfyui-inpaint-nodes (INPAINT_* incl. ExpandMask, ShrinkMask, ColorMatch, MaskedFill/Blur, InpaintWithModel), comfyui-tooling-nodes (ETN_*), DifferentialDiffusion, SetLatentNoiseMask, InpaintModelConditioning, ImagePadForOutpaint, ImageCompositeMasked, controlnet_aux preprocessors (line art, scribble, depth), Ideogram46Snapback (optional mask input), Pixaroma inpaint crop/stitch.
- Selection: SAM3_Detect (core node) takes click points (positive and negative), boxes or text, with the sam3.1 checkpoint present; RemoveBackground (core) also present.
- Models: inpaint MAT_Places512; upscale 4x NMKD Superscale, OmniSR x2/x3/x4; UNETs include Ideogram 4.6, Fibo2 edit turbo, Krea 2 turbo. **No ControlNet, no IP-Adapter models.**

## Test: Ideogram 4.6 edit on a selected area (2026-12-11, his ComfyUI, throwaway library)

Page 1's render, an ellipse round the cat's paw (210x140 px). Context box by the Krita rule: 512x512, scaled to 1024 for the model, the bundled lettering edit workflow with the words "Change only the cat's paw: make it press flat down on top of the red mug's rim. Keep everything else exactly the same.", seed 1182. Run: success in 96 s (including the Magic Prompt pass).

- **It stays put.** Mean change outside the selection 0.8 of 255; inside 13.8. Snapback already returns the original pixels where nothing changed.
- **It follows the words loosely.** It redrew the paw lower, not onto the rim.
- **The change does not respect the selection's edge.** The new paw reached past the ellipse (1365 changed pixels outside it). Pasting back with a soft edge on the selection itself cut the new paw in half: a wide edge left a ghost of both paws, a narrow one a half paw.
- **What worked:** paste back only the pixels the model changed (difference over 12 after a small blur, closed), limited to the selection grown by a margin (40-60 px here), with a 3 px soft edge. Whole new paw, no seam.

So for Ideogram edit the paste-back mask is "changed AND near the selection", not the selection. Show the margin to the user as part of the selection ("may reach N px past it"), and offer a strict mode that cuts at the selection for removals and backgrounds. Models that take a mask (inpaint workflows) can keep Krita's denoise-mask approach.

### Second test: replace an object (Ronan asked for a harder one)

Same page, an ellipse round the red mug (195x180 px), words "Replace the red mug with a yellow rubber duck, tipping over the same way under the cat's paw. Keep everything else exactly the same, same comic ink style.", seeds 1182 and 77, pasted back by the "changed near the selection" rule (40 px margin, 3 px edge).

- Both seeds made a rubber duck in the page's ink and colour style, tipping over against the paw, with the table shadow and motion lines kept. Mean change inside 80 and 74; far outside 0.9.
- The pasted page shows no seam or ghost. The paw was redrawn slightly too, as it touches the selection.
- Time: 114 s for the first run (models loading, Magic Prompt pass), 18 s for the next.

### Third test: a whole page, seven edits as layers, six selection tools, Krea 2 inpaint (2026-12-11)

A Python prototype (throwaway, not app code) on Page 1's render: the selection tools, a layer stack where the model sees the visible layers flattened, Krea 2 true inpainting (MoonMaster Krea 2 Turbo, 8 steps, CFG 1, DifferentialDiffusion + SetLatentNoiseMask, soft mask, cut at the selection) and Ideogram 4.6 edit (pasted by "changed near the selection").

Selections, each checked on a picture before use:
- Rectangle, lasso: fine.
- Magic wand (threshold 45, contiguous) on the green sweater: the whole sweater, cuffs included.
- Object click (SAM 3, one point) on panel 1's mug: the whole mug from one click, about 2 s.
- By words (SAM 3, "cat") on the whole page found only one of the two cats; searching inside panel 4 found that cat. So **By words searches inside the current selection or panel**.
- Panel from the layout rectangle spilled past the art: the model draws its own frames. **Panel select must snap to the drawn frame**: walk out from the layout panel's centre to the white gutters, then step in past the ink line. That landed exactly inside panels 2 and 4.
- Intersect mode used for words AND panel.

Edits (time, mean change inside, mean change far outside, of 255):
| Edit | Tool | Model | Time | Inside | Outside |
|---|---|---|---|---|---|
| Framed fish picture on the wall | Rectangle | Krea 2 | 20 s | 159 | 1.6 |
| Red-white striped sweater | Magic wand | Krea 2, 85% | 20 s | 129 | 1.2 |
| Black cat | Words in panel 4 | Krea 2 | 16 s | 140 | 2.5 |
| Glass of milk for the falling mug | Lasso | Ideogram | 92 s | 59 | 0.9 |
| Cactus for the mug | Object click | Krea 2 | 22 s | 128 | 1.7 |
| Cactus for the mug | Object click | Ideogram | 115 s | 83 | 1.1 |
| Refine panel 2 | Panel | Krea 2, 35% | 20 s | 20 | 2.0 |

Layer checks, all PASS: save and reload gives the identical page; pixels no layer touches are exactly the original (60% of the page); undo the black cat returns its area to the original and leaves every other edit unchanged; hide the sweater shows the original, show it again is identical; swap the two cactus layers and the top one shows; hide the Ideogram cactus and the Krea one shows; 50% opacity is exactly halfway.

What the pictures show:
- **Good:** fish picture, glass of milk, both cacti (Krea fills the mask exactly; Ideogram's is a little cleaner), panel 2 refine.
- **Krea 2 invents inside a big mask.** The sweater at 85% got its stripes but also a new hand on her shoulder and longer black hair. The black cat came out seen from behind, with a hand drawn into the leftover space. Krea follows the mask, not the original shapes; for a recolour use Refine at about 50-60% or Ideogram, and keep replacement masks close to the new object's size.
- **Layers remember what was under them.** The black cat was made on top of the striped sweater, so its layer holds red sweater bits round the cat. Hiding the sweater layer then shows red patches. Krita has the same behaviour. Ours should mark a layer "made on top of: Striped sweater" and offer **Redo on what is visible now** when a layer under it is hidden or removed.
- **Speed:** Krea 2 16-22 s per edit; Ideogram 92-115 s (its Magic Prompt pass and bigger model).

**Can Krea 2 do it?** Yes, as true masked inpainting: it only redraws inside the mask, about five times faster than Ideogram. It is freer than Ideogram, so it suits adding or replacing things; Ideogram suits changing something while keeping its shape. Offer both, Krea 2 as the fast default.

## Open

- Krea 2 at Refine strengths (50-60%) for recolours; Fibo2 edit turbo not tried.
- "Redo on what is visible now" for layers made on top of a hidden or removed layer.
- First slice: rectangle, ellipse, lasso, polygon, brush, magic wand and panel, with the four modes; the layer list with result and paint layers; Fix and Refine with Ideogram 4.6 edit; Make take. Then bezier, magnetic lasso, Object and By words, guides.
