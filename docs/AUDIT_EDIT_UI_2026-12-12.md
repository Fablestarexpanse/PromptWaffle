# Comic Edit screen audit, 2026-12-12

Asked for after the Edit tab grew (selection tools, painting, layers, Fix,
Guide, Reference, Detail): "i cant resize the workspace and panels on the
left and they take up tons of real estate; tools are not aligned; some
could have colour indicators".

Measured on the test build, Comic > Edit, Assistant open.

| Window | Canvas (the page you edit) | Options + Fix rows above it | Tool column | Layers |
|---|---|---|---|---|
| **1920 x 1080 (standard)** | **355 x 533 px** | 198 px tall | 96 px | 202 px, 3 layers visible; inspector 410 + Assistant 434 = 844 px of side panels |
| 1616 x 1039 | 290 x 430 px | 290 px tall | 96 px | 200 px, 3 layers visible |
| 1280 x 800 | **94 x 142 px** | 302 px tall | 96 px | 202 px, 1 layer visible |
| Maximized, 5120 x 1369 | 685 x 1027 px | 72 px | 96 px | 202 px, 8 layers |

At 1280 wide the page is the size of a stamp. Maximized on the 5120-wide
screen it is the other way round: the pages list is **602 px** wide and the
inspector **1342 px**, both mostly empty, because their widths are shares of
the window (`minmax(95px, 13%) ... minmax(220px, 29%)`). The workspace is
2661 px, but the page sits in the middle of it with 840 px of black to its
left, the tool column hard left, the layers hard right, and the options row
spread so far that Select and undo/redo end up 1500 px from the tool they
belong to. The prompt box is 1900 px long.

## What is wrong, biggest first

1. **Widths are shares of the window, and nothing can be resized.** Too
   small on a laptop, wastefully wide on a wide screen (see above). Pages list, workspace, inspector and the
   Edit columns (tools, canvas, layers) have fixed or percentage widths. The
   Assistant dock is the only one, through the browser's own corner grip
   (bottom-left, 10 px, easy to miss).
2. **The inspector stays open in Edit.** Page / Panel / Output and the
   Art, Lettering, Review steps take 230-320 px and are not used while
   editing. Final proof already hides it (`style.css:10250`); Edit does not.
3. **Options take five rows.** Selection modes, Feather, Sample, Threshold,
   Brush, Find, Colour, Smooth edges, undo/redo, Select, then the prompt,
   Model, Strength, Guide, Answers, Fix, Detail: 290-300 px of height above
   the canvas, all shown whatever tool is chosen. Threshold only matters to
   the wand and similar-colour tools, Brush only to brush tools, Find only
   to By words.
4. **Tool column misaligned.** Two columns, but the group names ("BY COLOUR
   (SAMPLE)", "BRUSH SELECT", "PAINT", "COMIC", "FIND") sit under the left
   icon only, so the right icon of each pair floats beside a label it does
   not belong to. The column scrolls; the last groups are cut off.
5. **Each layer is 145 px tall.** Name, opacity slider, blend menu and a
   row of seven small buttons on every layer, so one to three layers show.
   Layers of different kinds (Fix, Detail, paint, marks, the take) look the
   same.
6. **Renders strip overlaps.** At 1280 the "Compare" button is drawn under
   the first take ("Co are"); the strip scrolls sideways.
7. **Pages list cramped.** At 1280 "Page 1" wraps to two lines, the comic
   name is cut ("Mug C"), the six page buttons are squeezed to 10 px.
8. **Two undo/redo pairs** in Edit: the workspace's (top right) and Edit's
   own (options row). It is not clear which does what.

## Proposed fixes

A. **Widths in pixels, not shares**, with sensible maximums (pages list
   about 160-260 px, inspector 300-420 px, options and Fix rows no wider
   than the canvas block), and **drag handles** between Pages | workspace | inspector | Assistant, and
   between Edit's tools | canvas | layers. Drag to resize, double-click to
   reset; widths kept in settings. Pages and inspector can be dragged shut
   to a thin strip.
B. **Edit hides the inspector** (as Final proof does), giving its width to
   the canvas. A button brings it back.
C. **One options row** that shows only the chosen tool's settings
   (selection mode as five small icons + Feather always; Threshold for wand
   and similar; Brush for brush tools; words for By words). **One Fix row**:
   prompt, Model, Fix, Detail, and a settings button for Strength, Guide,
   Hold, Answers, Reference. About 200 px of height back.
D. **Tool column**: equal 36 px squares on a two-column grid, group names as
   full-width headings above each group, names in tooltips. A **colour bar
   per group**: select (blue), by colour/brush select (cyan), paint (orange),
   comic panels (green), find/AI (violet). The chosen tool's square takes its
   group colour.
E. **Compact layers**: one 34 px row each (eye, colour chip for the kind,
   name, lock). Opacity, blend and the buttons only on the chosen layer.
   Kind colours: Fix violet, Detail teal, paint orange, marks red, take grey;
   a small mask mark when the layer has one.
F. **Renders strip** buttons in their own box so takes never draw over them.
G. **Pages list**: names on one line with ellipsis; page buttons in one row
   of 24 px icons; can be dragged narrower down to thumbnails only.
H. **One undo/redo** in Edit (Edit's own), the workspace pair hidden there.

I. **More answers, easier to pick from.** He showed Krita AI Diffusion's
   docker (big grid of answers, click to show on the canvas, a count) and
   wants the same idea, not a copy of it. Today Fix answers are 96 px
   thumbnails in a strip beside the Fix row, at most 4, shown on the page
   only while the mouse is over one. PromptWaffle's own design (J below)
   keeps the eye on the page instead of a side grid.

J. **Tries, on the page** (our design for I):
   - **Answers come up on the page** in a small reel next to the selection
     (it moves to whichever side has room). The chosen answer is drawn in
     place on the page; the mouse wheel over the selection or keys 1-8 step
     through them, Enter keeps, Esc goes back to the page as it was.
   - **Wipe**: a line across the selection, dragged to compare the page and
     the answer side by side in place.
   - **The run waits in Layers as a dashed "Try"** at the top: its prompt,
     dots for its answers (click to step), **Keep N**, **Again** (same
     prompt, new seeds) and throw away. Earlier tries fold up under it, so
     they can be gone back to; a kept answer becomes a normal layer.
   - **Count as dots** beside Fix and Detail (click the fourth dot for 4,
     up to 8). Strength is a slider; Guide and Reference behind ⚙.
   - This replaces C's Fix row and the results strip.

Order: B and J first (room for the page, then the new way to pick answers), C, then A, D, E, then F-H.
