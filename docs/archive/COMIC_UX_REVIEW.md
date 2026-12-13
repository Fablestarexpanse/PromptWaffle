# Comic view: usability walkthrough (2026-12-10)

Four passes through the Comic view on throwaway libraries (one empty, one a
copy of the 24-page Fablestar review comic), window on half of a 5120 px
screen. Nothing was generated; the ComfyUI passes were read from the screen
and the code, not run. Findings are ordered by how much they cost a user.

## Profiles

1. **First-timer**: never used ComfyUI or Moss, wants one page.
2. **Script-first writer**: has a script in the usual format, wants pages from it.
3. **Two-pass power user**: art in Moss with no text, lettering after (Ronan's flow).
4. **Letterer**: cares about balloons, tails, type, reading order.

## High

- **The page is the smallest thing on screen.** The canvas column is about
  18% of the width and not resizable; the inspector's text fields stretch
  over 900 px. A rendered page shows at about 260 x 390 px. "100%" zooms
  inside the same narrow column, so only a slice is visible. Wanted: a
  draggable divider (or the inspector capped at ~480 px and the canvas
  taking the rest), and wheel zoom / pan on the render.
- **No path for a first run.** Generate with no workflow opens the Generate
  panel with "Load a workflow first. Use the one open in Workflow or the one
  ComfyUI last ran". Correct, but a newcomer does not know what a workflow
  is, and the panel covers the Generate button. Wanted: an empty state on
  the canvas with the three steps (describe panels, choose workflow,
  generate) and a "Set up ComfyUI" button.
- **Comic style looks filled in when it is empty.** The placeholder reads
  like a real style; the prompt then has no style line. Wanted: a shorter
  "e.g." placeholder or a "Use this example" button.
- **Dialogue vanishes from the prompt with no explanation.** With Text and
  SFX unticked (the default), typed dialogue is not in the Output prompt;
  it sits in the collapsed "Full prompt reference". The footer's "Include
  in art pass: Text / SFX" does not say that unticked means "letter it
  afterwards". Wanted: one labelled choice, "Lettering: add after the art
  (recommended) / draw in the art", and a note under the prompt: "3
  lettering rows held back for the lettering pass".
- **Script import accepts one dialect only.** "PAGE ONE", "PANEL 1" on its
  own line, or a blank line between a panel and its dialogue fail with
  "Line 14 - Expected Panel 4 with a shot description". Wanted: accept
  number words, headings on their own line with the description on the
  next, and upper case; show the format rules beside the box; preview live
  instead of behind a button.
- **Actions appear and disappear in the footer.** Generate page, Clean art,
  Apply lettering and Run image edit only exist for certain selected
  renders, and the footer changes height. A user cannot learn where the
  lettering step is. Wanted: a fixed row of steps, "1 Art, 2 Lettering,
  3 Approve", each disabled with a reason when it does not apply.

## Medium

- **Layout controls are on every tab.** Page layout and Panels sit in a
  column beside Page, Panel and Output alike, taking 150 px, and "Panels"
  buttons (Add, Split, Remove) are not the same thing as the Panel tab.
  Move them into a Layout tab or a toolbar over the canvas in Layout view.
- **Layout name is wrong after editing.** A five-panel page shows "Splash -
  changed". Show "Custom (5 panels)" once it no longer matches.
- **Panel picked in the inspector is not shown on the render.** In Render
  view, buttons 1 to 5 give no highlight on the picture; clicking the
  picture does not pick a panel. Wanted: outline the panel, click to pick.
- **Layout view shows numbers only.** No sign of which panels have a shot
  or lettering. Show the first words of the shot and a balloon count.
- **Copy / Clear on every field.** Six pairs per lettering row. Keep them on
  the prompt and the long fields; drop them from Speaker and placement.
- **Lettering row is tall.** Type select is full width, two rows fit on
  screen. Make a compact row: type as icon buttons (speech, thought,
  caption, SFX), speaker and side on one line, details under a chevron.
- **"Image edit placement" is jargon** and sits in every row though it only
  matters for the image-edit route. Rename "Where to put it (for the edit
  model)" and hide it unless an edit workflow is set.
- **Renders strip is cramped.** One or two takes visible, horizontal scroll
  only, "Render 1" says neither Art nor Moss nor when. Wanted: taller
  strip or a grid popup, labels "Art / Moss / Lettered / Cleaned", time,
  and compare two takes side by side.
- **No delete for a render, no rename or delete for a comic.**
- **Seed row** takes the top of the view. "After each run: Fixed /
  Incremental / Random" and "Next seed" are fine for the power user and
  noise for everyone else; fold into the Generate button's dropdown.
- **Output chooser is a select with two entries** (Art pass, Moss layout).
  Make it a two-button toggle beside Generate.
- **Project controls are a pile of small buttons** (New, Import, Export
  draft, Export approved). Make a "Comic" menu button: New, Import script,
  Rename, Export draft, Export approved, Delete.
- **Names are cut off**: project select ("Fablestar Expan"), page title,
  page rail. Widen the rail or wrap; tooltip already exists.
- **Import preview's page select is stretched tall**, and says "1 pages".
  "Create comic" looks enabled before a preview exists.
- **"0/24 approved"** is small grey text; approval is the gate for the
  final export. A progress bar over the page rail and a tick per page
  would read better. Disabled "Export approved" needs its reason visible,
  not only in a tooltip.

## Low

- Proof handles (tail tip dot, origin square) are small and unlabelled; a
  legend line under the canvas would help. Tails are hard to see at fit
  size.
- "Pin positions" and "Aim tail" appear only in Proof; fine, but nothing in
  the Panel tab says Proof exists.
- No undo for panel edits or lettering changes.
- No keyboard: arrow keys to nudge a panel, Delete to remove, PgUp/PgDn for
  pages, Ctrl+Enter to generate.
- No page reorder or duplicate; order is by name only.
- No "generate all pages" or queue of pages for a long script.
- Error line under the footer stays after the Generate panel is closed.

## What works

- Layout editing: drag, snap, split, numbered reading order.
- Script preview: layout thumbnail with shots and lettering per panel.
- Lettering proof on the render with draggable balloons.
- Kept renders with seed and "Use render seed".
- "Page changed since this render" and approval reopening on edits.
