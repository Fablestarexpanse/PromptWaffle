# Comic tool audit: a real comic, start to finish (2026-12-15)

The audit run changed no code; the fixes that followed are listed under **Fixes (2026-12-15)** at the end. I ran this on the test copy of the data (old-test), with the debug build from PR #129, local models only.

**The comic:** "Dead Signal", 6 pages of adult sci-fi horror in a modern American comic style. It has swearing, blood and body horror, a kiss that ends at gunpoint, and a monster.
- **Cast:** Rosa Quintero (captain), Dex Okafor (engineer), Mira Hale (company liaison) and The Choir (monster). All four were made in the Character Builder.
- **Panels per page:** 1, 6, 3, 5, 4 and 2.

**Path through the app:**
1. Characters: a reference sheet for each in the Generate panel (Krea 2), then Give to a character.
2. The Assistant wrote the script; it was then imported.
3. Style Lab.
4. Page: Whole page with Krea 2 and with Moss, Panel by panel, Fit to render, Split, Reset, Undo.
5. Edit: box select, By words, Replace with character, Remove.
6. Lettering: drag, Draw as placed, Letter with model.
7. Final proof, then Export book (EPUB).

Before this, four test comics were deleted to the comic trash: Test Comic in his data, and Purrfect Appetite, Step Sibling Obsession and The Bedroom Temptation in the test copy.

## What works well
- **Moss layout with a cast** is the strongest part of the app. Every page put its panels in the frames, about 30 s a page. Characters stayed on-model, the monster reads, and the kiss and gun-under-chin beats came out as written.
- **The Assistant's script was good:** 6 pages and 21 panels, panel counts as asked, the swearing and adult beats kept, and looks taken from the cast. Time: about 2 min 15 s with qwen4-35b-a3b-uncensored.
- **Character Builder plus Generate, then Give to a character:** 4 out of 4 sheets were saved as profile pictures, 24–48 s each.
- **Edit, By words (SAM 3):** "man in orange coveralls" outlined Dex exactly.
- **Letter with model (Ideogram 4.6):** every piece spelled right, upper-case comic lettering, balloons where they were placed. The side-by-side compare is clear.
- **Smaller tools that worked:**
  - Dragging balloons is smooth.
  - Split top/bottom and Split left/right renumber panels in reading order.
  - Undo brings frames back.
  - Fit to render nudged the Moss frames onto the drawn panels.
- **Final proof:** page order, approval marks, reorder and Export book all work. The EPUB has 6 pages at 1024x1536, pre-paginated, with page 1 as the cover.

## Bugs (wrong result or a dead end)
1. **Import puts almost no one in the cast.**
   - The Assistant says ticked names "join the cast of the pages that name them". Only The Choir was added (pages 3, 4, 6).
   - Rosa, Dex and Mira speak on every page and are named by first name, but no page has them. The match seems to need the full name.
   - Without a cast the pages are off-model: page 2 drew Rosa as a redhead in a red suit. With the cast added by hand the same page was right.
2. **The Assistant's Style line came from another comic.**
   - The script's `Style:` line is the open comic's ("Original comic") Style Lab look: "Polished full-color Western erotic comic PAGE 7 … cramped bathroom … never dark".
   - It contradicts a horror brief, and it leaked into the panel text ("heavy blush … glossy highlights").
3. **"Stop using this setup" on one page affects the whole comic.**
   - It moves `style-lab/active-workflow.json` aside (comic.rs:2556), so every page loses the Style Lab setup.
   - Edit's default Fix model, "Comic style (Style Lab)", then fails.
   - The button is cut off at the panel edge and looks page-local.
4. **Picking a model in the Generate panel does nothing while the Style Lab setup is in use.**
   - Choosing Moss there still sent Krea 2. The page showed "Moss layout is for a Moss model…", and that message stayed on screen after Moss was really chosen.
   - The Page tab has no model picker of its own.
5. **Replace with character is blocked by the Style Lab check.**
   - It uses Ideogram, but `run_edit` resolves the Fix workflow first (comic_edit.rs:1240). With "Comic style" chosen and no setup, it refuses with "This comic has no Style Lab settings yet".
   - Switching the Fix list to Ideogram 4.6 does not clear it. The way out is Style Lab → Use settings for comic.
   - On the first click the message appeared below the fold, so the click looked like it did nothing.
6. **Replace with character and Remove did not do the job on a 1024x1536 page.**
   - **Box over Dex** (it also clipped Mira): Mira was replaced instead of Dex.
   - **Dex outlined by By words:** Dex came back unchanged.
   - **Remove with the same outline:** Dex still there.
   - In each case Ideogram got the page or a tall strip squeezed into 1024x1024 with grey bars. It redrew elsewhere and left the masked person as he was.
   - Result: 0 of 3 tries worked.
7. **Approve page in Lettering approved the art without words.**
   - Page 2 was lettered by hand ("Lettered by hand 3"). Pressing Approve page in Lettering approved render 2, the bare Moss art.
8. **Export leaves out lettering that was placed but never drawn.**
   - Pages 2, 3, 4 and 6 went into the EPUB with no words.
   - The only warning is "4 pages are not approved". Nothing says words are waiting to be drawn.
9. **Reset panels after a Split does nothing, and its message is wrong.**
   - It says "The panels are where the layout first had them".
   - `Page::original_panels` (core comic.rs:777) only returns frames of the same count, so any split, add or remove makes Reset useless.
10. **Fit to render with 1 frame on a picture of 5 panels** moved the frame to 0,0 1024x1502, off the page border. It showed only "Saved". It should refuse: "found 5 panels, page has 1".
11. **Lettering, auto-placement on page 2:**
    - Panel 3's reading order is reversed: Rosa's line went right and Dex's reply went left.
    - In narrow panel 5, two balloons were squeezed to 1–2 words a line, forming tall columns over the figures.
12. **Lettering:** the "Chosen piece · panel 1" header stays on panel 1 while a panel 3 balloon is chosen.

## Falls short / could be better
- **Panel counts aren't kept by Krea 2.**
  - Whole page: a 1-panel splash came back with 5 panels.
  - Panel by panel: the one panel came back with a gutter inside it, though the prompt says "A single comic panel … no panel borders".
  - Moss is the only model that keeps the layout; the app does not steer toward it.
- **Lettering words in the look make models draw fake text.** The Assistant writes "White speech balloons…" into Style:, and the Style Lab test drew a page of gibberish balloons. Nothing warns about it.
- **Every page prompt says "Keep speaking characters' mouths closed".** It is always on, so talky pages read stiff.
- **Cast is per page, not per panel, and has no continuity notes.**
  - Dex speaks by radio on page 6, so he was drawn standing there with both arms. He lost one on page 4.
  - The Choir was drawn as several monsters.
- **Character Builder:**
  - No skin tone, build or height fields. Dex came out lighter than intended.
  - Every field goes straight into the image prompt: "human, none" from Ears and Tail, and "swears constantly" from Personality.
  - The library list drops names: rows read "female, mid 40s…".
  - One card reads "1female".
- **Image slots have three names for two slots:** Display image / Reference picture 1 / Profile picture / "New reference picture" (which is slot 2).
- **Import:**
  - "Put it in" defaults to the open comic even for "Write a new comic".
  - Scene stays "not set" though each panel names the place.
  - Book details are not filled: Age rating stays Not rated on a hard-R script.
  - An `SFX:` line that is a description ("unholy chorus of dead voices") becomes lettering.
- **Assistant:** after Create comic its chat switches to the new comic, which is empty. The conversation that wrote the comic stays with the old one.
- **Style Lab:**
  - The test runs at the Generate panel's 832x1248, not the comic's page size.
  - "Use prompt as comic style" keeps the test subject in the style.
  - "Use settings for comic" copies the Fixed seed, so every page used one seed.
  - It shows the Prompts panel's "Done in 24 s" on a new comic.
- **Layout, Page panel:**
  - In Panel by panel the Art card covers the Shot description box at 1920x1040.
  - The run setup row is cut off at the right edge ("Stop using this setu").
- **Edit:**
  - Leaving the tab drops the selection but leaves an old red error on screen.
  - Two people in a box gives no hint about which one will change.
- **Lettering:**
  - After a model-lettered take, By hand and With a model say "Nothing to letter on this render". It reads as if the page has no words.
  - Tails point at a speaker even when that speaker is not in the panel.
- **Prompts board:**
  - Cards cannot be edited in place.
  - New snippet's Create needed two clicks.
  - A new snippet goes onto the board by itself, and one more click adds a duplicate.
- **Final proof:** the note placeholder "Balloon covers her hat in panel 1" reads like a real note.

## Not tried this run
Assistant "Show it the page" and revisions, Generate all pages, Detail, Extend, Regions, Live mode, painting and Stamp, Remove text and balloons, chapters, PDF and CBZ export, page formats other than Comic page.

## Fixes (2026-12-15)
All built, unit-tested, then checked once in the test copy (debug build, local models).

**Bugs**
1. Fixed. Import matches a cast name by any part of 3+ letters (not title words). Checked live: Rosa, Dex and Mira joined the cast by first name.
2. Fixed. The Assistant is told a comic's look is for that comic only; a new story of another genre gets its own Style line.
3. Fixed. The button reads "Stop Style Lab setup", its title says it is for the whole comic, and the row wraps instead of cutting it off. Edit's Comic style needs the setup only when it redraws with it.
4. Fixed. With a Style Lab setup in use, Workflow opens Style Lab, and the Moss warning says the setup decides. The warning clears when a workflow is adopted.
5. Fixed. Replace, Remove and Detail no longer need the Style Lab setup. An Edit error scrolls into view.
6. Fixed. Ideogram and FIBO get a tight crop at the selection's own shape (about 1 MP, no grey bars). The instruction says where the person stands ("on the left of image 1"). Checked live: Dex outlined by By words became Rosa, and Mira stayed.
7. Fixed. Approve page in Lettering approves the newest lettered take while the shown take still has words waiting. Checked live on page 2: render 3 was approved.
8. Fixed. Final proof warns about pages with words placed but not drawn, and **Draw the words on them** draws them. It also warns about words placed for panels moved since the picture was made. Checked live: pages 1, 3, 4 and 6 were drawn, and the new EPUB has words on all 6.
9. Fixed. When the count differs, Reset says how many panels the layout first had and points to Undo.
10. Fixed. Fit refuses a single region covering 90% or more of the picture ("No gutters found").
11. Fixed. A piece left of the one before is tried below it first, and balloons are at least 190 px wide. Checked live: page 3 panel 2 reads top right, then left below.
12. Fixed. A dragged balloon becomes the chosen piece. Checked live: the header followed to panel 2.

**Falls short**
- Look and lettering words: the comic-script skill and the Assistant say Style has no places and no lettering. The Style Lab box is now "Look" with a no-balloons hint.
- "Keep mouths closed" was dropped from every page prompt; old renders still read right.
- Character Builder:
  - New Body field (Dex's skin, build and height).
  - Personality and "none"/"human" values stay out of the prompt.
  - Rows are named by the character's name.
  - The first slot is "Profile picture"; the others are "Reference picture N".
  - "1female" is in that character's saved data, not the code.
- Import:
  - "Put it in" goes to the open comic only for scripts that start past page 1.
  - New lines: `Scene:` (per page), and `Genre:` and `Rating:` (into book details). Checked live: scene, genre and "Adults Only 18+" saved.
  - An SFX line of more than 4 words goes into the panel shot as a sound.
- Assistant: after Create comic, the chat moves with the new comic. Not checked live, since it needs a model run.
- Style Lab:
  - Test subject field: the test prompt is subject plus look, and "Use Look as comic style" leaves the subject out.
  - Tests are made at the comic's page size (checked: 1024x1536).
  - The status shows only for its own test (checked).
- Seed: **not a bug.** The pages had different seeds and the Generate panel is on Random. Only Style Lab tests hold one seed, on purpose, so tests compare.
- Page panel: the Art card does not cover the Shot description (checked), and the run row wraps.
- Edit: leaving the tab clears its message.
- Lettering:
  - A model-lettered take says so instead of "Nothing to letter".
  - A speaker not named in the panel's shot gets a tail to the panel's side.
- Final proof: the note placeholder says it is a note to yourself, not exported.

**Left as they are**
- Krea 2 panel counts: model behaviour.
- Per-panel cast and continuity notes, and editing board cards in place: features to agree first.
- Snippet Create taking two clicks was likely the test driver. A new snippet going onto the board is intended.

## Second pass (2026-12-15): tools not tried the first time
On the test copy, local models only. "Worked" means run in the app and the result looked at.

**Worked**
- Edit:
  - Remove with the tight crop: the creature in page 4 panel 3 was removed (Ideogram, 512x528 crop, about 20 s). The fill is soft.
  - Detail: 4x answer.
- Remove text and balloons: page 6's drawn SFX ("UNHOLY CHORUS…", "VVVRRRMM") came out and the art stayed (about 20 s).
- Letter with model on the clean take: every word right, and the SFX drawn again in comic style.
- Assistant:
  - Write a new comic with Dead Signal open: its own Style line, plus Scene, Genre and Rating.
  - Review and import defaulted to A new comic.
  - Create comic moved the chat to the new comic, and its Comic list follows.
- Import of that script: caption, SFX, a Thought for Cat, the scene, Cat in the cast, Genre Comedy, Rating Everyone.
- Start tab: page counts and book details right. Square, then Apply to every page, resized the panels.
- New comic with no Style Lab: Generate page drew a 1024x1024 page on Moss in about 25 s, with 3 panels in their frames and Cat on-model.
- Lettering:
  - Placement of a caption, an SFX and a Thought was sensible.
  - Draw as placed, then Approve.
- Chapters: they show in the Pages list, and the PDF has bookmarks on pages 1 and 4.
- Export: the CBZ has 6 pages and a ComicInfo.xml. The PDF has 6 pages.

**Fixed**
1. **Edit with Krea 2 Raw drew speckled noise (Fix, Extend, Live).**
   - The edit graph fed the negative through ConditioningZeroOut. At CFG 3.5 that breaks Krea 2 Raw.
   - Style Lab's art graph already used an empty negative; the edit graph now does the same at CFG above 1.
   - Checked: the same Fix with an empty negative drew a framed ship, and Extend drew a wider corridor.
2. **The Panel tool selected nearly the whole page on a Moss page.**
   - Its gutters are thin dark lines in a cream border, so the snap walked out to the page edge (931x937).
   - A snapped box that takes in another panel's middle now falls back to the layout frame. Checked: 486x488.
3. **Lettering Approve could take a lettered take made from older art.**
   - On a Remove text take it pointed at "Lettered by hand 2", made from the art that still had its text.
   - It now takes only a lettered take newer than the take shown.
4. **The bar on a model-lettered take said it "can't be edited on the current layout".** It now says the take is already lettered.
5. **Page setup (Start, or the format list) left Reset panels' frames at the old page size.**
   - On a square page, Reset would have put 1536-tall frames back.
   - `Page::put_on_page` now stretches them too, with a test.
6. **Draw as placed left the art take on screen**, still saying "Lettering waiting to be drawn". It now shows the lettered take.
7. **Replace characters and Remove text tiles looked ready on a page with no render.** They are now greyed out and say "Needs a render".

8. **Automatic lettering covered faces.** He asked for this check.
   - Lettering now finds the heads in a take once with SAM 3 (`head:20`, about 2 s) and keeps the boxes in its render.json (`Render::faces`).
   - Automatic balloons keep off those heads. They move to another height or panel edge, down to 80% of the type size, and if nothing fits they go where they always did.
   - Placed pieces are untouched.
   - SAM 3 in ComfyUI keeps only the best match unless the words say how many ("head:20"), so By words in Edit also finds only one. Left as it is.
   - Checked on Dead Signal page 2: the faces in panels 1 and 3 were under balloons and are now clear. The drawn take matches the preview.
   - Tails (he asked for this next): a tail points at its speaker's head.
     - SAM 3 searches each panel for the cast members its shot names, from gender plus the first clothing item ("man in grease-stained orange engineer coveralls").
     - Each head goes to the character whose mask covers it most, at most one head per character per panel. Unnamed heads are the fallback (nearest the speaker's side).
     - Searching the whole page tagged Rosa's head as Mira; panel by panel was right.
     - Checked on page 2: Dex's two lines went to Mira and to the frozen corpse, and now go to Dex.
     - Bug found on the way: the page-scaling step dropped the names, so node passed while the app failed.

9. **Start's Page setup kept the old page count** ("The 1 page is Square" with 2 pages) after a page was duplicated or added. It now counts again when the pages change.
10. **The Assistant dropped a refused message.**
    - With Show it the page on a page that has no picture, the refusal also emptied the box, and Resend took the message out of the chat.
    - Both now keep it.

11. **Make page (Panel by panel) put the lettered take under the panels.**
    - With "Lettered by hand 2" chosen, the new page had the caption and "Mine now." drawn into it, and it was filed as art, so Lettering would letter it a second time.
    - Make page and the Page tab's view under the panels now use the newest art take when the chosen one is lettered.
    - Checked: the new page has no words in it.

Also run this round:
- Regions: two areas, Fix each, 66 s, each kept as a layer.
  - A glass of orange juice asked for in a porthole came out a smear, even with an empty negative, no Differential Diffusion, or another seed.
  - Krea fills a window with what fits a window. A rectangle at 100% gives a hard-edged patch.
- Live: a red stroke became a fire extinguisher (30 s).
- Clean up: 9 s. It leaves words alone (PLOP stayed); Remove text is for those.
- Generate all pages:
  - With every page drawn it says so.
  - With one page without a picture it drew it (12 s). The captain came out as a cat, since he is not in the cast.
- Show it the page: a revision with Apply to page, in about 70 s.
- A testing slip, not an app bug: screenshots of the window include its title bar (30 px), so drags from them land 30 px low.

**Not changed, worth a word**
- PDF size: a 1024x1536 page at 300 to the inch prints at 3.4x5.1 in (245x369 pt), much smaller than a printed comic.
- Extend with Krea 2:
  - It left a white band at the top.
  - It added a person ("no new people" is in the prompt).
- The answer picker floats over the art beside the selection, so a new drag that starts on it does nothing. It has a grip to move it.
- Starting another Edit run while an answer waits files that answer under earlier tries, and the page shows the original again.

Third round:
- Stamp: Alt+click the mug, paint onto the floor, and a soft-edged copy appears. With no layer chosen it says to choose one.
- Panel by panel: Generate panel 2 drew it at the frame's shape in 20 s.
- EPUB:
  - 6 pages, `mimetype` first and stored, fixed layout, cover, the chapters in the table of contents.
  - Its language is set; other book details (genre, rating) were never set for Dead Signal.
- Trash: Put back brought a comic back. The Assistant's Comic list shows it once the list is opened, as designed.
- Lettering: dragging Speech onto the page opens a typing box. Typed words make a placed balloon; Delete removes it.
  - A drop on existing lettering overlaps it, since dropped pieces stay where they land.

**Not tried:** nothing in the tool list is left.

Fourth round ("Keep testing"):

12. **Style Lab put the test subject into styles.**
    - A test is sent as "{subject}. {Look}", and Save style kept that whole prompt. Use then put "a scarred salvage captain in an olive flight jacket in a dim airlock" into another comic's Look.
    - Restore test setup and Use this test's setup and prompt had the same fault. Use this test's setup would have put the subject into the comic's style.
    - Now all three take `comic::test_look`, the prompt without the subject. Checked: a new save holds only the Look; Dead Signal's style is unchanged after Use this test's setup.
    - The Captain's Mug Style Lab draft in the test copy was put back to the comic's Look; its workflow-draft.json was overwritten by the Use.
13. **Fit to render found nothing in a small imported picture.**
    - The 500 px picture's gutters are 2 px; the least was 4 px. Now 2 px, still at least 0.4% of the picture.
    - An imported page has one frame, and with three panels found it said "Nothing moved". A page with one frame now takes the panels found as its frames.
    - Checked: made2 went from 1 frame to 2. The top row's gutter is 1 px after the scale-down, so it was not split; 1 px would cut at thin light lines in art.

Also run: Generate test (48 s), Browse/Use/Delete style (goes to Deleted styles), Add pictures as pages (made2 as page 4), Move page earlier and later, Ctrl+Z/Ctrl+Y on Fit to render, right-to-left EPUB (`page-progression-direction="rtl"`), Approve in Final proof.

Not changed:
- Page order is not in Undo, which is for the open page; Move earlier and later undo it.
- Export book waits while any page has no picture, and says which.
- A changed page loses its approval.

Fifth round (after PR #130 was opened):

14. **Step progress showed "83/8192" during Remove.** That was `Ideogram46MagicPrompt` counting tokens against `max_length` 8192. `StepWatch` now keeps progress only when its max is 1 to 1000. Checked: the next Remove showed 4/12 and 12/12.
15. **Letter with model drew the caption as a balloon.** The style line says "oval balloons", and the row only said "Caption". Rows now say "Caption box (rectangular, no tail)". Checked: one run with the same seed kept the box.

Also run:
- Replace with character (Mira Hale on the right-hand woman in panel 1): 19 s, one answer with a wipe line.
- Remove on the flashlight: 9 s, with a clean empty hand.
- Letter with model: 28 s, all words right.

Sixth round:

16. **Remove text and balloons removed the comic's mug.**
    - On The Captain's Mug page 1 (art with no lettering), Ideogram 4.6 took out the mug in all three panels. The mug has a printed logo and steam.
    - The prompt now says to keep every object, including ones with words printed on them; that steam, smoke and motion lines are art; and to change nothing when there is no lettering.
    - Two runs after the change each kept one mug of three, a different one each time; the window view and a wall panel also changed. **Not solved**: model behaviour. The old render always stays.

Also run:
- Detail on the cat's head: 30 s, the same drawing, a little sharper.
- Make take: a new `image_edit` render.
- Lettering style Noir: it goes into the Lettering prompt sent and does not change the placed balloons, as the wiki says. Set back to Classic.
- Import script (pasted): 2 pages, the layout, scenes, style, genre and rating, and "[left]" as a left tail.
- Generate page on the imported comic: 24 s, the layout and shots as written.

Seventh round:

17. **Two panels with no Layout line became two slivers.**
    - The Assistant's "The Last Bloom" pages have 2 panels each. It wrote "Layout: 2 / 1" (3 slots), so the importer dropped that line.
    - The fallback then paired the panels in one row: 490 × 1504 each, for a "wide shot".
    - Portrait presets start at 3 panels. Now 2 panels stack on a page taller than wide; a strip still puts them side by side (test `two_panels_with_no_layout_stack_on_a_portrait_page`).

Also run:
- Lettering on the imported comic: heads found (3), nothing over a face, and "There you are." pointing at the keeper.
- Assistant, Write a new comic: a script in about 2-5 min, Review and import, Create comic. The Assistant follows the new comic.
- Character Builder: Save character writes the snippet with its prompt and tags.
- Prompts board Generate: 20 s, picture shown.

Eighth round: can the Assistant run the tool by itself?

Ronan asked whether the Assistant can make a comic from start to finish, check its own work, and act on "on page 2 panel 3, redo it with…".

**What it can do now:** write a script (Review and import, Create comic), revise the open page's script (Apply to page), and check a render. Every step waits for a button press. It has no tool calls: it cannot open a page, generate, run an Edit tool, letter, or approve. A "redo panel 3" changes the shot text only; the art stays until someone presses Generate or uses Edit's Fix.

18. **Revise rewrote the wrong page.** "On page 2 panel 3, …" with page 4 open put a screaming helmet face into page 4's panel 3, with no word that it had. `assistant::named_pages` reads the page numbers in the request; if none is the open page, Revise stops with "You named page 2, but page 4 is open…" and the words stay in the box. Checked live.
    - With page 2 open, the same request changed panel 3's shot only, and Apply kept the layout and lettering.
    - The reply began with the model's own reasoning ("The user wants a one-page script…"). Not changed.
19. **Check the page's render repeated the script.** With page 2's shot changed to a scream and the art not yet redrawn, it answered "jaw dropped wide open; matches" over a closed mouth.
    - Asked about the picture alone, the same model said the mouth was "nearly closed" and the eyes "calm".
    - The check now runs in two passes: `blind_look_instructions` with the picture only, then the script with `described_note` and no picture.
    - Checked: panel 3 is reported as "mouth only slightly open … rather than wide with terror". Two other real misses were found too (Dex not visible in panel 2; panel 5 not as shot). It takes 90 s instead of 35 s.

Not changed, worth a word: the Assistant gave the moon-base comic the Look of the comic picked in it (Test Lighthouse, "quiet coastal mood"), as PR #102 has it. For a new comic, the Look of another comic may not fit.

## Round 9: Assistant step by step (2026-12-15)

He asked: "Can we give the agent the tools it needs for this tool". Built as step lines with Go/Skip/Stop on each step (his choice: asks before each step). Spec: docs/superpowers/specs/2026-12-15-assistant-steps-design.md.

Live run on the test copy, Dead Signal page 2, "make the frozen face scream":

- Revise panel 3's shot, Redraw panel 3 (72 s), Check (2 passes, 115-135 s), Revise again, Redraw, Check, Letter by hand (46 s), Approve: all ran. The check caught the redrawn panel missing its shot each time.
- Bugs found and fixed while testing: the panel run is sent from its own task, so the first wait read "not sent"; after a restart the task list reset and typed words went to Write a new comic (a chat with steps now reopens on step by step, and a step's follow-up does not depend on the task); Write a new comic stayed marked selected; after Skip it proposed the same step again (it is now told not to); the panel-art lookup used the list position instead of the panel number.
- Stop during a redraw took the ComfyUI run back (queue empty).
- Open, not fixed: the art model drew panel 3 as two pictures (a strip of the cast over the face) both times. Panel prompts now name only the cast the shot names; the face it drew was still Dex's (his description is sent because the shot names his hand), and the "leave background in the upper third" line for balloons may be what makes the top strip. Not tried yet.
- Open: with "unload after every answer" on, the first answer after a run took about 7 minutes (LM Studio loading the 35B model again); later answers took 26-47 s.
- Open: the model's reasoning still shows at the start of some answers ("The user wants…").

## Round 10: @ names for characters (2026-12-15)

He asked for identifiers the agent could use instead of names, easy for the user to enter. Built as @ names: `@dex` in a shot = drawn; a plain name = words only (round 9: "Dex's hand" sent Dex's whole description and his face was drawn). Live: the Drawn here chips insert at the cursor, an unknown @ name shows in red, the Builder shows the default, and the Assistant wrote `@rosa`, `@dex`, `@mira` in a revised shot. Not yet run: a panel drawn from an @-named shot.
