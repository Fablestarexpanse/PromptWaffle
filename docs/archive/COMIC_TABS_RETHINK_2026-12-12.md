# Comic tabs and side panels: a rethink (2026-12-12)

Asked by Ronan while working through a comic: the right panel of each tab
needs a hard rethink; some parts sit in the wrong tab; the Lettering side
panel is easy to get lost in; Layout should be able to render, so the
picture can be seen before lettering.

## What is where today

Measured on a 2-page comic with art and lettering, at 1920 wide.

| Tab | Middle | Right panel |
|---|---|---|
| Style Lab | test image and history | its own: test prompt, workflow, settings, LoRAs |
| Layout | empty panel frames only (no art) | Page / Panel / Output tabs |
| Lettering | art with balloons; tool strip on the left; style row on top | Page / Panel / Output tabs, **plus** "On this page" list, **plus** a foot: 2 Lettering, Draw as placed, Letter with model |
| Render | art with panel outlines | Page / Panel / Output tabs, **plus** a foot: 1 Art (Generate page), 2 Lettering, 3 Review |
| Edit | art with tools | its own (Fix, Layers), and an Inspector button that brings back Page / Panel / Output |
| Final proof | page grid | its own: Book details, export |

The Page / Panel / Output tabs are the same in Layout, Lettering and Render:

- **Page**: name, size, Layout and format, Look, Cast, Chapter.
- **Panel**: panel 1-2-3 buttons, Shot description, then the whole lettering
  editor (kind, text, Appearance, placement note for the model, Add lettering).
- **Output**: the page prompt sent to the model, and the lettering prompt.

## What is wrong

1. **Layout cannot show or make the art.** You lay out frames blind, go to
   Render to make the picture, and go to Lettering to see it with balloons.
   Layout and Render are one job (describe the page, make its picture) split
   over two tabs.
2. **The same three sub-tabs everywhere**, so the right panel does not change
   with the step. The lettering editor sits in Layout's and Render's Panel tab,
   where it does not belong; the page prompt (Output) shows in every step.
3. **Lettering has four places that edit lettering**: the left tool strip,
   the top style row, the Panel tab's editor, the "On this page" list, and a
   fifth (the foot) that draws it. Which one changes what is not clear, and
   the foot scrolls out of sight under a long Panel tab.
4. **Steps 1-2-3 (Art, Lettering, Review)** appear at the foot of Render and
   (only step 2) of Lettering: a second navigation on top of the tabs.
5. **Edit** has its own panel and an "Inspector" button that brings the old
   sub-tabs back: a third pattern.

## Proposal

The tabs become the steps, in order, and each tab's right panel holds only
that step's controls. No Page / Panel / Output sub-tabs.

**Style Lab · Page · Lettering · Edit · Final proof**

### Page (Layout and Render together)

- Middle: the page. **Frames** shows the panel frames to draw and split;
  **Art** shows the chosen render with the frames over it (on by default once
  a render exists). The renders strip stays at the bottom.
- Right panel, top to bottom:
  - **Page**: name, Layout and format, Look, Cast, Chapter (as today's Page tab).
  - **Panel N** (the panel clicked): Shot description, and **Words**: what the
    panel says, as plain lines (Speech / Thought / Caption / SFX and the text).
    Writing words is script work; placing and styling them is Lettering's.
  - **Art**: workflow and seed line, **Generate page**, and **Prompt sent**
    folded (today's Output tab).
  - **Approve page** at the foot.

### Lettering

- Middle: the art with the lettering; the left tool strip places new
  lettering by clicking, as today.
- Right panel, top to bottom:
  - **On this page**: every piece of lettering, by panel, as the main list.
    Click one (in the list or on the page) to select it.
  - **Selected**: its text, kind, look (font, size, colour, tail) and the
    placement note for the model. The top style row goes; its controls move
    here, next to the text they change.
  - **Draw**: Draw as placed, Letter with model (and its model), always in
    sight at the foot.

### Edit and Final proof

Keep their own panels. Edit's **Inspector** button goes; what it showed
lives in Page and Lettering.

## Decisions for Ronan

1. Merge Layout and Render into one **Page** tab, or keep both and only add
   the art view and Generate page to Layout?
2. Panel words: written in **Page** (script work) and placed in Lettering, or
   written and placed only in **Lettering**?

Nothing is built yet. Mockups: scratchpad rt/mock-*.png.

## Decision (2026-12-12)

Ronan: **"Merge into Page"**: Layout and Render are one **Page** tab, with a **Frames / Art** switch.
Decision 2 (where panel words are written) was not answered; built to the proposal's default:
words are written in Page (kind and text only) and placed and styled in Lettering.

Built: tabs Style Lab · Page · Lettering · Edit · Final proof. No Page/Panel/Output sub-tabs:
Page's right panel is page sections, panel picker, shot, Words, folded "Prompt sent", then Art
(Generate page) and Review (Approve). Lettering's right panel is "On this page", then the chosen
piece only, then Draw as placed / Letter with model. Edit's Inspector button removed (the
inspector never shows in Edit). L and R keys open Page as Frames or Art.
