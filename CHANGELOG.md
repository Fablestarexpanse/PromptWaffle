# Changelog

All notable changes to PromptWaffle will be documented in this file.

## [Unreleased]

- Comic: characters have an **@ name** for shots (`@dex`; blank: the first name), set in the Character Builder. `@dex` in a shot means Dex is drawn and his description is sent; a plain name is only words. **Drawn here** under the shot box inserts the page cast's @ names; an unknown one shows in red. Models always get the full name. The Assistant writes shots with @ names, and an unknown one is sent back to it.
- Assistant: new task **Work on the comic, step by step**. It proposes one step at a time on a card (revise a panel's shot, generate a page, redraw one panel, letter, check, approve, open a page) and runs it only on **Go**; **Skip** and **Stop** too. After each step it is told the result and proposes the next. Steps run through the Comic view's page store, like the buttons (Undo, new renders). Step lines (`Step: redraw page 2 panel 3`) work with any model.
- Comic: a panel's own prompt (Panel by panel) names only the cast its shot names, not the page's whole cast; a shot naming nobody keeps them all.
- Fixes from the comic audit (docs/AUDIT_2026-12-15_COMIC_RUN.md):
  - Comic Import:
    - The cast is found by first name.
    - New Scene:, Genre: and Rating: lines; long SFX descriptions go into the shot.
  - Comic Edit:
    - Replace, Remove and Detail no longer need the Style Lab setup.
    - Ideogram and FIBO get a tight crop of the selection, and Replace says which person to change.
    - With Krea 2 Raw, Fix, Extend and Live draw again instead of speckled noise.
    - The Panel tool keeps to the frame on pages whose gutters are dark lines.
  - Comic Lettering:
    - Approve takes the lettered take, only one newer than the take shown.
    - Balloons keep reading order and a usable width, and tails point aside for an off-panel speaker.
    - Draw as placed shows the lettered take.
  - Final proof: warns about undrawn words, or words on moved panels, and has **Draw the words on them**.
  - Character Builder: Body field; personality and "none" values stay out of the prompt.
  - Style Lab: Test subject field, and tests at the page size.
  - Comic Lettering keeps off faces: SAM 3 finds the heads in a take once (kept in its render.json), and automatic balloons move off them while there is room. Placed pieces stay put. Tails point at the speaker's own head (SAM 3 finds each cast member a panel names, by what they wear), else at the head on the speaker's side.
  - Comic Page, Panel by panel: Make page, and the view under the panels, use the newest art take when a lettered take is chosen, so words are not drawn into the art.
  - Style Lab: Save style, Restore test setup and Use this test's setup and prompt take only the Look; the test subject ("a scarred captain in an airlock") had been saved into the style and the comic's style with it.
  - Comic Page: Fit to render finds 2 px gutters in small pictures, and a page with one frame (an imported picture) takes the panels it finds as its frames.
  - Step progress shows only sampler steps: Ideogram 4.6's prompt writer had shown as "83/8192".
  - Letter with model asks for a "Caption box (rectangular, no tail)"; with just "Caption" the model drew the caption as a balloon.
  - Remove text and balloons tells the model to keep objects with printing on them, and steam and motion lines; it had taken a mug with a logo for text. Better, not solved: see the audit file.
  - Scripts: a page of two panels with no Layout line stacks them on a page taller than wide; side by side they were two slivers 490 wide.
  - Assistant, Check the page's render: the model describes the picture before it reads the script, then compares. Shown both at once, it repeated the script back ("jaw dropped wide open; matches") over a closed mouth.
  - Assistant, Revise the open page: a request that names another page stops with a note, instead of rewriting the open page.
  - Start: Page setup counts the pages again after one is added or duplicated.
  - Assistant: a message refused before sending (no picture to show) stays in the box, and Resend keeps it in the chat.
  - Comic Page:
    - Clearer Reset panels and Fit to render messages.
    - Replace and Remove text tiles wait for a render.
    - A new page size also moves the frames Reset panels goes back to.
- Comic Page: Fit to render finds the panels a whole-page render drew (by its gutters) and moves the page's frames onto them, when it finds as many as the page has.
- Comic Page: Reset panels puts a page's frames back where its layout first had them (kept when the layout is chosen; for older pages, from the page's oldest render, else the preset of that name).
- Comic Page: a chosen panel's sides can be dragged anywhere along their length, and its handle squares take the mouse a little way around them, on Frames and on the art.
- Comic Page: a pink guide line shows the snap line a dragged panel edge has caught on; dragging redraws the page only when the panel really moves.
- Comic Page: Snap on/off for dragging panel edges (off: anywhere, across other panels); panel by panel, Approve page and Edit make the page from the panels first, where they used to take the whole-page render under them.
- Comic Page, Panel by panel: Custom size is now Set size, the long side in pixels, with the other side following the frame's shape, so a resized panel is drawn at its new shape.
- Comic Page, Panel by panel: Delete (or the bin) throws away the chosen panel's art to the comic trash; the chosen panel's frame can be resized from its corners and edges on the art; the Art card no longer runs past its edge when the Assistant is open.
- Comic Page, Panel by panel: Under: Page render or Blank page, for a page render whose panels do not line up with the layout; clicking a panel try no longer closes the app.
- Comic Page: the Art section is one card: Whole page / Panel by panel, Generate, the run's state, then the tools for the render shown; the panel settings are compact rows.
- Comic Page: Panel by panel beside Whole page under Art. Each panel is drawn on its own at its frame's shape (or a size you set), fitted with Fill or Whole, zoom and drag, with its tries kept; Make page from panels joins them into a new render. Generate all panels draws them in turn.
- Comic Edit: Comic style (Style Lab) in the Model list redraws the selection (for example a panel picked with the Panel tool) with the comic's Style Lab settings: its model, LoRAs and sampler; with the box empty it draws that panel's shot; a Character pick adds their look.
- Assistant: Show it the page sends the render on screen to a vision model, which lists what is off and gives the page back with fixed shots to apply; Free the graphics card now also unloads the model after each answer; thinking a server sends without its opening tag is hidden; notes round a script are shown above it.
- Comic scripts: a bracketed note after a name (`Kenna [laughter]:`) no longer stops the import; the note is passed over. The Assistant's scripts were refused for it.
- Comic Edit: Stamp (Alt+click where to copy from, then paint), Clean up brush (brush over specks; the instruction model redraws the spot), Size and Softness sliders, [ and ] resize the brush.
- Comic Lettering: a Lettering style for the whole comic (starting points: Classic comic, Manga, Webcomic, Noir, Children's book, Retro 1960s), put into every page's lettering prompt; Approve page works in Lettering.
- Comic: Import script button at the top of the Pages list, in every tab.
- Runs show the sampler's steps (“step 12 of 30 (40%)”) instead of seconds, read from ComfyUI's websocket; the Edit tab's answer being made shows them too (12/30).
- Comic Edit: green **Use this one** makes the page as you see it the preferred take (saving the layers as a new take first), so Lettering opens on the edited picture instead of the original.
- A character moved into a folder inside `characters` is still found: Character Builder, Cast, Give to a character and the Edit tab read the folders under it (not `images`).
- Sidebar: a **New folder** button beside the **Snippets** heading makes a top-level snippet folder in one click.
- Comic Page tab: the art tools are four coloured tiles under **Generate page** (Prompt and run, Replace characters, Remove text, Approve page); a tile opens its box below, outlined in its colour.
- Comic tabs: **Edit** comes before **Lettering** (fix the art, then letter it).
- Characters can have up to four named **reference pictures** (outfits, looks for other scenes) besides the display picture. Every place that takes a character picture lists them all by name: Replace with character and Reference in the Comic Edit tab, Replace characters on the Page tab, and Give to a character in the Generate panel. Older characters keep their reference sheet as the first one.
- Character Builder has **Ears** and **Tail** fields; they go into the prompt after the eyes and into the look a comic page uses.
- The Assistant takes a note written for a character in a page's **Cast** as that character's description on that page.
- Comic Edit: the Character list in the settings menu no longer grows 160 px tall.
- Comic Edit, **Replace with character**: the person keeps the page's facial expression, head angle and gaze instead of taking the reference sheet's calm face (new instruction, tried on Ideogram 4.6). **Prompt sent** shows the instruction the model gets and lets you rewrite it before it goes; **Use the made prompt** goes back.
- Comic: **Remove text and balloons** on the Page tab's Art and in Lettering takes every speech balloon, caption, sound effect and other text the art model drew out of the chosen render and paints the art behind them, as a new **Text removed** render. Edit model: Ideogram 4.6 edit by default, or any mask-free edit workflow of yours, or the one open in the Workflow view. It replaces the hidden **Clean art**, which worked only on art made with no text asked.
- Assistant: **Resend** sends your last message again in place of its answer.
- Toolbar: the **Generate** button is gone. On the Prompts board its panel is always on the right (the Assistant still takes its place while open), and ComfyUI's light is in the panel. Going to Comic no longer brings the Generate panel along; it opens there only when a Comic step needs it, and in Workflow from **Use for Generate**.
- Board reference pictures in the toolbar: their expand and remove buttons fell outside the small thumbnail and were cut off, so a reference picture could not be removed. They now sit inside it, at its bottom right.
- Generate panel: **Give to a character** (was **Assign image**, the last button) is now the first button under each picture, and its choices read **Profile picture** or **Reference sheet**. **Workflow settings** starts folded, so the pictures are not pushed far down.
- Comic Edit: the default Krea 2 model is now the base Krea 2 Turbo file (`krea2_turbo_fp8_scaled.safetensors`, as ComfyUI's template names it) instead of a community fine-tune; without it, Edit takes the first Krea 2 model ComfyUI has, and a model you chose before is kept.
- Generate panel: **Change** and its buttons become one **Workflow** list, as in Style Lab: its first line names the workflow in use, then the workflows that come with PromptWaffle, every model by family, saved styles, and the open or last-run ComfyUI workflow.
- Prompts board: the Generate panel stays open on the right (the Assistant still takes its place when opened), and it gains Style Lab's options: **Use a model ComfyUI has…** (every model by family), **Use a saved style…**, and **Workflow settings** with every setting the workflow has and **Add a LoRA**. Settings no longer show through under the Generate button when the panel scrolls.
- Style Lab: **Saved styles**. Save the chosen test (workflow, settings, LoRAs, prompt, picture as cover) under a name; **Browse styles** shows them as cards with search, **Use** loads one, the pencil renames it, **Export…** writes a PNG that carries the style, **Import…** reads that or any picture ComfyUI saved (its workflow and prompt). Deleted styles can be put back. Shared by every comic.
- Style Lab: the Workflow list now has every model ComfyUI has from a known family (Krea 2, MOSS, Qwen Image 2.1, Flux 3 Klein, Anima, H3 Image, FIBO 2), each made into a plain text-to-image workflow with its own encoder, VAE, steps, CFG and size, ready for LoRAs. Krea 2 Raw runs at 28 steps and CFG 3.5 with an empty negative (it was a pale sketch at turbo settings), in Edit too.
- Style Lab: a test can be deleted (the bin under it; it goes to the comic's trash, and Start ▸ Trash puts it back) and compared with another, **Side by side** or with a **Slider** line dragged across the picture.
- Style Lab: while a test picture is being made, a box over the picture area says so, with the run's time, as on Page and Lettering. Before, only a status line on the right said a run was going.
- Comic Start: **Page setup** shows a tile for each page size, drawn to its shape, instead of a list, and a **Custom** tile for your own width and height (256 to 4096 pixels, rounded to 8). **Book details** gain artist, letterer, publisher, year, genre, age rating, tags, copyright and website, in two columns; they are written into EPUB, CBZ (ComicInfo.xml) and PDF exports.
- Assistant: the **Comic** list shows a comic made, renamed or deleted in Start. Before, it kept the comics it had when the panel opened.
- Assistant: the **Look** list is gone. The look is set in **Style Lab**: working in a comic, the Assistant is given that comic's Style Lab look and writes to suit it, and pages it adds use it. A comic it creates from the Prompts board takes the script's style as its Style Lab look.
- Assistant: a **Comic** picker at the top of the panel says which comic it works in, and switches it: choosing a comic opens it (with its pages and its chat), **None (Prompts board)** goes back to the board. Before, it followed whichever comic happened to be open, with nothing on the panel saying which.
- Comic Start: each comic in the list shows how many pages it has, and the bin to delete the open comic sits beside **Open** in its row (it was under More). **Import images** moved to This comic as **Add pictures as pages**, since it adds to the open comic; **New comic** is the main button.
- Comic: a **Start** tab before Style Lab replaces the **Comic ▾** menu and the bin beside it. Opening the Comic view lands on it. It lists your comics (open, New comic, Import script, Import images), renames the open one, sets every page's size and reading direction at once (**Apply to every page**, asked first), holds the book details (as in Final proof), Generate all pages, the two exports, the tour, the trash and Delete comic. The picker over the pages still switches comics.
- Moving a comic page renumbers the pages named **Page N** to match their place, with the Earlier/Later arrows or in Final proof. Other names, such as "Cover", stay.
- **Import script** (and the Assistant's **Review and import**) can put the pages into the open comic: **Put it in** chooses a new comic or the open one, and each script page goes onto a page you choose (**Replace**) or in as a **New page** at the end. **Add page** beside the preview list adds a page to the end of the script, with one panel to describe.
- In the Lettering tab, **Draw as placed** and **Letter with model** are at the top of the right side, over the list of lettering, instead of at the bottom.
- A script page can say where it goes with a **Place:** line before its first panel: `Place: first`, `Place: after Page 2`, `Place: replaces Page 3` or `Place: end`. The import picks that spot for you; you can still change it. A Place line naming a page the comic does not have is never quietly made a new page: the import asks you to choose. Each new page can also go first or after any page, not only at the end.
- The Assistant, asked for pages while a comic is open, is told that comic's pages and writes a Place line on each page it writes, so "replace the cover" replaces it instead of adding a page.
- Covers: `Subtitle:` and `Credits:` lines join `Title:`, each with its own look (big title, smaller subtitle, small credits) instead of plain captions. The Assistant writes a cover as one splash panel with only those, and never invents names for the credits.
- The Lettering tab's right side shows two clear choices, **By hand** (Draw as placed: your words exactly, no model) and **With a model** (Letter with model: the model redraws them as comic lettering), each saying what it does. The rarer model jobs are folded under **Other model jobs**.
- Edit: a selection is now filled with a light violet wash, not only outlined, so what Find picked shows as a shape. The wash is left off while an answer is being looked at.
- Edit: **Replace with character** in the Fix panel draws the selected person again as a character from your library, from its reference sheet or display picture. The options are which picture, clothes (the character's or keep what is drawn), extra words, and how many answers. The instruction model is told to keep the person's pose, size, angle and expression.
- Comic: a bin beside **Comic ▾** deletes the open comic (also still in the Comic menu). Every delete confirm now shows its message in a red warning box; Delete comic says how many pages go with it.
- Assistant: an earlier chat can be deleted with the bin beside it. It goes to the comic's trash, and **Comic ▸ Trash** puts it back.
- Repository cleanup (docs/CLEANUP_AUDIT_2026-12-13.md): old 1.x release 1.5.1 and the 2025 tags removed from GitHub; the installer script, its electron-builder setup and the Prettier files removed; dated audits and design notes moved to docs/archive; README lists the five Comic tabs, the Assistant and Comic Edit pages; the wiki's Comic Pages put in tab order, with the Edit tab on its own Comic Edit page; README pictures retaken.
- Comic: **Prompt sent** (Page) and **Lettering prompt sent** (Lettering) can be rewritten. Your words are kept with the page and are what **Generate page** and **Letter with model** send, until **Use the made prompt**. Lettering's fold now shows the lettering prompt only, not the page prompt.
- Lettering: the chosen piece fits the right side without scrolling at 1920×1040 (shorter labels, styles in one row, Pin positions and Copy/Clear smaller, the model placement note folded, Reset beside the Appearance heading).
- Lettering: a piece has **Opacity** (slider) and **Blend** (Multiply, Screen, Overlay, Soft light and more), in the row above the page and at the top of its **Appearance**, which is now always open instead of a fold. The piece is painted whole and then laid on the art, so its fill, outline and words fade or mix as one; the page shows it at once and **Draw as placed** keeps it.
- Assistant: asked for the next page of the open comic, it writes only that page, numbered as it will stand (Page 3 after Page 2). Before, the script importer accepted only scripts starting at Page 1, so a reply with just Page 3 was refused and sent back, and the model then wrote every page again. A script may now start at any page number; a new comic made from one starts at Page 1.
- Import script: with the Comic view open (also from the Assistant's **Review and import**) the pages go into the open comic by default, not a new comic, and each script page shows the name it will get there (a script's "Page 1" put at the end of a five-page comic shows **→ Page 6**). Before, a script's Page 1 looked like it would clash with the comic's own.
- Import script: after **Add to comic** the comic opens on the first page put in. Before, it stayed on the page that was open, so a new two-panel page looked like the old one-panel page. The import's **Add page** button is now **Blank page**: it writes an empty page into the script, and never added anything to the comic.
- Lettering: **Letter with model** opens the page side by side at once, the hand-lettered take on the left and a box on the right saying the model is still lettering; when the run ends the model's take takes its place. Before, the comparison kept the old picture on the right and never showed the model's take (Lettering would not select a take it cannot edit). Takes are labelled **Lettered by hand** and **Model lettered** (was Lettered and Image edit).
- Page: while the page's art is being made, a box over the page says so, with the run's time; it goes when the picture comes or the run fails.
- Assistant: each comic keeps its own chat, saved with the comic, so closing the app or a model server stopping no longer loses it; reopening the comic brings it back and the model is sent it again. **New chat** (or changing the Task) keeps the chat it leaves under **Earlier chats**, where it can be opened again.
- Comic: the right panels were rethought tab by tab (docs/archive/COMIC_PANELS_RETHINK_2026-12-13.md). Page is about the panels: words are no longer written there, only in **Lettering**, which gains **Add words to panel N** under the chosen piece. The comic's look is set only in **Style Lab**; Page shows it as a **Look** line that opens Style Lab, and its section is now **Scene** (scene direction). A page's own style shows only on older pages that have one. Page's **Prompt sent** holds the page prompt only. Lettering's **Draw as placed** and **Letter with model** sit side by side at the foot.
- Wildcard Studio's button is hidden in the Comic view.
- Edit: the answers strip on the page can no longer end up off screen. A selection reaching the page's top and bottom put it above the page, out of view; it now sits inside the page's foot, is kept inside the view, and has a grip to drag it anywhere (double-click the grip to put it back).
- Edit: a layer's opacity slider (and its other controls) can be dragged again; holding one no longer picks the whole layer row up to move it.
- Comic: the Page tab no longer shows the Lettering tab's By hand and With a model cards (a later style for the cards outranked the rule that hides them there).
- Edit: opening the Assistant no longer leaves the kept layers drawn off to one side of the page. The page moved without changing size, and the layer view only followed size changes; it now follows its box as well.
- Edit: **Edge** slider in the row above the page grows or shrinks the selection (up to 60 px each way), as one undo step; Feather, Edge and Strength each say what they do.
- Edit: a tall selection (a whole standing person) is now sent to the model whole. The square cut round it was capped at the page's shorter side, so its top and bottom never reached the model and stayed as they were (in the test, a cap of the old hair and an old shoe).
- Edit: a kept layer can no longer be written over. A new layer's number now skips every layer picture already in the take's folder; after one restart the layer list showed empty and the next kept answer replaced the earlier layer's picture. Character layers are counted when numbering.
- Edit: **Deselect** at the right of the row above the page, and Esc, drop the selection (Ctrl+Shift+A still does).
- Edit: **Answers** is a labelled 1-8 row with a line saying what it does, instead of unexplained dots. While a Fix runs, the page shows a tile for every answer asked for: the one being made spins, the rest wait, and the selection glows; each answer fills its tile as it finishes.
- Edit: **By words** opens a box where you click on the page; type what to find and press Enter.
- Edit: **Panel**, **Object** and **By words** found only a sliver round the click on dark art (the frame search ran on through dark pixels), so Find returned nothing; the frame is now looked for only a frame's thickness inside the gutter.
- Page fixes found by a new set of 55 page tests (rust/core/tests/page_stress.rs):
  - Pages from before pages had ids can be replaced, and a page can go after them; before, the import added a new page at the end instead.
  - Replacing a page that is no longer there is refused, with nothing written.
  - **New page** takes the number after the others (Cover, Page 2, Page 3 gets Page 4, not Page 1).
  - Renumbering can no longer write over a page whose file has the new name.
  - A saved layout named like a preset in another case ("splash") replaces it in the list instead of showing twice.
  - A layout with no panels no longer wipes a page's shots and lettering.
  - Two Place lines on one page, or one under a panel, are refused instead of read as a speech balloon.

- The Comic tabs are now the steps: **Style Lab · Page · Lettering · Edit · Final proof**. **Layout** and **Render** are one **Page** tab with a **Frames / Art** switch, so the art can be made and seen before lettering. The right side has no Page/Panel/Output sub-tabs: in Page it shows the page, the chosen panel's shot and its words, a folded **Prompt sent**, then Generate page and Approve; in Lettering it lists the page's lettering and opens only the piece you choose, with Draw as placed and Letter with model at the foot. Edit's Inspector button is gone. L and R open Page as frames or as art.
- The Comic view has an **Edit** tab after Render, with selection tools over the chosen take: rectangle, ellipse, polygon, lasso, magic wand, similar colour, selection brush and eraser, a **Panel** tool that selects a panel inside its drawn frame, and two **Find** tools that use SAM 3 in ComfyUI: **Object** selects the thing you click, **By words** selects what you name in the **Find** box, each searching the panel you click. Shapes replace, add to, subtract from or intersect the selection (Shift, Alt, Shift+Alt), and the **Select** menu grows, shrinks, borders, feathers, smooths, inverts and shows it as a mask. **Fix** then redraws the selected part with Krea 2 from what you describe (**Refine** below 100% strength keeps more of it). Each answer waits in a results strip, where hovering shows it on the page, until you **Keep** it as a layer. The **Layers** panel shows, hides, fades, reorders and deletes layers, and they are kept with the take. **Model** can be Ideogram 4.6 instead, which redraws round the selection and keeps only what it changed near it. **Make take** saves the page as you see it as a new take, **Edited art N**, which counts as art for lettering and cleaning. Before a run, ComfyUI is asked for the model files, and missing ones are named.
- The Edit tab can paint and mask. **Paint** and **Eraser** work on the layer you click (**New paint layer** gives an empty one), inside the selection if there is one. **+ Mask** gives a layer a mask that hides parts of it without rubbing them out; **Hide selected** and **Show selected** do it for the selection. Layers can be renamed (double-click), locked, duplicated, merged down, dragged into order and given a blend mode (Multiply, Screen, Overlay, Darken, Lighten).
- More selection tools in Edit: **Bezier**, **Magnetic lasso** (the line follows edges between your clicks), **Move selection** (drag to move, drag a corner to scale), **From chosen layer** in the Select menu, **Keep selection** to save one with the take and put it back later, and **Sample** to make the colour tools read only the chosen layer.
- **Fix** in Edit can make up to four **Answers** in one go, each with its own seed, and **Cancel** stops a run. A kept result remembers its prompt and selection, and its **Redo** button makes it again on the page as it is now.
- Edit gives the page more room: the inspector steps aside while Edit is open (the **Inspector** button beside **Fit** brings it back), and **Fix** moved from the row above the page into a panel over **Layers** on the right, with a Strength slider and a ⚙ menu for Guide, Hold and the reference picture. At 1280×800 the page is now 251×377 px instead of 94×142.
- Edit's **Extend** asks for one continuous picture instead of "comic book art": with that wording, every model but Krea 2 filled the new room with other comic panels, people and titles. Detail and Extend were tried with every model family.
- **Regions** in Edit's Fix panel: several areas, each with its own words. Select an area, write what it should become, press **Add area**; repeat; **Fix each** fixes them one after the other with the model picked above and keeps each answer as a layer. The areas are kept selections, so they stay with the take and show in the Select menu too.
- **Redo one panel** in Edit: when the **Panel** tool picks a panel that has shot text on the page, the Fix panel offers **Use panel N's words**, which puts that shot text in the prompt box; **Fix** then draws the panel again from it, with any model in the list.
- Fixes from the full audit of 2026-12-12 (docs/archive/AUDIT_2026-12-12.md):
  - Deleting a snippet or board by dragging it onto Delete now asks first; boards can also be deleted from the board's right-click menu.
  - Backups now include your Generate and Edit workflows and settings and the Assistant's settings and tasks.
  - After restoring a backup, PromptWaffle must reload; the old boards can no longer be saved over the restored ones.
  - Deleting a folder no longer brings back the boards that were in it.
  - Creating a Wildcard Studio profile never replaces another profile of the same name.
  - Only one copy of PromptWaffle can have a library open; a second copy says so and closes.
  - Files are flushed to disk before they replace the old ones, so a power cut cannot leave an empty file.
  - Damaged files are kept as dated text files and never overwritten; a set-aside comic page no longer stays in the "cannot be read" list.
  - Folder names Windows would change (a trailing dot, CON, NUL…) are refused.
  - A folder you name "images" now shows in the library.
  - A board file that cannot be read is kept before it is saved over.
  - Problems that were only written to a log (a failed character delete, unreadable character or profile files, startup problems) are now shown.
  - Old .txt snippets are never converted over a snippet of the same name, and one bad file no longer stops the rest.
  - Reference pictures on a drive that is not plugged in stay on the board.
  - launch.bat rebuilds after the code changes; update.bat says what is missing and why an update stopped.
  - Restore says plainly that it merges, no longer freezes the window, and keeps only the three newest safety copies.
  - A run of arrow-key moves is one save and one undo step.
  - The starter wildcards no longer have two eye-colour lists and two hair lists.
  - Comic Edit: Edit's layer, answer and kept-selection lists are saved safely; a damaged list is no longer overwritten with an empty one.
  - Comic Edit: deleting a layer asks first.
  - Comic Edit: Redo and Again on an answer from one of your own workflows use that workflow again, instead of breaking the Model list.
  - Comic Edit: after a cancelled Fix, Object and By words work again straight away.
  - Comic Edit: Fix each keeps the panel busy until it finishes, can be cancelled between areas, and stops if you open another take.
  - Comic Edit: Cancel also stops a Live stroke that was waiting its turn.
  - Comic Edit: Redo works on kept Live answers, leaves your Fix settings as they were, and shows the layer again if it makes nothing.
  - Comic Edit: Again uses the model the Try was made with.
  - Comic Edit: Merge down no longer merges a hidden layer, and merges the right layers if the list changed meanwhile.
  - Comic Edit: Guide is offered only for models it works with (Krea 2).
  - Comic Edit: your own workflows get the page in the right Load Image when a reference one is numbered first, and each answer gets a new seed even when the seed comes from its own node.
  - Comic Edit: clearer messages and shorter tips.
  - Comic trash: Put back that cannot finish now leaves everything in the trash, so Empty trash can no longer delete half of a page.
  - A comic cannot be put back while another comic has its title.
  - Renaming a page is refused, and nothing changes, if its old file cannot be removed.
  - Style Lab: settings saved as whole numbers (like denoise 1 or CFG 7) now take decimals.
  - New page always goes to the end of the comic.
  - Import images no longer freezes the window while it reads big pictures.
  - Image-folder export replaces the earlier export's pictures, and will not touch a folder that holds other files.
  - Comic ▸ Export draft and Export approved make the same CBZ as Final proof, with book details and right-to-left.
  - Render tab: "Stop using this setup" goes back to the Generate panel's workflow after Style Lab's "Use this setup for the comic".
  - At 1280 wide with the Assistant open, the Comic tabs wrap so Render, Edit and Final proof can be reached.
  - Generate all pages asks with a plain button, not a red one.
  - The trash marks entries that belong to the Original comic.
  - Messages about files another program has open now say so in plain words.
  - Prose and Moss layout each get a short explanation.
  - If PromptWaffle cannot make its library folder, it now says so in a message box instead of closing without a word.
  - One slow or missed answer from ComfyUI no longer stops a run or Generate all pages; the picture still reaches the page.
  - "Free the graphics card" waits only a few seconds for the model server, and Cancel works while a run is still being sent.
  - Generate all pages uses each page as it is when its turn comes, including changes made during the run.
  - The prompt can go to Flux's and SD3's own text nodes, into each of their text boxes, and is never put into the negative prompt by guess.
  - A workflow with paid online partner nodes is refused, naming those nodes.
  - The Assistant's light stays correct for a server on another computer while the panel is open in the Comic view.
  - A ComfyUI or model server that is off or slow now says "nothing answered at that address" or "did not answer in time", not "check your internet connection".
  - The ComfyUI editor inside the app stays on ComfyUI's address.
  - Long Assistant answers are no longer cut off after 10 minutes, and Stop works at once.
  - Ideogram 4.6 lettering and character swap check that ComfyUI has their models (LoRAs too) before running.
  - Big pictures from a ComfyUI on a slow link have minutes to download.
  - An API key is never sent to an address with a user name in it, and one server keeps one key with or without "/v1".
  - A seed above 4294967295 is refused instead of being changed quietly.
  - A lost run is noticed within about 5 seconds.
  - Watching a folder no longer makes the window stutter.
  - The PromptWaffle Prompt node still loads on an older ComfyUI where the Krea 2 guide nodes cannot.
  - Wiki: the ComfyUI page is up to date with a "What your workflow needs" table, and there is a new Assistant page.
  - Comic: Cancel run shows while a page is still being sent to ComfyUI, not only once ComfyUI has started it. ComicWorkspace, one 2,400-line function, is split into ten parts (nothing changes on screen).
  - Edit's "Add my ComfyUI workflow" refuses a workflow with paid partner nodes too, and the Assistant's and Generate's Copy buttons (and the Comic view's) no longer say "copied" when copying failed.
- Fixes from a second look at those fixes, the same day:
  - Comic Edit: leaving the Edit tab during a run no longer leaves Edit stuck until a restart; Fix each puts your own words back, and Redo shows its layer again, also on a take you have left.
  - Comic Edit: Cancel stops only Edit's own run in ComfyUI, never a Generate run or anything else; it is greyed out during Make take.
  - Comic Edit: a damaged layers, answers or kept-selections list is named when the take opens, and a list cut off mid-letter is no longer written over; an empty list file no longer blocks saving.
  - Comic Edit: Again and Redo refuse a workflow taken out of the Model list; merging into a hidden layer is refused; Delete says when the layer was locked meanwhile.
  - Workflow view: a ComfyUI address with :80 or :443 no longer shows a blank editor; ComfyUI's Export downloads work.
  - Paid online nodes are checked before every run, also for Style Lab and Comic Edit workflows; the panel says when ComfyUI could not be asked.
  - Model lists from newer ComfyUI nodes are read, so bundled workflows no longer report their models missing there.
  - SDXL: a style line of its own in the second text box is kept.
  - Generate all pages passes over a page that got a render meanwhile.
  - Character swap: a second press during the model check is ignored, Cancel stops it, and closing the Comic view no longer leaves it on "Checking…".
  - Unload now waits up to a minute.
  - An Assistant address like https://localhost@other.host gets no API key.
  - The "already open" message says to end PromptWaffle in Task Manager if its window can't be seen.
  - While a backup is being restored, a dialog stays in front, and nothing is saved until you press Reload.
  - Cards whose snippet was deleted are removed from their board at start, with a one-time notice, instead of an error on every start.
  - If the build fails, launch.bat offers to start the earlier build. PromptWaffle needs Rust 1.89 or newer; both bat files now suggest rustup update.
  - Saving a board no longer rewrites board files that did not change. A save never leaves a .tmp file behind, and a damaged board file is copied aside once, not on every save.
  - If old safety copies can't be deleted after a restore, a warning now says so.
  - The app's own "Images" picture folder stays hidden from the library whatever its capital letters.
  - Comic: a second Import images waits for the first, and pages added or moved meanwhile keep their place; Style Lab fields such as width and seed no longer take decimals; Export to a folder can no longer leave the old export half deleted, and desktop.ini or Thumbs.db no longer block it; old set-aside page copies are no longer listed as unreadable; Generate all pages names the Style Lab setup when one is in use; file errors say a program has the file open instead of os error 32.
- Style Lab has **Use settings for comic**: the comic's pages render with the Style Lab workflow and all its settings, LoRAs included, while the comic's Look stays as it is. It needs no test image first. The button on a test image is now called **Use this test's setup and prompt**, since it also sets the Look.
- Style Lab's test seed has **After each test**: Fixed, Random, Incremental or Decremental, as in the Generate panel. The seed only moves on when a test is actually sent. Setups saved before this stay Fixed.
- Style Lab's **Add a LoRA** shows every LoRA ComfyUI has as a card with its preview picture, grouped by folder, with a search box; the folder that fits the workflow's model (MOSS Image for a MOSS setup) comes first. A click adds the LoRA, which then shows as its picture, name and folder (the file path on hover) instead of a long file path, with **Move up** and **Remove**. The list loads by itself; before, it was a text box whose suggestions stayed empty until Load options from ComfyUI was pressed.
- Fixes from opening a 2.1.0 library in this build, 2026-12-12:
  - A board with reference pictures keeps the toolbar one row: the pictures sit in the row as small thumbnails (Expand and Remove on hover) instead of 120 px squares under a label that doubled the toolbar's height and, at 1280 wide, put the View button over the picture.
  - Final proof: **Export book** is greyed out while a page has no picture, instead of asking where to save and then refusing. Disabled buttons now look disabled everywhere.
- Edit's Model list takes **your own ComfyUI workflows**: run one in ComfyUI and pick **Add my ComfyUI workflow (last run)…**. Edit finds the picture, mask (Load Image Mask, or the picture's transparency), prompt, seed and denoise itself, so any edit or inpaint setup works, custom nodes included. Rename or take one out beside the list.
- Edit's Model list has **FIBO 2 Edit (fast)** beside Ideogram 4.6 under Instruction edit, when ComfyUI has it: the same kind of written change and Remove, in about 5-10 seconds an answer instead of about 40. Remove uses the instruction model picked last.
- Edit's **Model** list shows every redraw model ComfyUI has, by family (Krea 2, MOSS, Qwen Image 2.1, Flux 3 Klein, Anima, H3 Image, FIBO 2), not only Krea 2; Fix, Detail, Live and Extend use the one picked, each with its family's encoder, VAE and settings. The choice is kept.
- Edit has an **Extend** button: it shows more of the scene in the selected part, usually a panel picked with the Panel tool. What is there is made smaller and Krea 2 draws the room round it, inside the panel's frame. The gear holds which sides get the room and how much (20% to start); the prompt is optional, and naming the place helps. It needs a selection: on a whole page of panels Krea 2 drew a giant face behind the page.
- Edit's **Paint** tool has a **Live** box: each time you let go of a stroke, Krea 2 draws the area round it again from the Fix prompt (plain comic art with none), at the **Strength** beside it (60% to start). The answer waits on the page as a Try; the next stroke's answer replaces it and covers its area too, so rough strokes become drawing as you go. A stroke made while one runs waits its turn.
- Each Edit tool has a key: M rectangle, O ellipse, G polygon, A lasso, C Bezier, N magnetic lasso, T move selection, W magic wand, S similar colour, B selection brush, X selection eraser, D paint, E eraser, F panel, Q object, Y by words. A tool's tip names its key.
- Edit's unkept answers (Tries) are kept with the take, so switching takes, leaving Edit or closing PromptWaffle no longer loses them. Keeping an answer or throwing a Try away deletes its saved pictures.
- Edit has a **Remove** button beside **Detail**: it takes the selected thing out and draws what was behind it, with Ideogram 4.6. The prompt is optional; naming what to take out (like "the rubber duck and its splash") helps. Kept answers are **Remove** layers, in rose.
- The renders strip keeps **Renders**, **Prefer render**, **Compare** and the bin in their own box; only the takes scroll beside them, so a take is never drawn over a button (it was at 1280 wide).
- The pages list has page names on one line (cut with … when long) and its page buttons in one row of small squares. Dragged narrow, it shows the page pictures only.
- Edit has one undo and redo: its own, in the options row. The workspace's pair is hidden there.
- Edit's options row wraps again when there is no room for it, which happened at 1280 wide with the Assistant open and pushed the workspace under the Assistant.
- Edit's layers are one short row each: eye, a colour chip for the kind (Fix violet, Detail teal, paint orange, marks red, other and the take grey), the name, small marks for a mask, a lowered strength or a blend, and the padlock. The chosen layer opens to show its slider, blend and buttons. About three times as many layers show at once.
- Edit's tool box is even squares in five coloured groups: Select (blue), Colour, brush (cyan), Paint (orange), Comic (green), Find (violet). The chosen tool takes its group's colour, and each tool's name is in its tooltip. On short windows the group names hide and the squares get smaller so every tool shows without scrolling.
- The Comic view's panes can be resized: drag the edge between the pages list, the page, the inspector and the Assistant, or between the page and Edit's Fix and Layers column. Double-click an edge for the usual width. The pages list and the inspector shut to a thin strip when dragged narrow; drag the strip to open them. The widths are kept. With the Assistant open, the pages list and inspector now have pixel limits instead of shares of the window (the inspector took 29%, which was 1342 px on a wide screen).
- Edit's options row shows only what the chosen tool uses (Threshold and Sample for the colour tools, Brush for the brushes, Colour for Paint, the Find box for By words, Smooth edges for the shapes), on one line; the five selection modes are small pictures of how the new shape meets the selection. The page grows to 469×703 at 1920×1080 and 304×455 at 1280×800.
- **Tries** in Edit: the answers of one Fix (now up to eight, set with the dots) show as a row of pictures on the page beside the selection, and the chosen one is drawn in place. Keys 1-8 or the mouse wheel step through them, Enter keeps the chosen one as a layer, Esc shows the page again. A white line across the selection wipes between the page (left) and the answer (right). The Try waits at the top of **Layers** with **Keep**, **Again** (more answers to the same prompt) and **×**; earlier Tries fold up under it. The results strip is gone.
- **Detail** in the Comic Edit tab: select a face, hands or any small part and press Detail. It is enlarged four times with an upscale model from ComfyUI's `upscale_models` folder (OmniSR X4 when there is one, else another 4x one; 4x_NMKD-Superscale left light speckles in hair), drawn again by Krea 2 at 25% and put back, for finer lines and sharper eyes in the same drawing. The prompt is optional. Higher strengths were tried and changed the face, so it stays at 25%. Kept as a "Detail" layer; Redo works.
- **Reference** on Ideogram Fix: a picture Ideogram is shown beside the page so what it draws looks like it (a character's reference sheet, a picture file, or a selected part of the page). A kept result keeps its reference (`<layer>-ref.png`), so Redo uses it again. Krea 2 was tested with references too and copies them badly, so it has no Reference.
- **Guide** on Krea 2 Fix: **Depth** or **Lines** keeps the shape of what is there while it is redrawn, through a Krea 2 control file in ComfyUI's loras folder and PromptWaffle's own ComfyUI nodes (**PromptWaffle Krea 2 Guide**, **PromptWaffle Depth**; no other node pack). Fix names what is missing when ComfyUI lacks them. **Hold** (10-150%, next to Guide) sets how hard the guide holds.
- Ctrl+Z and Ctrl+Y in the Edit tab undo and redo selection, painting and mask changes there.
- Style Lab has its own **Workflow** list (Ideogram 4.6, Moss, the Generate panel's workflow, or another one), in place of the two buttons that sent you to the Generate panel, and hides the page list. In the Lettering tab, a chosen piece's font, shape, size and type style can be changed in the row above the page; **More…** opens the rest. **Use Ideogram 4.6 edit** is a button now, not a link.
- Comic view: the five tabs sit in one row at the same place in every tab, with undo, redo and Fit at the right; the page name is no longer repeated above them. The inspector keeps to its column, so the Assistant no longer covers **Generate page** or **Approve page**. A panel's lettering list says that its words are placed on the art in the Lettering tab.
- The Assistant is set up in **Settings**: it looks at LM Studio and Ollama on this computer and at servers you add by name, lists each server's models, and **Use** picks one. LM Studio models show whether they call tools, see pictures, how much they hold and whether they are loaded. The panel's gear now opens Settings, and thinking, temperature, the API key, unloading and the tasks folder moved there with it.
- The Comic workspace has a **Style Lab** with test-image history per comic, a dedicated **Lettering** tab, and a resizable **Assistant** dock that stays open as you switch tabs. Style Lab can edit ComfyUI test workflows, including LoRAs and sampler settings, save the setup with each image, and apply it to future page renders.

## [2.1.0] - 2026-12-11

The first version with the Comic view, the Assistant and Settings. 2.0.0 was the Rust rewrite as it stood on 4 December; it was run from source and never published as a release.

### Added

- **Settings.** One dialog, from the app menu (⋯ ▸ Settings…), gathers what was spread over the panels and menus: the ComfyUI address and the Assistant's switch, model server, model and "unload when Generate is pressed", each with its status light; the data folder with **Open folder**; Back up, Restore and Verify; the version and a link to the releases page; both tours and the keyboard shortcuts. The panels keep their own controls, and both change the same settings.
- One new setting there: **A new comic starts on** picks the page format of a new comic's first page.
- **Status lights.** The Generate and Assistant buttons carry a small light: green when ComfyUI or the model server answers, red when nothing does, checked every ten seconds. The Generate panel, the Assistant panel and the Workflow bar say the same in words. The Assistant has no light while it is off, and a model server on another machine is only asked while the Assistant panel is open.
- Generate notices a lost run. If ComfyUI is restarted or its queue is cleared while a picture is being made, the status line says so instead of counting seconds until Cancel.
- Comic **book language**: **Language** in the Final proof book details (a tag such as `en`, `ja` or `pt-BR`; empty means English) is written into the EPUB, the PDF and the CBZ's `ComicInfo.xml`. The EPUB used to say English whatever the book was.
- Comic **chapters in PDF**: an exported PDF has a bookmark for each chapter and opens with the bookmarks showing.
- **Backups keep imported comic pictures**: a page brought in with Import images is restored with its picture. Pictures ComfyUI generated are still left out, as before.
- Comic **tour**: the first time the Comic view is shown, a nine-step tour points at the Comic menu, the pages list, the layout, the inspector, the three steps (art, lettering, approve), the renders strip and Final proof. **Comic ▸ Take the tour** shows it again, and so does **Restart tour** (Ctrl+Shift+T) while the Comic view is open.
- Comic **chapters**: a page can start a chapter. Type the title in **Chapter starts here** on the Page card, or put `Chapter: title` just before a `Page` line in a script. The pages list and the Final proof view show the title above that page, an exported script keeps it, and an EPUB's contents list groups the pages under their chapters.
- Comic **keyboard shortcuts**: Page Up / Page Down turn the page, Alt with them moves it, Ctrl+Shift+N and Ctrl+D make and duplicate a page, L / R / P show the layout, render and final proof, Delete removes the selected panel, Ctrl+Enter generates and Ctrl+Shift+Enter approves. They are listed in the Keyboard Shortcuts dialog.
- Comic **Trash**: a deleted page (with its renders), render, saved layout or whole comic now goes to a trash instead of being removed. **Comic ▸ Trash…** lists them newest first with **Put back**, and **Empty trash…** removes them for good. Backups leave the trash out.
- Comic pages can be **read right to left**: a switch under **Page layout** numbers each tier's panels from the right, as in manga. The script, the prompts and the lettering order follow; the boxes and their text stay where they are. **New page** keeps the choice, and a script sets it with `Reading: right to left`.
- Comic menu **Generate all pages…**: makes art for every page that has no render yet, one page after another, after a confirmation that says how many runs it is. The page rail shows which page it is on, with **Stop**. It stops at the first run that fails and names the page.
- Comic **page formats**: Comic page (1024 × 1536), Strip (1536 × 512), Tall scroll (768 × 2304), Square and Landscape page, chosen under **Page layout**. A strip starts with panels in a row and a tall scroll with a stack; **New page** keeps the shape; a script sets it with a `Format:` line. Page art is generated at the page's own size when the workflow has a size to set.
- Two art workflows come with the app: **Use Ideogram 4.6** and **Use Moss**, in the Generate panel and on a comic page that has no picture yet. One click makes it the workflow to generate with; ComfyUI is checked for the models, and a missing one is named.
- Comic: **Duplicate page** in the Pages row copies a page's layout, shots, lettering and cast, without its renders, and places the copy after it.
- Comic: **Import script** adds library characters named on a page to that page's cast.
- Comic: **Art only** beside **Generate page** turns both lettering switches off at once, and a page **Negative prompt** shows when the workflow has a separate negative input.
- Comic: **Replace characters with Ideogram** redraws chosen panels of a render with one or two other characters, using their reference sheets. Early: results vary by page.
- Generate: width and height for the next board render, with seven aspect ratios at 1 to 6 megapixels.
- Character Builder: a character can belong to one comic or stay shared, and its two pictures are named **Display image** and **Reference sheet**.
- `workflows/comic`: three ComfyUI workflows for comic pages (Moss, Ideogram 4.6 text to image, Ideogram 4.6 edit) to load in ComfyUI.
- Comic **Final proof** view: every page at once to reorder, note and approve, book details (title, author, series, issue, summary, reading direction), and export as EPUB, CBZ with ComicInfo.xml, PDF or a folder of numbered pictures.
- Quieter, prompt-first layout: one-row toolbar, prompt docked under the board.
- Cards snap into chains; a chain is one phrase in the prompt and moves as one.
- **Merge** on the joint between two snapped cards makes them one card and one new snippet in **Merged Snippets**.
- ComfyUI: the PromptWaffle Prompt node, the Generate panel and the Workflow view.
- **Assistant** panel: turn on **LLM assist**, point it at a local model server (Ollama, LM Studio, llama.cpp) and describe a comic; the script it writes is checked by the importer and becomes a comic only when you create it. Tick library characters under **Cast** and the script uses their names and they join the pages that name them; **Look** keeps the style of a comic you already have. **Review and import** shows the pages before the comic is made, and in the Comic view **Revise the open page** rewrites that page's shots and lettering in place, with Undo. The answer appears as it is written, **Stop** ends the model's work, and **Let the model think first** is off unless you want a reasoning model to take its time. Other tasks work on the board's prompt (**Improve the prompt**, **Shorten the prompt**, **Tags to sentences**): the answer is added as a card, or, from the Assistant button on a card, replaces that card's text with Undo. Tasks are text files you can edit or add to (**Open tasks folder**). The settings hold a **Temperature**, remember each server that answered, and can keep an **API key** for a server that asks for one: it is stored in the system's credential store, not in the data folder, and sent only over https or to this computer. **Unload the model when I press Generate** frees the graphics card for ComfyUI (LM Studio and Ollama). In the Comic view, **Check the page's render** sends the render and its script to a vision model and lists what does not match. Off by default.
- **Comic** view, first part: a page of panels to move, resize, split, add and remove, with snapping to the margin, other panels and the gutter; six starting layouts, and your own saved by name.
- **Comic** view, second part: several pages, a comic style written once for all of them, a text for each panel, and the page's prompt put together from those with **Copy**.
- **Comic** view, third part: characters from your library, a note for each character on the page, and a relationship line. The page prompt includes them between the comic style and the panel layout.
- **Comic** view, fourth part: per-panel speech balloons, captions, and sound effects. Separate Text and SFX switches control what goes in the art pass. The lettering edit prompt carries the rest.
- **Comic** view, fifth part: export Moss layout JSON with panel boxes and enabled lettering. Generate sends the selected comic output to the configured ComfyUI workflow.
- The Comic view shows finished images beside the selected panel's editor. Each page keeps its renders for comparison, and the inspector shows when the current prompt has changed since the displayed render.
- Page Layout comes first in the Comic inspector. The top bar shows the active workflow and next seed. Each saved render shows the seed it used.
- Comic art generation respects separate Text and SFX switches. A saved art render can go to a separate lettering workflow with its original image and the deferred lettering. The result is kept as a new render.
- Apply lettering draws separate speech and thought bubbles, captions and sound effects onto a selected Comic render. The live proof lets you drag or nudge lettering and tail tips over the artwork. Speaker names preserve sides across exchanges, and single-word sound effects stay on one line.
- Each lettering item has its own shape, dimensions, typography and colors. Proof has separate handles for the tail attachment and tip, with straight, curved, dotted and hidden tails.
- Click lettering in Proof to reveal its inspector row, pin a panel's lettering positions, and add configurable text outlines.
- Create and switch between comic projects, choose a preferred render per page, and export pages in order as a CBZ.
- Import a plain-text comic script with a preview of page layouts and lettering. Save named lettering styles for a comic and apply them to matching rows.
- Approve a specific page render and export an approved issue as a CBZ once every page has been reviewed. Draft export remains available during production.
- Comic view: the page takes the free width of the window, the inspector is a narrow column on the right, and the panel tools sit over the canvas in Layout view.
- Comic view: a **Comic** menu (new, import script, rename, export, delete) and a fixed bar of three steps, Art, Lettering and Review, whose buttons stay in place and say why when they cannot run.
- Comic view: panels show their shot and lettering count in Layout, a panel can be picked by clicking it on the render, and lettering rows are more compact.
- Comic view: renders are named by kind, two can be compared side by side (art left, lettered right), a render can be deleted, and a page with no render shows how to get one.
- Comic view: script import reads looser scripts (PAGE ONE, a shot on the line under its Panel heading, wrapped lines) and previews as you type; the workflow and seed row folds under step 1; an edited layout is named Custom.
- A `promptwaffle-comic-script` skill in `skills/` teaches an LLM to write scripts the importer accepts.
- Comic view: pages can be moved earlier or later, and changes to the open page can be undone and redone (Ctrl+Z, Ctrl+Y).
- Comic view: **Import images** in the Comic menu adds finished pictures as pages of the open comic.
- Comic lettering has two paths: **By hand** (Place, Draw as placed) and **With a model** (Letter with model redraws placed lettering as comic lettering). **Use Ideogram 4.6 edit** sets a bundled local edit workflow in one click.
- Comic lettering on the page: drag Speech, Thought, Narration or SFX onto the art, type in place, resize with grips, double-click to reword, Delete to remove. Placed lettering can cross panel borders.
- Comic lettering: choose a font per piece, turn sound effects and narration with a rotate grip, and a Shout tool for burst balloons.
- Comic lettering: an "On this page" list in the Panel tab shows every piece; click a row to choose it on the picture, or delete it there.
- Comic lettering: the top-bar "Proof" and step 2 "Place" buttons are both named "Place lettering".
- Comic lettering: Comic Neue and Bangers are bundled with the app (SIL Open Font License) and lead the Font list. Lettering left on Auto now uses them (Bangers for sound effects) in place of Inter.
- Fixed: dragging a tail tip could be cancelled part-way.
- Fixed: in a narrow window the lettering tool strip covered the corner of the picture; Proof pressed during a comparison showed no tools.
- Comic lettering: scroll the mouse wheel over a piece of lettering in **Place** to resize it.
- Fixed: imported pages can be lettered, and Apply lettering no longer fails on large pictures.
- Backups leave out comic page images (`comics/renders`) and are written straight to disk, so a library with many renders still backs up quickly.
- Select comic panels with numbered buttons linked to the layout, copy or clear writing fields, and delete the current page from the Pages list.
- One-panel Moss splashes use the single-image canvas. Proof can aim tails with a click, and art with unwanted lettering can be sent to an image-edit workflow for cleanup.
- Each comic page can set its own scene direction and cast. A page can inherit the shared visual style or save a visual-style override.
- Open Character Builder from a comic’s cast picker and save a new character directly to that page.
- Starter library for a new install: 31 example snippets in six folders, four example boards, four characters with portraits and fuller wildcard lists (replaces the three Start Here snippets). Existing libraries are not touched; **Add example library** in the app menu adds the examples to one, leaving every file already there as it is.
- A character's card on the board shows the character's first picture at its left edge.
- The app's icon is the logo: in the exe, on shortcuts to it, on the taskbar and in the title bar (a build from source had the system's plain icon).
- Generate panel: generated pictures are shown whole (they were cropped to a square), with **Reference**, **Character**, **Snippet** and **Copy** under each.
- Generate panel: the seed is shown and can be typed, with **Random**, **Hold**, **Forward** and **Back** for what it does after each run (replaces the "New seed each run" checkbox). Each picture shows its seed, which one click reuses, and has **Remove**.
- Generate panel: **Use the open workflow** loads the workflow open in the Workflow view, so it no longer has to be run once in ComfyUI first.
- **Save a copy** of a board (its row in the library, or the board's right-click menu), and a **Saved** mark beside the board picker.
- Rename for folders and boards; **Move to folder…** for snippets; card **Duplicate**.
- User guide in the GitHub wiki (source in `docs/wiki/`).
- The first-run tour covers the whole window in 13 steps (was 5), each pointing at the control it describes.

### Fixed

- Comic Edit: a Fix or Refine no longer leaves a seam round the selection. The change now fades out over a soft edge that grows with the selection (12% of its size, 6 to 48 px), used both for what the model is told to change and for pasting the answer back.
- Comic Edit: an answer shown on the page but not kept was sent to the next Fix as part of the page, so a second Fix changed the answer instead of the page. Fix, Object and the colour tools now see only the take and its layers. A layer's opacity slider now shows the change while it is dragged, not only when it is let go.

- A damaged `boards/app-state.json` or `boards/boards.json` is no longer fatal or silent. It used to stop every board, setting and tour flag from being saved, with no word why. At start the file is now renamed `…damaged.json`, the app carries on as it does without it (boards from their own files, default settings), and a notice that stays on screen says so.
- Comic: a page or layout file that cannot be read is named under the page count instead of the page just not being there, and a new page, a copy or an import can no longer take its file. Saving a page over such a file keeps the old one as `<name>.damaged.json`.
- The toolbar is one row again in a window 1500 wide or more. Assistant sat under Generate at every width, and the row had outgrown the widths at which its labels shorten. The labels now follow the room the toolbar has, so they also fit with the library widened, and the Comic and Workflow views keep their labels in a narrower window.
- Security: the JSON library (`serde_json`) is updated past three advisories under which a deliberately malformed file could crash the app.
- Assistant: when no model server answers, the message says so in plain words instead of showing the Windows error number.
- Comic: Escape closes the **Comic ▾** menu and its New / Rename box, and the arrow keys move through the menu.
- Escape steps back out of Compare, Place lettering and Final proof, and hides the Generate or Assistant panel. While you type in a text box it does neither, unless the box is inside that panel.
- The installer no longer ships the builder's own `boards/app-state.json` in the starter library. With it, a new install was marked as having seen the first-run tour, so new users never did.
- Removing a reference image from a board only deletes a file inside the library. A board restored from someone else's backup could name a file anywhere on the disk.
- When ComfyUI or the model server is not running, the message says nothing is answering at that address and to check the program is running, instead of "check your internet connection".
- In the Workflow view, the Import script, Trash and Assistant dialogs no longer open behind the ComfyUI editor.
- Comic: a `comic.json` that cannot be read is kept as `comic.damaged.json` instead of being overwritten with an empty comic.
- Comic: the page count no longer reads 0/0 while a new comic's first page is on screen.
- A new snippet's card and a character added from Character Builder landed on top of cards already on the board; they now take the first free spot, as a click in the library does.
- Boards with the same name shared cards; duplicate board and folder names are now refused.
- Deleted or renamed starter snippets came back on the next start.
- The snippet menu stayed open under Edit, Duplicate and Delete and took the keys typed into the dialog.
- An edited snippet kept its old text on the board until restart.
- A tag typed twice in different case was saved twice.

### Changed

- Comic: a page with nothing written on it shows where to start ("Click a panel and say what it shows", or Import script).
- Comic: **Generate page** on a page where no panel is described asks first, since the picture would be the model's guess.
- Comic: duplicating a copy numbers it ("Page 1 copy 2", "Page 1 copy 3") instead of naming it "Page 1 copy copy".
- Generate: with no workflow chosen, the message points to the workflows that come with PromptWaffle.
- Comic: the **Page** tab is no longer one long list. It shows the page's name and four closed sections (**Layout and format**, **Look**, **Cast**, **Chapter**), each with its current value beside its name. Every control is still there, inside one of them.
- Comic: step 1 shows the workflow and how many panels are described beside **Generate page**. Prose / Moss layout, the negative prompt, the seed and the **Draw in the art** ticks are together under **Prompt and run**. The **Art only** button is gone: unticking Text and SFX does the same.
- Comic: **Moss layout** sent to a workflow that loads no Moss model is stopped once with the reason (another model would draw the layout's text as a picture); pressing Generate again sends it anyway. A model counts as Moss when a model file in the workflow has "moss" in its name.
- Comic: when a workflow has no image size PromptWaffle can set, a notice says the page size was not applied, instead of the picture silently coming out in another shape.
- Comic wording: the lettering tool and list say **Caption** (as the Panel tab and scripts do) where they said Narration; "take" is now "render" throughout; characters whose comic was deleted are listed under **From a deleted comic**.
- Seed choices read **Random**, **Fixed**, **Incremental** and **Decremental** in both the Generate panel and the Comic view.
- Comic: deleting a page says it cannot be undone, and deleting a saved layout asks first.
- License is now MIT (was AGPL-3.0). A `LICENSE` file is in the repository.

### Removed

- **The updater.** PromptWaffle no longer looks for a new version, downloads one or runs an installer: no check at start, no **Check for updates**, no Ctrl+Shift+U, no update boxes. An app that fetches and runs an installer by itself is a way in for anyone who can tamper with a release, so getting a new version is now something you do yourself. **⋯ ▸ What's new** and **Settings ▸ Releases page** open the releases page in your browser; from source, `update.bat` gets the newest code. The release has no `latest.yml` either, so a 1.x install will not offer or install 2.x by itself. The app now contacts nothing but your own ComfyUI and the model server you point the Assistant at.
- The **Support on Ko-fi** item in the app menu.
- The Active character panel in the toolbar: a character's card now carries its picture.
- **Send to ComfyUI** (the text-file method). Use the node or the Generate panel.
- **Image metadata panel** (View menu). The Generate panel shows the real seed and ComfyUI holds the other settings. `boards/metadata.json` in the data folder is left as it is.

## [2.0.0] - 2026-12-04

### Changed

- **Rust rewrite**: PromptWaffle is now a native Rust app (Dioxus, WebView2) instead of Electron. Same features, layout and styles; the installer is about 4 MB.
- **Same data and installer family**: it uses the same data folder (`%APPDATA%\promptwaffle\data\prompt-waffle`) and the same NSIS installer (appId `com.promptwaffle.app`), so 1.x installs update into 2.0.0 in place. Image metadata saved by 1.x is imported once.
- **Loading screen removed**: its progress bar was a timer; the window now opens at once.
- **Ctrl+Shift+T** clears the tutorial flag for the next start; **Ctrl+Shift+U** runs the same check as Check for Updates.

### Fixed

- Wildcard Studio never saw the `wildcards/` or `profiles/` folders.
- Reference images, the image viewer, the sidebar image preview and the floating viewer window never showed images.
- Export to Markdown always failed; folder delete and folder drag-and-drop always failed; snippet Duplicate only said "coming soon".
- The board's Active Character panel never showed.
- Snippets and characters created in a session were edited or deleted at the wrong path until a restart.
- Card colours, compiled colours, board background and sidebar state were often not saved.
- Toasts rendered their text as HTML, and the Character Builder library rendered markup in character names.
- Check for Updates said "You are running the latest version!" whatever it found, even with a newer release; the update boxes had no icons and their close buttons did nothing.
- The full list, with how each was found, is in `docs/RUST_PORT_LOG.md` ("Electron bugs the Rust app does not copy").

### Removed

- The Electron app, its scripts and dependencies. The last commit with them is tagged `v1-electron-final`.
- macOS and Linux packages (not built for 2.0.0).

## [1.5.2] - 2025-12-29

### Fixed

- **Character Update Duplicates**: Fixed issue where updating a character in the character builder would create duplicate snippet cards instead of updating the existing one
- **Path Matching**: Improved path normalization to handle both forward and backslashes for better cross-platform compatibility when updating character snippets
- **Board Select Dropdown**: Fixed dropdown to properly show and load all available boards (previously appeared empty)
- **Live Preview Expand**: Fixed expand button functionality for live preview images (controls overlay now visible on hover)
- **Export Markdown Dialog**: Added save dialog to choose export location for markdown files (previously saved to default folder)

### Changed

- **Board Name Display**: Board name now displays on the canvas in the top-left corner for better visual identification
- **Reference Image Persistence**: Reference images now persist with their boards across program restarts (stored in app directory)
- **Card Resizing Performance**: Optimized card resizing with requestAnimationFrame, GPU acceleration hints, and CSS transitions disabled during resize
- **Optimal Card Sizing**: New cards now open at optimal size based on content length for better readability
- **Character Update Synchronization**: Character updates now immediately reflect on the board without requiring a reload (cache updates and forced re-render)

### Technical

- **Path Normalization**: Added `normalizePath` utility function for consistent path comparison across platforms
- **Sidebar Tree Updates**: Improved logic to update existing sidebar entries instead of creating duplicates
- **AppState Cache**: Enhanced immediate cache updates for character snippets to ensure real-time board updates

## [1.5.1] - 2025-12-23

### Fixed

- **Build Configuration**: Removed non-existent `launcher.js` reference from build files
- **Security**: Removed debug comments that disabled security validation in IPC handlers
- **Version Display**: Updated version displays in README and UI to match current version (1.5.1)
- **Feature Implementation**: Implemented board modal in folder functionality (previously TODO)

### Changed

- **Dependencies**: Downgraded Electron from 37.4.0 to 33.2.1 for better stability
- **Project Cleanup**: Removed experimental ComfyUI extension and browser version
- **Repository**: Updated .gitignore to reflect removed projects

## [1.4.2]

### Security & Optimization

- **Critical Security Fixes**: Implemented comprehensive input validation and path sanitization across all file system operations to prevent directory traversal and other vulnerabilities.
- **Launch Stability**: Resolved startup issues related to environment variables and initialization timing.
- **Performance Improvements**: Refactored application initialization for faster and more reliable startup.
- **Code Cleanup**: Removed debug code and optimized IPC handlers for better security and performance.
- **Dependency Updates**: Updated core dependencies for improved stability and security.

## [1.4.0]

### New Features

- **Character Builder**: Comprehensive character creation and management system
  - Character profile creation with customizable attributes (name, gender, age, hair, eyes, clothing, style, personality, genitals, tags)
  - Reference image upload and management with automatic resizing and optimization
  - Character library with visual thumbnails and organized display
  - Automatic AI-ready prompt generation from character data
  - Character duplication with intelligent naming conventions (e.g., Character_01, Character_02)
  - Image management with upload, update, and removal capabilities
  - Export options including clipboard copy and Markdown export
  - Sidebar integration as special character snippets with unique styling
  - Drag-and-drop support for adding characters to boards
  - Styled confirmation modals for all delete operations

### Improvements

- **Unified Confirmation System**: Replaced all browser confirm() dialogs with styled, centered modals
- **Enhanced User Experience**: No more typing "delete" - simple click-to-confirm interface
- **Consistent Styling**: All confirmation dialogs now match the application's design language
- **Better Image Handling**: Improved character image switching and display
- **Character Management**: Enhanced character library with better organization and visual feedback

### Bug Fixes

- Fixed character image switching to properly clear and display correct images
- Resolved duplicate character creation issues
- Fixed character deletion to properly remove from all locations (file system, AppState, sidebar)
- Improved character duplication to create independent image copies
- Enhanced character validation to prevent empty character creation

### Technical

- **Global Confirmation Modal**: Reusable confirmation system for consistent user experience
- **Character Data Format**: Standardized character storage with snippet compatibility
- **Image Management**: Enhanced image handling with proper file system operations
- **State Management**: Improved AppState synchronization for character operations

## [1.3.1] - 2024-12-30

### Changed

- **Layout Optimization**: Significantly improved space efficiency throughout the application
  - Reduced header padding and margins for better space utilization
  - Tightened section spacing and control element sizing
  - Optimized button heights and padding for more compact layout
  - Reduced container heights and padding across all sections
  - Improved grid spacing and card element sizing
  - Enhanced overall information density by 15-20%

### Fixed

- **Space Efficiency**: Eliminated unnecessary scrolling by optimizing vertical spacing
- **UI Density**: Better utilization of available screen real estate
- **Layout Consistency**: Standardized spacing and sizing across all components

## [1.3.0] - 2024-12-30

### Added

- **Wildcard Studio**: Revolutionary dynamic prompt building system
  - Profile-based prompt templates with customizable positive prompts
  - Folder-based wildcard system with .txt files for easy customization
  - Dice button interface for randomizing wildcard selections
  - Section-based prompt organization (Top, Middle, Bottom)
  - Real-time prompt assembly with automatic deduplication
  - Profile creation tool integrated into the interface
  - Auto-refresh system that detects new wildcard files and folders
  - Seamless integration with existing snippet system

### Changed

- **Loading Screen**: Updated with new waffle-themed loading image
- **Tutorial System**: Enhanced with Wildcard Studio introduction and improved explanations
- **UI Improvements**: Better alignment and spacing throughout the application
- **Metadata Panel**: Repositioned collapse button for better accessibility

### Fixed

- Fixed alignment issues in Wildcard Studio modal
- Improved input field overflow handling in save options
- Enhanced wildcard category layout and spacing
- Fixed horizontal line artifacts in profile creation form
- Improved section selector styling and positioning

### Technical

- **File Structure**: New `wildcards/` and `profiles/` folders for user customization
- **Profile System**: JSON and TXT file support for profile definitions
- **Wildcard System**: Category-based organization with individual .txt files
- **Auto-Detection**: Real-time scanning for new wildcard categories and files

## [1.2.5] - 2024-12-23

### Added

- **Auto-Updater Test Release**: Testing the complete auto-updater workflow
  - Repository name updated from PromptWaffel to PromptWaffle
  - Auto-updater system fully integrated and tested
  - GitHub Actions workflow configured for automated releases
  - Seamless update experience for users

### Changed

- **Repository Migration**: Successfully migrated to new repository name
- **Auto-Updater Integration**: Complete electron-updater implementation
- **Release Process**: Automated release workflow with GitHub Actions

## [1.2.2] - 2024-12-18

### Added

- **Version Checking System**: Automatic update notifications with GitHub integration
  - Automatic startup checks for new versions (once per day)
  - Beautiful update modal with changelog display
  - Manual update checking via sidebar button or keyboard shortcut (Ctrl+Shift+U)
  - Reminder system to postpone update notifications (7-day delay)
  - Direct download links to GitHub releases
  - Loading states and error handling for update checks

### Changed

- **Version Management**: Centralized version tracking and update notifications
- **Security Enhancements**: Proper Content Security Policy compliance for external API calls
- **Electron Integration**: Moved GitHub API calls to main process for better security

### Fixed

- Fixed Content Security Policy blocking external API calls for version checking
- Improved error handling for network requests with proper timeouts
- Enhanced security with proper IPC communication between renderer and main process

## [1.2.1-beta] - 2024-12-15

### Added

- **Board Context Menu**: Right-click on the board area to access quick actions
  - Create New Snippet: Opens snippet creation modal and automatically adds the snippet to the current board
  - Create from Clipboard: Creates a snippet from clipboard content and adds it to the board
  - Create New Board: Opens board creation modal
  - Add Reference Image: Opens image upload dialog
- **Automatic Board Integration**: Newly created snippets from context menu are automatically added to the current board

### Fixed

- Fixed snippet background color chooser opening board color picker instead
- Fixed board background color picker not setting colors properly
- Fixed right-click "delete snippet" in sidebar not working
- Fixed board context menu not appearing when right-clicking on board area

## [1.2.0-beta] - 2024-12-15

### Added

- **Live Image Preview System**: Monitor a folder and automatically display the newest image as a live thumbnail with "LIVE" badge
- **Enhanced Image Management**: Expand and remove buttons on image thumbnails for better control
- **Floating Image Viewer**: Resizable floating window for viewing live preview images (removed in favor of modal)
- **Improved Image Handling**: Better path handling and error management for image loading

### Changed

- **Sidebar Active Board Highlighting**: Clear visual indication of the currently active board
- **Folder Sorting and Management**: Improved folder collapse/expand functionality with bulk operations
- **Deletion Safety**: Protected default boards from accidental deletion
- **Confirmation Modals**: Added confirmation dialogs for destructive actions like clearing boards
- **UI Polish**: Removed debug borders and improved overall visual consistency

### Fixed

- Fixed duplicate live preview thumbnails when switching boards
- Resolved image path issues with proper IPC handling
- Fixed flickering issues with live preview updates
- Corrected image expand functionality to show current images instead of previous ones
- Fixed thumbnail persistence across application restarts
- Fixed drag and drop functionality for snippets between folders
- Fixed folder tree closing during drag operations

## [1.1.0-beta.1] - 2024-12-01

### Added

- **Image Management System**: Add reference images to boards with thumbnail generation and full-size viewing
- **Advanced Folder Organization**: Better nested folder structure with improved drag-and-drop functionality
- **Card Locking System**: Lock cards in position to prevent accidental movement during board composition
- **Color Toggle in Compiled Output**: Option to show/hide color coding in the final compiled prompt
- **Bulk Operations**: Collapse all folders and clear board functionality for better workspace management

### Changed

- **Performance Optimization**: Faster loading times and smoother drag-and-drop interactions
- **UI Enhancements**: Improved visual feedback and toast notifications
- **Search Functionality**: Enhanced tag-based search with better filtering options
- **Keyboard Shortcuts**: Additional shortcuts for improved workflow efficiency

### Fixed

- Fixed card resizing issues on different screen resolutions
- Resolved folder nesting depth limitations
- Fixed clipboard import functionality
- Corrected auto-save timing issues

## [1.1.0-beta] - 2024-11-15

### Added

- **Visual Board System**: Drag-and-drop interface for composing prompts
- **Color Coding**: Assign colors to cards for visual organization
- **Resizable Cards**: Adjust card sizes to fit workspace layout
- **Real-time Preview**: See compiled prompt update as you modify the board

### Changed

- **Enhanced Snippet Management**: Better organization with hierarchical folders
- **Improved Tag System**: More intuitive tagging and filtering
- **Better File Management**: Enhanced drag-and-drop organization

## [1.0.0-beta] - 2024-10-01

### Added

- **Snippet Management**: Create and edit reusable prompt components
- **Tag System**: Categorize snippets with tags for easy discovery
- **Search Functionality**: Find snippets quickly using tag-based search
- **Duplicate & Split**: Clone existing snippets or split selected text
- **Import from Clipboard**: Create snippets directly from clipboard content
- **Compiled Prompt Generation**: Automatically combine board elements
- **Local Storage**: All data stored locally for privacy
- **Cross-platform Support**: Works on Windows, macOS, and Linux

---

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
