# Comic Pages

The **Comic** view, between Prompts and Workflow in the toolbar, puts the page in the centre and its controls on the right. The tabs over the page are the steps: **Style Lab**, **Page**, **Lettering**, **Edit** and **Final proof**. In **Page**, **Frames** shows the panels to place and **Art** shows the latest image, so you can see the art before lettering. You can edit a panel while the finished image stays visible.

## The page

The page is 1024 × 1536, a 2:3 sheet. Each panel shows its number in reading order: tier by tier from the top, left to right inside a tier. The numbers follow the panels as you move them.

- Drag a panel to move it.
- Click a panel, then drag one of its eight handles to resize it.
- Edges snap to the page margin, to other panels' edges and to one gutter away from them. Hold **Alt** to place a panel freely.

## Chapters

A page can start a chapter. Select the page and type the title in **Chapter starts here**, under the page name on the **Page** tab. The title then heads that page in the pages list and on its card in the Final proof view. Clear the field to end the chapter there. The title belongs to the page: move the page and the chapter moves with it. **Duplicate page** and **New page** do not copy it.

In a script, put `Chapter: title` on its own line just before the `Page` line it starts on. An exported script writes the same line.

In an exported EPUB the contents list groups the pages under their chapters; pages before the first chapter come under **Opening**. A book with no chapters lists its pages as before. An exported PDF has a bookmark for each chapter, with **Opening** in the same way. CBZ and the image folder do not carry chapters.

## Trash

Deleting a page, a render, a saved layout or a whole comic moves it to a trash; nothing is removed yet. **Comic ▸ Trash…** lists what is there, newest first. **Put back** returns a thing to where it was: a page comes back with its renders and its place in the order. If something else has taken its name since, rename that first. A render can only go back to a page that exists, so put the page back before its render.

**Empty trash…** asks once more, then removes everything in the list for good. The trash is the folder `comics/trash` in the library (and in each comic's own folder for its pages and renders); it takes disk space until it is emptied, and backups leave it out. In a comic other than the Original comic, the list also holds the Original comic's deleted pages and renders, marked "Original comic".

## Reading direction

**Read right to left**, under **Page ▸ Layout and format**, numbers the panels of each tier from the right, as in manga. Tiers still run top to bottom. Panel numbers, the exported script, the art prompt and the lettering order all follow. Nothing moves on the page: each box keeps its place and its text, so tick it before writing the shots, or check the numbers after. **New page** and **Duplicate page** keep the choice, and so does a change of layout or format.

In a script, `Reading: right to left` before Page 1 sets it for every page, so Panel 1 is the top-right panel. This is the order of panels on a page; **Pages turn right to left** in the Final proof view is the separate setting for which way an exported book turns.

## Generate all pages

**Comic ▸ Generate all pages…** makes art for every page that has no render yet, in page order, one run at a time. It uses the Art mode chosen on screen (Prose or Moss layout) and the loaded workflow, and asks first, saying how many runs that is. Pages that already have a render are left alone; make another take of those with **Generate page**. A page that cannot be sent (no shot text, or a layout Moss refuses) is named and left out.

While it runs, the page rail shows "Generating page 2 of 5" with **Stop**. Stop drops the page being made and sends no more. If a run fails, it stops there and says which page.

## Page format

The first list under **Page ▸ Layout and format** is the page's shape: **Comic page** (1024 × 1536), **Strip** (1536 × 512), **Tall scroll** (768 × 2304, for vertical-scroll comics), **Square** (1024 × 1024) or **Landscape page** (1536 × 1024). Shots, lettering and cast stay. Between page, square and landscape the panels stretch with the page. A strip and a tall scroll have their own starting layouts (panels in a row, panels stacked), so moving to or from one takes the layout with the same number of panels. **New page** and **Duplicate page** keep the shape, so set it on the first page.

**Generate page** makes the art at the page's size when the workflow has a size it can set; the two workflows that come with PromptWaffle do. In a script, a `Format:` line before Page 1 (`page`, `strip`, `tall scroll` or `webtoon`, `square`, `landscape`) sets the shape for every page.

## Panel tools

Start in the **Page** tab with **Frames** chosen, and open **Layout and format** on the right. The page takes the middle of the window; the panel tools sit in a bar over it while Frames is showing.

- **Add panel** puts a new panel in the middle of the page.
- **Split left/right** and **Split top/bottom** turn the selected panel into two with a gutter between.
- **Remove** deletes the selected panel.

## Layouts

The layout list starts with six: 5 panels top wide, 4 panels grid, 3 panels tiers, 6 panels grid, 5 panels bottom wide and Splash. Picking one replaces the page's panels.

To keep your own, type a name and press **Save layout**. It joins the list; saving under a name that is already there replaces it. The bin beside it deletes the saved layout with that name. **changed** beside the list means the page no longer matches the layout it started from.

## Pages

The comic picker opens a separate set of pages and render histories for each project. Use **New comic** to create another one. Existing libraries appear under **Original comic**. The active project is remembered when the app closes.

The **Pages** list on the left shows a render for each page. **New page** copies the layout, characters, their notes, the relationship line, and the art-pass switches. It starts with empty panel text and lettering. **Duplicate page**, beside it, copies everything on the page (layout, shots, lettering, cast and art direction) except its renders, approval and note, and places the copy straight after it. Rename the current page in the **Page** inspector. Use the trash button beside **New page** to delete the selected page. The confirmation names the page; the page and its saved renders go to the comic's trash (**Comic ▸ Trash**), where **Put back** restores them. The next page opens after deletion, or the preceding page if you removed the last one.

### Import a script

Open the **Comic** menu under the comic picker and choose **Import script**. Paste text, open a UTF-8 text or Markdown file, or load the example. The preview beside the box follows the text as you type, so check the page layouts, shot descriptions, and lettering there before you create the comic. **Put it in** chooses between **A new comic** and the comic that is open; with the Comic view open (also from the Assistant's **Review and import**) it starts on the open comic. A script's Page 1 does not clash with the comic's Page 1: beside each script page the list shows the name it will get, such as **→ Page 6 — The Discovery** at the end. For the open comic, each script page has its own list: a new page at the end, first, or after any page, or **Replace** onto one of the comic's pages, which keeps its name, renders, chapter and cast but loses its approval. A page with a `Place:` line (below) starts on that choice. If its Place line names a page the comic does not have, the list says so and the import waits for you to choose. Press **Add to comic**; pages named Page N are then renumbered by place, and the comic opens on the first page put in. **Blank page**, beside the list that picks the page to preview, writes an empty page at the end of the script with one panel to describe; it does not add anything to the comic.

```text
Issue: A signal in the dark
Style: Industrial sci-fi in black ink and muted colors
Page 1 — Arrival
Layout: 1 / 2
Panel 1: A salvage ship approaches the station.
Caption: Nothing called us here.
Panel 2: Lan checks the comms beside Vexa.
Lan [left]: Are you hearing this?
Vexa [right]: Every word.
Panel 3: The receiver lights up.
Lan [thought]: It knows my name.
Control [radio]: Do not dock.
SFX: KZZZT
```

Number pages starting at 1 and restart the panel numbers on each page. Pages written to go into a comic you have may start at a later number (Page 3 after its Page 2), the rest following on; a new comic made from such a script starts at Page 1. Asked in the Comic view for the next page, the Assistant writes only that page. Each panel starts with a shot description. Add one lettering item per line. Use `Caption:`, `Title:`, `Subtitle:`, `Credits:`, `SFX:`, or the speaker’s name followed by a colon. `Title:`, `Subtitle:` and `Credits:` are cover lettering, each with its own look: big title, smaller subtitle, small credits. A page can say where it goes in a comic that has pages with one `Place:` line before its first panel: `Place: first`, `Place: after Page 2`, `Place: replaces Page 3` or `Place: end`. Add `[thought]`, `[radio]`, `[left]`, `[right]`, or `[center]` after a name when needed. Start a continuation line with `|` to add a line break within the preceding shot or lettering item.

**Layout** is optional. Use row counts like `1 / 2` or relative dimensions like `65:100;35:40,60` for a taller top row and an uneven split in the second row. Without a layout, the app chooses one from the panel count. The importer reads the explicit headings and labels, so add page and panel breaks to a prose outline before importing it. Headings may be written `PAGE ONE` or `PANEL TWO`, a panel's shot may sit on the line under its heading, and a line with no label carries on the shot or lettering above it.

### Write the script inside the app

The **Assistant** button in the toolbar opens a panel that writes a script with a language model running on your own computer or another one on your network. The [Assistant](Assistant) page has its setup step by step. Tick **LLM assist**, then choose the model in **Settings** (the gear in the panel, or **⋯ ▸ Settings…**). Settings looks at LM Studio and Ollama on this computer and at any server you add by name and address (anything that speaks the OpenAI chat format, such as llama.cpp). Each running server lists its models: press **Use** beside one to talk to it. LM Studio also says what each model can do: **tools**, **sees pictures**, how long a conversation it holds (**up to 128k**), and whether it is **loaded** now. **Let the model think first** is for reasoning models: ticked, the model can think for half a minute before it writes; unticked, it is asked to answer at once. The **Task** list also holds tasks for the Prompts board, such as **Improve the prompt**: they read the open board's prompt and **Add as card** puts the answer on the board. With LLM assist on, each card has an Assistant button that runs the task on that card alone; **Replace card text** changes the card (not its snippet) and Ctrl+Z puts it back. Each task is a text file in the `assistant/tasks` folder of your data folder (**Open tasks folder** in Settings): the first line is its name, the rest is what the model is told. A file there named `comic-script.md` replaces the built-in script rules. Settings also takes a **Temperature** from 0 to 2 (empty leaves it to the server). If a server asks for an API key, type it and press **Save key**: it is kept in your system's credential store (Windows Credential Manager, macOS Keychain) for that address only, never in the data folder, and it is sent only over https or to this computer. **Free the graphics card** asks LM Studio or Ollama to free the model's memory so ComfyUI has the graphics card to itself; the next request to the model loads it again. In the Comic view the task **Check the page's render (vision model)** sends the open page's render and script to the model, which lists what does not match (a missing panel or character, wrong lettering); it needs a model that can see pictures, and it changes nothing. Under **Cast**, tick the library characters the story is about: the script uses their names, and each one joins the cast of the pages that name them. **Look** keeps the style of a comic you already have. Then describe the comic: who, where, what happens, how many pages. The script is checked by the importer, and a refused one is sent back to the model to fix. Nothing is added to your library until you press **Review and import**, look over the pages, and press **Create comic**.

To change a page you already have, open it in the Comic view and set **Task** to **Revise the open page**. Say what should change ("shorter dialogue in panel 2"). **Apply to page** replaces the shots and lettering; the layout, the cast and lettering you have placed stay where they are, and **Undo** puts the page back. No key is stored or sent, and with **LLM assist** off the app contacts no model.

### Have an LLM write the script

The repository has a skill, [`skills/promptwaffle-comic-script/SKILL.md`](https://github.com/Fablestarexpanse/PromptWaffle/blob/main/skills/promptwaffle-comic-script/SKILL.md), that teaches an assistant this format exactly: the line order, the lettering tags, layouts, and what gets a script refused. In Claude Code or Claude, copy the `promptwaffle-comic-script` folder into your skills folder. With any other assistant, paste the file's text into the chat or its custom instructions, then ask for your pages. Every example in the skill is run through the importer by the test suite, so the skill and the app agree.

## Style Lab

Open **Style Lab** to try a workflow before laying out a page. Pick one in its **Workflow** list: **Ideogram 4.6** or **Moss**, which come with the app (ComfyUI is asked for their models first, and a missing one is named), or the workflow the **Generate** panel has. **Other…** opens the Generate panel to load another; pick **Generate panel’s workflow** afterwards. Picking here does not change the Generate panel’s own workflow. The page list is hidden while Style Lab is open, because tests belong to the whole comic. **Workflow settings** scrolls beside the preview, with test history below the image. Set the test seed, what it does **After each test** (Fixed, Random, Incremental or Decremental), and the dimensions and edit the settings your workflow exposes, such as checkpoint, steps, CFG, denoise, sampler and scheduler. **Load options from ComfyUI** lists the choices for those settings. **Add a LoRA** shows every LoRA ComfyUI has as a card with its preview picture, grouped by folder, with a search box; the folder that fits the workflow's model (MOSS Image for a Moss setup) comes first. Pick where it goes in **Insert after**, click a card to add it. An added LoRA shows as its picture and name, with its strength, **Move up** and **Remove**. Adjacent compatible LoRAs on a single chain can be reordered.

**Generate test** saves the image and its workflow settings in this comic’s test history. Select a thumbnail, then **Restore test setup** to keep experimenting from it, or **Use this test's setup and prompt** to apply that saved workflow and prompt as the comic’s style. To keep the comic's Look and take only the workflow and its settings (LoRAs included), press **Use settings for comic** beside Generate test; it needs no test image. Page renders use the chosen workflow with the dimensions from Layout and the page generation seed controls. A workflow without editable dimensions can make a test image but cannot be applied to the comic. While a Style Lab setup is in use, the workflow chosen in the Generate panel is not used for pages; **Stop using this setup**, under **Prompt and run** below **Generate page** on the **Render** tab, goes back to it. Test images stay separate from page renders and book exports.

The **Assistant** stays beside the comic as you move between tabs. Drag its bottom-left corner to resize it, or use the toolbar button to close it.

## Comic style

In the **Page** tab the right side shows the page's name, a **Look** line, and four closed sections, each with its current value beside its name: **Layout and format**, **Scene**, **Cast** and **Chapter**. **Look** shows the comic's style; pressing it opens **Style Lab**, the one place it is changed. Press one to open it; it stays open as you move between pages.

Set the shared medium, linework, colors and gutters in **Style Lab**: write it as the test prompt and press **Use prompt as comic style**. Every page uses it.

## Page art direction

Open **Page ▸ Scene** and use **Scene direction** to describe the setting, mood and composition shared by this page’s panels. Keep the individual camera angles and actions in their panel shot descriptions.

A page made before this change may have its own style. It shows under **Scene** as **This page's own style (older pages)**; clear it to use the comic's look again. New pages have none. Switching pages keeps each page's scene.

Use **Add a character** to pick someone from your Character Builder library. Their appearance comes from the library and updates when you edit it there. Use the field below their description for details specific to this page, such as an outfit, expression, or prop. Use the last field for a relationship the drawing should show, such as how tall the characters are relative to one another.

Use **New character** beside the cast picker to open Character Builder from this page. **Save and add to page** saves the character to your library and adds them to the current page’s cast in one step.

The **×** beside a character removes them from the page. Characters deleted from the library are skipped in the prompt.

## Panel text

Under them, **Panels**: use the numbered buttons to select the panel you want, or click its box on the page. The selected button and the panel outline highlight together. Each box in **Frames** shows the start of its shot and how many lettering rows it has; in **Art** you can click a panel on the picture to open it. What a panel says is written in the **Lettering** tab, not here. **Prompt sent**, folded at the foot, shows the prompt for the page, and you can rewrite it there: your words are kept with the page and **Generate page** sends them, until **Use the made prompt** goes back to the one made from the panels. In **Lettering** the same fold is **Lettering prompt sent**: what **Letter with model** sends, editable the same way.

Use **Copy** or **Clear** next to a writing field to copy its exact contents or empty it. Clearing a lettering field keeps its row and styling available for replacement text.

A panel's text stays with it when you move, split or remove panels. If you pick a layout with fewer panels, the text that no longer has a panel is kept on the last one.

## Lettering

In the selected panel, choose **Add lettering**, then **Speech balloon**, **Thought bubble**, **Caption**, or **SFX**. Give every balloon its own row in reading order and enter the exact words to draw. Reuse a **Speaker** name for later lines from the same character. Use **Speaker side** to match the character's position in the art.

Keep the shot in the panel's text field and enter dialogue, captions, and sound effects in their own lettering rows. The output switches act on those rows. Lettering follows its panel when you change the layout, just like shot text.

## Page prompt

The **Output** inspector shows the generated page prompt:

1. the page’s visual style and scene direction
2. the characters' appearances and page notes, followed by the relationship line
3. the layout in a sentence ("Five panels in three tiers: one wide panel in the top tier, ...")
4. each panel with shot text or lettering, in reading order

**Text** controls speech balloons, thoughts and captions. **SFX** controls lettered sound effects. Both are under **Prompt and run**, below **Generate page**, with the **Prose** / **Moss layout** choice, the seed and the workflow. Uncheck both under **Draw in the art** to generate the artwork without lettering. When the workflow has a separate negative prompt input, a **Negative prompt** box for this page appears there too. Both **Prose** and **Moss layout** use these switches. The art prompt asks for closed mouths and leaves room for deferred speech balloons. **Full prompt reference** is available for copying in **Output**.

## Moss layout and Generate

Choose **Moss layout** for a compact JSON prompt with one box per panel. Only a Moss model reads that JSON: with any other workflow loaded, Generate stops once to say so (press it again to send anyway), and **Prose** is the mode to use. A one-panel splash uses Moss’s single-image canvas. The Text and SFX switches control whether lettering boxes are sent with the art. Balloons and captions share the top third of their panel, ordered left to right. SFX go near the lower right. Placement notes describe where the lettering belongs within the shot. Use the displayed canvas dimensions in your ComfyUI workflow so the boxes line up with the image.

The quickest start is a workflow that comes with PromptWaffle: on a page with no picture yet, or in the **Generate** panel, press **Use Ideogram 4.6** (Prose) or **Use Moss** (Moss layout or Prose). Both use local models, which must already be in ComfyUI; a missing file is named when you press the button. To use your own graph instead, open **Workflow**, choose your art graph in the embedded ComfyUI editor, and press **Use for Generate**. Check the chosen prompt input in the Generate panel. Return to **Comic**, choose **Prose** or **Moss layout** in step 1, and press **Generate page**. Press **Use for Generate** again after changing the art graph in the editor.

The top of the Comic view shows the loaded workflow and the seed that will be sent next. **Fixed** keeps that number, **Incremental** adds one after each submission, and **Random** draws the next seed after each submission.

## Replace characters

Under the Art step, **Replace characters with Ideogram** redraws chosen panels of the shown render with one or two other characters. Pick the panels, who is replaced and by whom, then **Generate swap**. The replacement needs a **Reference sheet** in Character Builder. **Use replacement cast** puts the new characters on the page's cast. This is early: results vary by page.

## Review the result

The finished image appears in **Page** under **Art**. Use **Fit** to switch between the full page and actual pixels. Earlier versions stay under **Renders** for this page, including after reopening the app. Each version shows the seed it used. Select a version and choose **Use render seed** at the top to copy that seed into the next run and switch to Fixed. The current image remains visible during a new run. When a prompt edit changes what you would send, the inspector shows that the page has changed since the displayed render.

Each render in the **Renders** strip is named for what it is: Prose art, Moss art, Lettered, Image edit or Cleaned art. Choose **Compare**, then pick another take, to see the two side by side; unlettered art is always on the left and the lettered take on the right. The trash button deletes the selected take after asking. Choose **Prefer render** to use that take when you return to the page and when you export it. The render tooltip includes the workflow when it was recorded. **Export draft** in the **Comic** menu creates a CBZ in page order, using the preferred render or the latest render for each page. Export stops if any page lacks an image or a preferred image is missing. Choose a new destination filename when a CBZ with that name already exists.

In **Page**, choose **Approve page** (under **Review** at the foot of the right side) for the exact image you reviewed. That image becomes preferred and the Pages list shows the approval. A newer alternate render preserves the approval. Editing the page’s content, changing its preferred render, or choosing **Reopen review** clears it. **Export approved** becomes available when every page has its approved image.

## Add lettering in a second pass

### Lettering on the page

Open **Lettering**, the tab after **Page**. Its right side lists **On this page**, every piece of lettering on the page; click one (in the list or on the picture) and only that piece opens below it to edit. **Draw as placed** and **Letter with model** sit side by side at the foot of the right side. A strip of tools appears beside the picture: **Speech**, **Shout** (a spiky balloon), **Thought**, **Caption** and **SFX**.

- **Add:** drag a tool onto the art, or click it and then click the page. Type the words in the box that opens and press Enter (Shift+Enter for a new line, Esc to cancel). This works on a picture with no lettering yet.
- **Move:** drag the piece. It can sit anywhere on the page, across a border or in a gutter.
- **Resize:** click a piece to choose it. Drag a side grip to change the width, or drag a corner to change the width and height independently. The opposite side stays in place, and the text rewraps and fits the box as you drag. The tail keeps pointing at the same spot.
- **Turn:** a piece with no tail (a sound effect, a caption) has a round grip under its box. Drag it to turn the piece; it settles level near 0 degrees.
- **Quick style:** click a piece and the row above the page shows its **Font**, **Shape**, **Size**, **Type** (bold, italic), an **Opacity** slider and a **Blend** mode (Multiply, Screen, Overlay and the rest), which mixes the piece with the art under it. Both show on the page at once and stay in **Draw as placed**. **More…** opens the rest of its Appearance in the Panel tab.
- **Font:** in the **Panel** tab, open the piece's **Appearance** and pick a **Font**. **Comic Neue** and **Bangers** ship inside the app, so they look the same on any computer; the rest of the list are faces that come with Windows. **Auto** letters a piece in Comic Neue, or Bangers for a sound effect.
- **Reword:** double-click it, or choose it and press **Edit words**.
- **Remove:** choose it and press **Delete** on the bar or the Delete key. Ctrl+Z brings it back.

A tool is greyed when the picture was rendered with that kind of lettering drawn into the art.

While lettering is on, the **Panel** tab ends with **On this page**, under the chosen panel: every piece on the page with its words, kind and panel. Click a row to choose that piece on the picture and open its settings; the bin on a row deletes it.

Open **Lettering** and pick an editable art take from the strip below the page. Drag the lettering itself to move it. Scroll the mouse wheel over it to change its type size. The square sets where a tail attaches to the balloon. The circle sets the tail endpoint and its length. You can also Tab to any of these handles and nudge it with arrow keys. Hold Shift for a larger step. **Reset placement** restores the row's automatic position and tail.

Use **Aim tail** on a speech or thought row in **Lettering**, then click the actual speaker in the panel. This moves the tail tip while preserving the balloon position and reading order. Press Escape to cancel aiming.

The chosen piece's **Appearance** is always open on the right, starting with **Opacity** and **Blend**; use it to set the shape, width and height as percentages of the panel, type size, alignment, type style, and text and fill colors. Use **Plain text** for titles, credits, or unboxed dialogue. Speech and thought tails can be straight, curved, dotted, or hidden. **Tail width** sets the width at the attachment. Leave a size field empty for automatic sizing. **Reset appearance** restores the defaults for that item.

Choose a built-in style such as **Radio** or **Thought** and press **Apply**. Use **Save as style** to store the current appearance under a name for this comic. To style several items at once, check **Apply to matching rows on this page**. The match uses the selected row’s current lettering type and appearance. Applying a style keeps each row’s wording, speaker, and placement. Applied styles stay editable on each row.

Click a lettering item in **Lettering** to highlight its inspector row. **Pin positions** holds the current balloon locations in that panel while you move an item or edit its styling. Use **Text outline** and **Outline color** in Appearance for lettering over detailed artwork.

Step **2 Lettering** has two paths.

**By hand.** **Draw as placed** saves it as a new full-resolution **Lettered** render beside the original. The words and positions are exactly yours. If a specified size will not fit, the error identifies the lettering row and panel.

**With a model.** **Letter with model** sends the lettered page to an image-edit model in ComfyUI, which redraws your placed lettering as comic lettering with the same words in the same places. If the open render is not yet a Lettered one, it is drawn as placed first. At once the page opens side by side: the version lettered by hand (as you placed it) on the left, and on the right a box that says the model is still lettering, with the run's time. When the run ends the model's version (**Model lettered**) takes the box's place: check every word, because a model can misspell. While a page's art is being made in **Page**, a box over the page says so, with the run's time, until the picture comes.

The line under the buttons names the model. **Use Ideogram 4.6 edit** sets a bundled workflow in one click; it needs the Ideogram 4.6 Dev models that ComfyUI's own "Ideogram 4.6 Dev: Image Edit" template uses, and ComfyUI names any that are missing when the run is sent. To use another edit graph instead, open it in **Workflow** and choose **Use for Lettering**; if it has several **Load Image** nodes, choose the one that receives the page in the Generate panel.

Under **Other model jobs**, **Model places it too** sends the unlettered art and the lettering text and leaves placement to the model. The row's **Placement note for the image-edit model** goes into the edit prompt as written. An edit model needs the target named: say which figure by panel and look, which empty area the lettering goes in, and how much of it may be covered. For example: “in the white gap at the top centre, just behind the witch in the top-left panel with the wide hat; her hat brim covers only the first letters of each line, every word stays readable; no box or balloon”. A vague note such as “behind the top witch” gives a different result on every run.

If the image model drew unwanted text with both art-pass switches off, select that art render and use **Other model jobs > Clean art** with the same image-edit workflow. Compare the new **Cleaned art** version with its source, then apply the editable lettering to whichever version you prefer.

Use **Lettering prompt for selected render** under **Output** to inspect or copy what will be sent. You can revise the lettering before running it while the layout still matches the selected image. If you restructure the layout after an art render, its edit uses the lettering saved with its original panel order.

## Where it is kept

In your library's `comics` folder: pages in `comics/pages`, saved layouts in `comics/layouts`, page images and their prompt and seed in `comics/renders`, and the comic style in `comics/comic.json`. Everything saves itself as you type or render.

Backups hold the `comics` folder too, except the page images in `renders`: they are large, so copy that folder yourself if you want them kept. Exporting a CBZ over an existing file replaces it once you confirm in the save dialog.

## The Comic menu and the three steps

The first time the Comic view is shown, a short tour points at each part of it. **Comic ▸ Take the tour** shows it again; so does **Restart tour** (Ctrl+Shift+T) while the Comic view is open. The tour opens the Layout view and the Page tab, and changes nothing else.

The **Comic** menu under the comic picker holds **New comic**, **Import script**, **Import images**, **Rename**, **Export draft**, **Export approved** and **Delete comic**. Deleting a comic takes its pages and renders with it and asks first. The original comic cannot be renamed or deleted.

**Page** is for arranging panels, writing shots, and making the art: it holds the page’s **Generate**, **Compare**, and **Approve page** controls. **Lettering** holds **Draw as placed**, **Letter with model**, and the tools beside the page. Selecting a take in the Lettering strip keeps you on that tab. A step that cannot run yet is greyed out; hold the mouse over it to read why.

**Edit**, after **Lettering**, is for selecting part of the chosen take. The tool box beside the page is in coloured groups (Select blue, Brush cyan, Paint orange, Comic green, Find violet; the chosen tool takes its group's colour, and holding the mouse over a tool names it and its key). Each tool has a key: **M** Rectangle, **O** Ellipse, **G** Polygon, **A** Lasso, **C** Bezier, **N** Magnetic lasso, **T** Move selection, **W** Magic wand, **S** Similar colour, **B** Selection brush, **X** Selection eraser, **D** Paint, **E** Eraser, **F** Panel, **Q** Object, **Y** By words. L, R and P still open Page as Frames, Page as Art and Final proof; while you type in a box the letters type. It holds **Rectangle** and **Ellipse** (hold Shift while dragging for a square or circle), **Polygon** (click each corner; click the first point, double-click or press Enter to close), **Lasso**, **Magic wand** (the touching area within **Threshold** of the clicked colour), **Similar colour** (that colour anywhere on the page), the **Selection brush** and **eraser** (**Brush** sets the size), **Panel**, which selects a panel inside the frame the art actually has, and the two **Find** tools, which ask SAM 3 in ComfyUI: **Object** selects all of the thing you click, and **By words** opens a small box where you click on the page: type what to find there ("the cat") and press Enter, and that panel is searched. The **Find** box in the row above remembers the last words. Both search only the panel you click, on the page as you see it, layers included, and take a few seconds. The row above the page shows only what the chosen tool uses: Threshold and Sample for the colour tools, Brush for the brushes, Colour for Paint, the Find box for By words, Smooth edges for the shapes. A selection shows as a light violet wash inside a dashed edge, with the rest of the page dimmed. **Edge** in the row above the page moves the selection's edge out (drag right) or in (left), up to 60 px, so a change covers a little more or less: after Find, drag it right to take in hair, outlines and shadows it missed. **Feather** gives each new shape a soft edge, in pixels (0 cuts hard; 10-30 blends a Fix into what is round it). Under **Strength** in the Fix panel a line says what the number does: 100% draws the selected part anew, lower keeps more of what is there. **Deselect** at the right end of that row drops the selection, and so does Esc (when nothing else is open) or Ctrl+Shift+A. Its five small pictures pick how a new shape meets the selection, drawn as the old selection and the new shape, filled where the result is: **Replace**, **Add** (or hold Shift), **Subtract** (or Alt), **Intersect** (or Shift+Alt) or **Either**. **Feather** softens each new shape's edge. The **Select** menu holds Select all (Ctrl+A), Deselect (Ctrl+Shift+A), Reselect (Ctrl+Shift+D), Invert (Ctrl+I), Grow, Shrink, Border and Feather by **Amount**, Smooth, and **Show as mask** (Ctrl+H), which shows the selection in red. A click on the page without dragging clears the selection.

The edges between the pages list, the page, the inspector and the Assistant can be dragged to resize them, and so can the edge of Edit's Fix and Layers column; double-click an edge for the usual width. Dragged a little narrower, the pages list shows the page pictures only; dragged further, the pages list or the inspector shuts to a thin strip; drag the strip to open it again. PromptWaffle keeps the widths. In Edit, the undo and redo arrows on the tab row undo selection, paint and mask changes; the page's pair is hidden there. While Edit is open the inspector steps aside to give the page room. To change the selected part, type what it should become in the **Fix** panel at the top right, over **Layers**, and press **Fix** (or Enter). The model picked in the **Model** list (below) redraws, in ComfyUI, a square round the selection from the page as you see it, layers included, and only the selected part is changed. **Strength** below 100% turns the button into **Refine**, which keeps more of what is there. The answers of one press of Fix are a **Try**. They show as a row of pictures on the page, beside the selection, and the chosen one is drawn in place: click a picture, press 1-8 or turn the mouse wheel over the page to step through them, and Esc to see the page as it is. Drag the white line across the selection to compare: the page is on its left, the answer on its right. Enter or **Keep** in the Try card at the top of **Layers** makes the chosen answer a layer; **Again** makes more answers to the same prompt, with the model that Try was made with (the **Model** list switches to it and stays there; if that model was one of your workflows and you have taken it out of the list, Again says so and does nothing), and **×** throws the Try away. Earlier Tries fold up under the card, to look at again. Tries are kept with the take until you keep or throw them away, so they are still there after switching takes or closing PromptWaffle. You can go on selecting while a run is working; the answer goes back where the selection was when you pressed Fix. The change fades out at the edge of the selection, over a band that grows with the selection, so it blends into what is round it. **Answers** above the Fix buttons (1 to 8) says how many versions to make, one after another, each with its own seed; the line under it says what that means. While they run, the Try on the page shows a tile for each answer: the one being made spins, the rest wait their turn, and the selection glows; each answer fills its tile as it finishes and can be looked at straight away. **Cancel** stops the run and keeps the answers already made.

**Extend** shows more of the scene in a panel. Select the panel with the **Panel** tool (F) and press **Extend**: the picture in it is made smaller, and the redraw model picked in the Model list draws the room round it, inside the panel's frame. Under the gear, **Extend** says which sides get the room (Left, Right, Top, Bottom; with none ticked on a direction it is split on both sides) and **By** how much (5-50%, 20% to start). The prompt is optional; naming the place ("a kitchen with a window") helps. Extend uses the redraw model picked in the Model list; Krea 2, MOSS, FIBO 2 and Flux 3 Klein continue a scene best, Anima tends to leave the new room plain. It works best when the panel's background is a scene: a plain background stays plain in the middle, so new scenery round it looks like a card laid on top. With nothing selected the button is off; Ctrl+A extends the whole page, which only makes sense for a page that is one picture.

**Regions** fixes several areas, each with its own words, in one go. Select an area, write in the prompt box what it should become, and press **Add area** under **Regions** in the Fix panel; do the same for each area. The list shows each area by number with its words, which you can change there; the number selects the area again, and × forgets it. **Fix each** fixes the areas one after the other with the model picked in the Model list, one answer each, and keeps each answer as a layer, so each area is drawn on the page as the one before left it. Areas without words are skipped. The areas are kept selections: they stay with the take and are listed in the **Select** menu as well. While it runs the other buttons wait. **Cancel** stops the run, also between areas; areas already drawn stay as layers. Opening another take stops it too. Cancel only ever stops Edit's own run in ComfyUI, never something else ComfyUI is doing, such as a Generate run. If you leave the Edit tab during a run, the answer it is waiting for is not kept, but Edit is free again when you come back.

**Replace with character** draws the selected person again as a character from your library. Select the person (Object or By words finds them), open **Replace with character** in the Fix panel and choose the character: any character with a display picture or a reference sheet is listed, and its picture shows beside the list. **Picture** picks the reference sheet or the display picture when the character has both; **Clothes** dresses them as in the picture or keeps what is drawn on the page. Words in the prompt box are added ("smiling", "holding a sword"), and **Answers** says how many to make. The instruction model does it (Ideogram 4.6 to start; FIBO 2 Edit, or a workflow of yours with a reference input, when picked in the Model list), told to keep the person's pose, size, angle and expression and the page's art style. The selection is widened a little for it, since a new person seldom fits the old outline; if hair or an outline still shows, drag **Edge** to the right first. The answers wait as a **Character** Try like any other (the strip of answers on the page can be dragged by its grip if it is in the way), and a kept one is named for the character ("Character 3: as Cat").

**Redo one panel.** Pick a panel with the **Panel** tool (F). If the panel has shot text on the page, a **Use panel N's words** button appears under the prompt box; it puts the shot text in the box, and **Fix** then draws the whole panel again from it with the model picked in the Model list. Change the words first if you like; the page's shot text is not changed.

**Live**, in the row above the page when **Paint** is chosen, draws while you paint. Tick it, type what you are painting in the Fix prompt (or leave it empty for plain comic art) and paint roughly on a paint layer: each time you let go of a stroke, the redraw model picked in the Model list draws the area round it again, at the **Strength** beside the box (60% to start; lower keeps more of your strokes). The answer waits on the page as a **Live** Try, in about ten seconds. The next stroke's answer replaces it and covers its area as well, so the whole picture you are painting is drawn again each time. Enter keeps it as a layer. A stroke made while one is being drawn waits and goes next.

**Remove** takes the selected thing out and draws what was behind it. Select the thing with a little room round it and press **Remove**; the prompt is optional, and naming what to take out (like "the rubber duck and its splash") helps when there is more than one thing there. It uses the instruction model picked last in the Model list (Ideogram 4.6 to start, about 40 seconds an answer); its answers are a Try like any other, and kept ones are **Remove** layers (rose).

**Detail** draws the selected part again at four times the size and puts it back: finer ink, sharper eyes, the same drawing. Select a face or hands and press **Detail**; the prompt is optional (saying what it is, like "a woman's face", helps). It uses the redraw model picked in the Model list, at 25%, and an upscale model from ComfyUI's `models/upscale_models` folder (OmniSR_X4_DIV2K is used when it is there, since 4x_NMKD-Superscale leaves light speckles in hair; otherwise another 4x model); without one it says so. The gain is clearest when the page is printed or exported large.

**Reference** (instruction models only: Ideogram 4.6, FIBO 2 Edit, or a workflow of yours with a second Load Image) shows the model a picture beside the page, so what it draws looks like it: pick a character's reference sheet from **Character…**, a picture with **File…**, or select part of the page and press **From selection** (then select what to change). Say what to do in the prompt as usual, for example "Add the woman standing behind the table"; PromptWaffle tells the model to match the reference. A kept result keeps its reference for **Redo**.

**Guide** (Krea 2 only) keeps the shape of what is under the selection while it is redrawn: **Depth** keeps shapes and distances, **Lines** keeps outlines. It needs PromptWaffle's own ComfyUI nodes (run `install-comfyui-node.bat`, then restart ComfyUI; see [ComfyUI](ComfyUI)) and a Krea 2 control file in ComfyUI's `loras` folder: for Depth, `depth-control-lora.safetensors` from [Patil/Krea-2-depth-controlnet](https://huggingface.co/Patil/Krea-2-depth-controlnet); for Lines, any Krea 2 control LoRA with "canny" or "line" in its name (none is published yet). Depth also needs a Depth Anything V2 model in Hugging Face form in ComfyUI's `models/depth_anything` folder, for example the folder of [depth-anything/Depth-Anything-V2-Large-hf](https://huggingface.co/depth-anything/Depth-Anything-V2-Large-hf). Without them, Fix says what is missing. **Hold** next to Guide sets how hard it holds: 100% keeps the shape; well below that the model lets go of it. Flat comic art gives a weak depth picture, so Depth helps most on drawn scenes with real perspective.

The **Layers** panel beside the page lists the kept answers, newest at the top, over the **Take**. Each layer is one row with a colour chip for its kind (Fix and Live violet, Detail teal, Remove rose, Extend amber, paint orange, marks red); a half-filled circle means it has a mask, and a percentage or a blend name shows when those are changed. Click a layer to choose it: its row opens to show the slider, the blend list and its buttons. The eye hides or shows a layer, the slider sets how strongly it shows, the arrows move it up or down, and the bin deletes it once you confirm (this cannot be undone). The colour tools and **Panel** read the page with its visible layers. Layers are kept with the take and are there the next time you open it. Double-click a name to rename it. The padlock locks a layer so it cannot be painted on, masked, merged into or deleted. The list under the slider sets the blend mode (Normal, Multiply, Screen, Overlay, Darken, Lighten), and the buttons along the bottom copy the layer, merge it into the one under it (neither may be hidden: show them first), and move it; you can also drag a layer up or down the list. A kept answer (Fix, Detail, Remove, Live or Extend) has a **Redo** button: it hides the layer, puts its selection back, and runs it again with the prompt, model and settings it was made with, on the page as it is now, so a later change underneath is taken into account. The Fix panel keeps your own settings; if Redo makes no answer, the layer is shown again.

**Painting.** Click a layer to choose it, or press **Paint layer** at the top of **Layers** for an empty one on top. **Paint** draws on it in the **Colour**, at the **Brush** size, and **Eraser** rubs it out. If something is selected, strokes stay inside the selection. **+ Mask** gives a layer a mask; with **Mask** chosen, Paint hides that part of the layer and Eraser shows it again, and **Hide selected** and **Show selected** do the same for the whole selection. Nothing under a mask is lost. Ctrl+Z and Ctrl+Y undo and redo selection, paint and mask changes while Edit is open.

**More selection tools.** **Bezier**: click for a corner, press and drag for a curve, and close as with the polygon. **Magnetic lasso**: click points round a shape and the line between them follows its edges. **Move selection**: drag inside the selection to move it, or a corner of its box to scale it (Shift keeps its shape). In the **Select** menu, **From chosen layer** selects what the chosen layer covers, and **Keep selection** saves the selection with the take; kept selections are listed there to put back (the mode says how they combine) or forget. **Sample** set to **Chosen layer** makes the magic wand and similar colour read only that layer.

**Model** picks who does the change. The list shows the models your ComfyUI has, by family: Krea 2, MOSS, Qwen Image 2.1, Flux 3 Klein, Anima, H3 Image and FIBO 2, each with every file of that family in `models/diffusion_models`. These draw only inside the selection; Fix, Detail, Live and Extend use the one picked, with that family's own text encoder, VAE and settings (steps, CFG, sampler), and PromptWaffle remembers the choice. Krea 2 is the one Edit was built and tried with; Anima gives the cleanest comic line; H3 Image is made for very large pictures and is weaker at Edit's size. Under Instruction edit, **Ideogram 4.6** and **FIBO 2 Edit (fast)** (shown when ComfyUI has a `fibo2_edit` model) follow what you write, like "turn the mug into a rubber duck": they redraw the square round the selection and only what changed close to the selection is kept; they are better at changes that keep a shape. FIBO 2 Edit takes about 5-10 seconds an answer where Ideogram takes about 40, but its answers differ little from one another. **Remove** uses the instruction model picked last (Ideogram 4.6 until you pick FIBO), and Guide works with Krea 2 only. Before a run the app asks ComfyUI for the model's files and names any that are missing.

**Your workflows**: Edit can use any edit or inpaint workflow you have made in ComfyUI, with whatever nodes it needs. Run it once in ComfyUI, then pick **Add my ComfyUI workflow (last run)…** at the bottom of the Model list. PromptWaffle finds its parts by node: the picture goes to its **Load Image** that is encoded or whose mask is used, and a second Load Image gets the reference picture, if one is set (one feeding an "image 2" or reference input is taken for it; when nothing tells them apart, the first is the picture); the selection goes to a **Load Image Mask** if it has one, or else into the picture's transparency when the workflow uses Load Image's MASK output (ComfyUI's usual inpaint); the prompt goes where Generate would put it (the text the sampler's positive input comes from); seeds change for every answer, also a seed that comes from a separate seed or number node; and with a mask, Strength sets every `denoise`. The answer is its **Save Image**. A workflow with a mask redraws only the selection and also serves Live and Extend; one without follows what you write, keeps only what changed near the selection, and can serve Remove. Beside the list you can **Rename** it or take it out with **×** (ComfyUI keeps it). A last run without a Load Image, a Save Image or a text input for the prompt is refused with the reason, and so is one with paid partner nodes (nodes that run on someone else's server and cost money each time). If a node it needs is missing, ComfyUI's own message is shown.

When the page looks right, press **Make take** at the top of **Layers**. The page as you see it, with its visible layers, becomes a new take of the page, **Edited art N**, and opens. It keeps the seed and layout of the take it came from, so it can be lettered, cleaned and approved like any art take. Its prompt lists the layers that went into it. The layers stay with the take they were made on.

## Import finished pages

If you already have finished pictures, open the **Comic** menu and choose **Import images**. Pick one or more PNG, JPEG, WebP, GIF or BMP files. Each becomes a page of the open comic, named after its file and added after the pages already there, in file-name order (`2` before `10`). The page is one panel shaped like the picture, and the picture is its preferred render, so it appears in the page list and in exports straight away. Files that are not images, or are larger than 64 MiB, are left out and named in the message. The whole picture counts as one panel even when it shows several.

## Page order and undo

The arrows beside **Pages** move the open page one place earlier or later. The order is kept with the comic and is the order of an export. A new page goes to the end. After a move, pages named **Page N** take the number of their place ("Page 3 — The kitchen" moved first becomes "Page 1 — The kitchen"); pages with other names, such as "Cover", keep them but still count as a place.

The two arrows at the right of the tabs undo and redo changes to the open page: panel moves and splits, shot text, lettering, and the layout. **Ctrl+Z** and **Ctrl+Y** do the same when you are not typing in a text box. The history is kept while the page is open and holds 50 steps. Renaming, moving or deleting a page is not undone.

## Final proof

**Final proof**, after **Edit** in the top bar, shows every page of the comic at once, each with the picture an export would use: the approved or preferred render, or the newest one.

- **Order.** Drag a page onto another to move it there, or pick a page and use **Earlier** and **Later**. Pages named Page N are renumbered to match.
- **Notes.** Pick a page and write under it. A note is for you: it is never drawn on the page and never exported. A page with a note shows a small mark.
- **Approve.** **Approve page** approves the picture shown. **Open page** (or a double-click) goes back to that page in the editor.
- **Book details.** Title, author, series, issue, language, summary and whether pages turn right to left. Language is a tag such as `en`, `ja` or `pt-BR`; leave it empty for English. All are optional; with no title the comic's own name is used.
- **Bundle.** Choose a format and **Export book**:
  - **EPUB**: a fixed-layout e-book, one page a screen, for e-readers, phones and tablets.
  - **CBZ**: a comic archive with a `ComicInfo.xml`, so reader apps show the details.
  - **PDF**: one page a sheet at 300 to the inch. Pictures are stored as high-quality JPEG to keep the file small.
  - **Image folder**: numbered pictures in a folder named after the book, made inside the folder you pick. Exporting again replaces the pictures from last time. If that folder holds any other files, the export stops and leaves them alone.

A page that is not approved is exported all the same, and the view says which ones are not. A page with no picture at all stops the export and is named. The **Export draft** and **Export approved** entries in the Comic menu make the same CBZ, with the book details; **Export approved** uses each page's approved picture and stops if a page is not approved.
