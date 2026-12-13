# Comic right panels, second rethink (2026-12-13)

Ronan: "our right panels are getting all screwy … we have words in this
section for page when page is more about layout for the panels … all the
sections need a serious thought for each one and how they function and
what's in right place and wrong place."

The first rethink (COMIC_TABS_RETHINK_2026-12-12.md) merged Layout and
Render into Page and left one question open: where panel words are
written. It was built to the default (written in Page, placed in
Lettering). That default is what he is pointing at now.

## Rule for every tab

Each tab answers one question. Its right panel holds only what changes
the answer to that question, top to bottom in the order you use it, with
the tab's main action at the foot, always in sight. A setting that
belongs to the whole comic is set in one tab only; other tabs may show it
as a line, never as a second editor.

## What each tab holds today (measured 2026-12-13, 1920 wide)

| Tab | Right panel now, top to bottom |
|---|---|
| Style Lab | Test prompt, Workflow, Generate test, Use prompt as comic style, Use settings for comic |
| Page (Frames and Art) | Page name and size; Layout and format, Look, Cast, Chapter; Panels picker; Shot description; **Words (Speech/Thought/Caption/SFX, Lettering text)**; Prompt sent (page prompt **and lettering prompt**); foot: Art (workflow, Generate page), Review (Approve page) |
| Lettering | foot actions at the **top**: By hand / Draw as placed, With a model / Letter with model; On this page list; Chosen piece (empty until clicked); Lettering prompt sent |
| Edit | Fix (model, words, Strength, Answers, Fix/Detail/Remove/Extend, Replace with character, Regions); Layers |
| Final proof | Book details (title, author, series, issue, language, summary, right to left); Bundle; Export book. Middle: page grid, note, Open page, **Approve page** |

## What is in the wrong place

1. **Words are written in Page** (kind and text per panel). Page is about
   the panels: how the page is cut, and what is drawn in each. What a panel
   says is lettering.
2. **Two lists of words that do not agree.** On Page 1, Page's Words show
   "Serve yourself!" and a second line; Lettering's On this page shows three
   other pieces (the render's own). You cannot tell which one is drawn.
3. **The lettering prompt shows in Page** (under Prompt sent), and again in
   Lettering.
4. **Lettering's actions sit at the top**, above the list they act on; the
   chosen piece's editor sits below the list and is empty until you click.
5. **Look is edited in Page** (per page) and in Style Lab (for the comic).
   Same for the art workflow: chosen in Style Lab, shown again in Page's Art.
6. **Approve page is in two places**: Page's foot and Final proof.
7. Found while measuring (a bug, not layout): Page 1 says 1 panel (Splash)
   while its art has 3 panels, so the Panels picker shows "1" and Lettering
   says "This take can't be edited on the current layout".

## Proposal

**Style Lab: what does this comic look like?**
Test prompt, Workflow and its settings, LoRAs, Generate test; foot:
**Use for this comic** (style words and settings together). The only
place the comic's Look and art workflow are set.

**Page: how is the page cut, and what is drawn in each panel?**
- Page: name, size and format, layout, reading direction, chapter.
- Panels: picker (matches the frames in the middle), and for the chosen
  panel its **Shot** (what is drawn) and **Who is in it** (cast).
- Look: one line, "Look: Cartoonish animation… · change in Style Lab".
- Prompt sent (folded): the page prompt only.
- Foot: **Generate page** (workflow and seed as a line above it).
- Words go. Approve goes (Final proof has it).

**Lettering: what does each panel say, and where?**
- On this page: every piece, grouped by panel, each with its kind and
  first words; **Add words** under each panel (kind + text). This is where
  words are written now.
- Chosen piece: its text, kind, look (font, size, colour, tail), and the
  note for the model. Opens on the first piece, never empty.
- Lettering prompt sent (folded).
- Foot: **Draw as placed** and **Letter with model** side by side, always
  in sight.

**Edit: fix parts of the picture.**
Unchanged in content. Order: Fix (words, Strength, Answers, the four
actions), then Replace with character and Regions folded, then Layers.

**Final proof: is the book ready?**
Unchanged: Book details, Bundle, Export. Approve page stays here only.

## Decisions for Ronan

1. **Words** written and placed only in Lettering (proposed), or written in
   Page and placed in Lettering (today)?
2. **Look and workflow** set only in Style Lab, shown as a line in Page
   (proposed), or editable per page as today?
3. **Approve page** only in Final proof (proposed), or also at Page's foot?
4. **Cast**: per panel ("who is in it", proposed) or per page as today?

Nothing is built yet. Screenshots of each tab today: scratchpad
rt/tab-frames.png, tab-art.png, tab-lettering.png, tab-edit.png,
tab-style.png, tab-proof.png.

## Decision (2026-12-13)

1. Words: **Lettering only**. Page has no Words section.
2. Look and workflow: **Style Lab only**; Page shows them as a line.
3. Approve page: **Page and Final proof** (kept in both).
4. Cast: **per page** (unchanged).
