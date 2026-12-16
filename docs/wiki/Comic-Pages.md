# Comic Pages

The **Comic** view, between Prompts and Workflow in the toolbar, puts the page in the centre and its controls on the right. The tabs over the page are the steps: **Start**, **Style Lab**, **Page**, **Edit**, **Lettering** and **Final proof**. In **Page**, **Frames** shows the panels to place and **Art** shows the latest image, so you can see the art before lettering. You can edit a panel while the finished image stays visible.

The tabs in order: start, import or set up a comic in **Start**, set its look in **Style Lab**, lay out and make the art in **Page**, put the words on in **Lettering**, touch up parts of the picture in **Edit** (its own page: [Comic Edit](Comic-Edit)), and check and export the book in **Final proof**.

## Start a comic

Opening the Comic view lands on **Start**, the first tab. It lists your comics, each with how many pages it has: click one to open it, or use **New comic** or **Import script**. The bin beside **Open** on the open comic deletes it: a red warning asks first, saying how many pages go with it; the comic, with its pages and renders, goes to the trash, and **Start ▸ Trash** puts it back. The original comic has no bin and cannot be renamed or deleted. Existing libraries appear under **Original comic**. The active project is remembered when the app closes, and the picker over the pages switches comics from any tab.

Start also holds, for the open comic:

- **Rename** and **Add pictures as pages** (finished pictures become pages of this comic, in file-name order).
- **Page setup**: what size the pages are now, and a tile for each size, drawn to its shape: Comic page, Strip, Tall scroll, Square, Landscape page, and **Custom**, where you type the width and height in pixels (256 to 4096, rounded to a multiple of 8, which image models need). Click one, then **Apply to every page**, which gives every page that size and reading direction, after asking. Panels stretch to fit and keep their text; a page that changes needs approving again. A new page takes the shape of the page before it; Settings decides only a new comic's first page.
- **Book details**, the same as in Final proof (see there).
- **Generate all pages**, **Export draft** and **Export approved**.
- **Take the tour** and **Trash**.

The first time the Comic view is shown, a short tour points at each part of it. **Start ▸ Take the tour** shows it again; so does **Restart tour** (Ctrl+Shift+T) while the Comic view is open. The tour opens **Page** and changes nothing else.

### Import a script

Open the **Comic** menu under the comic picker and choose **Import script**, or press the import button (a page with a plus) beside **+** at the top of the Pages list, in any tab. Paste text, open a UTF-8 text or Markdown file, or load the example. The preview beside the box follows the text as you type, so check the page layouts, shot descriptions, and lettering there before you create the comic. **Put it in** chooses between **A new comic** and the comic that is open; with the Comic view open (also from the Assistant's **Review and import**) it starts on the open comic. A script's Page 1 does not clash with the comic's Page 1: beside each script page the list shows the name it will get, such as **→ Page 6 — The Discovery** at the end. For the open comic, each script page has its own list: a new page at the end, first, or after any page, or **Replace** onto one of the comic's pages, which keeps its name, renders, chapter and cast but loses its approval. A page with a `Place:` line (below) starts on that choice. If its Place line names a page the comic does not have, the list says so and the import waits for you to choose. Press **Add to comic**; pages named Page N are then renumbered by place, and the comic opens on the first page put in. **Blank page**, beside the list that picks the page to preview, writes an empty page at the end of the script with one panel to describe; it does not add anything to the comic.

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

Number pages starting at 1 and restart the panel numbers on each page. Pages written to go into a comic you have may start at a later number (Page 3 after its Page 2), the rest following on; a new comic made from such a script starts at Page 1. Asked in the Comic view for the next page, the Assistant writes only that page. Each panel starts with a shot description. Add one lettering item per line. Use `Caption:`, `Title:`, `Subtitle:`, `Credits:`, `SFX:`, or the speaker’s name followed by a colon. `Title:`, `Subtitle:` and `Credits:` are cover lettering, each with its own look: big title, smaller subtitle, small credits. A page can say where it goes in a comic that has pages with one `Place:` line before its first panel: `Place: first`, `Place: after Page 2`, `Place: replaces Page 3` or `Place: end`. Add `[thought]`, `[radio]`, `[left]`, `[right]`, or `[center]` after a name when needed. Any other word in brackets, such as `[laughter]` or `[whispering]`, is a note for the reader of the script: it is passed over and the line goes in as speech. Start a continuation line with `|` to add a line break within the preceding shot or lettering item.

**Layout** is optional. Use row counts like `1 / 2` or relative dimensions like `65:100;35:40,60` for a taller top row and an uneven split in the second row. Without a layout, the app chooses one from the panel count. The importer reads the explicit headings and labels, so add page and panel breaks to a prose outline before importing it. Headings may be written `PAGE ONE` or `PANEL TWO`, a panel's shot may sit on the line under its heading, and a line with no label carries on the shot or lettering above it.

#### Write the script inside the app

The **Assistant** button in the toolbar opens a panel that writes a script with a language model running on your own computer or another one on your network. The [Assistant](Assistant) page has its setup step by step. Tick **LLM assist**, then choose the model in **Settings** (the gear in the panel, or **⋯ ▸ Settings…**). Settings looks at LM Studio and Ollama on this computer and at any server you add by name and address (anything that speaks the OpenAI chat format, such as llama.cpp). Each running server lists its models: press **Use** beside one to talk to it. LM Studio also says what each model can do: **tools**, **sees pictures**, how long a conversation it holds (**up to 128k**), and whether it is **loaded** now. **Let the model think first** is for reasoning models: ticked, the model can think for half a minute before it writes; unticked, it is asked to answer at once. The **Task** list also holds tasks for the Prompts board, such as **Improve the prompt**: they read the open board's prompt and **Add as card** puts the answer on the board. With LLM assist on, each card has an Assistant button that runs the task on that card alone; **Replace card text** changes the card (not its snippet) and Ctrl+Z puts it back. Each task is a text file in the `assistant/tasks` folder of your data folder (**Open tasks folder** in Settings): the first line is its name, the rest is what the model is told. A file there named `comic-script.md` replaces the built-in script rules. Settings also takes a **Temperature** from 0 to 2 (empty leaves it to the server). If a server asks for an API key, type it and press **Save key**: it is kept in your system's credential store (Windows Credential Manager, macOS Keychain) for that address only, never in the data folder, and it is sent only over https or to this computer. **Free the graphics card** asks LM Studio or Ollama to free the model's memory so ComfyUI has the graphics card to itself; the next request to the model loads it again. In the Comic view the task **Check the page's render (vision model)** sends the open page's render and script to the model, which lists what does not match (a missing panel or character, wrong lettering); it needs a model that can see pictures, and it changes nothing. Under **Cast**, tick the library characters the story is about: the script uses their names, and each one joins the cast of the pages that name them. **Comic** says which comic it works in; its look comes from that comic's **Style Lab**. Then describe the comic: who, where, what happens, how many pages. The script is checked by the importer, and a refused one is sent back to the model to fix. Nothing is added to your library until you press **Review and import**, look over the pages, and press **Create comic**.

To change a page you already have, open it in the Comic view and set **Task** to **Revise the open page**. Say what should change ("shorter dialogue in panel 2"); it changes the open page only, and words naming another page stop with a note to open it. **Apply to page** replaces the shots and lettering; the layout, the cast and lettering you have placed stay where they are, and **Undo** puts the page back. No key is stored or sent, and with **LLM assist** off the app contacts no model.

#### Have an LLM write the script

The repository has a skill, [`skills/promptwaffle-comic-script/SKILL.md`](https://github.com/Fablestarexpanse/PromptWaffle/blob/main/skills/promptwaffle-comic-script/SKILL.md), that teaches an assistant this format exactly: the line order, the lettering tags, layouts, and what gets a script refused. In Claude Code or Claude, copy the `promptwaffle-comic-script` folder into your skills folder. With any other assistant, paste the file's text into the chat or its custom instructions, then ask for your pages. Every example in the skill is run through the importer by the test suite, so the skill and the app agree.

### Import finished pages

If you already have finished pictures, choose **Add pictures as pages** under This comic in **Start**. Pick one or more PNG, JPEG, WebP, GIF or BMP files. Each becomes a page of the open comic, named after its file and added after the pages already there, in file-name order (`2` before `10`). The page is one panel shaped like the picture, and the picture is its preferred render, so it appears in the page list and in exports straight away. Files that are not images, or are larger than 64 MiB, are left out and named in the message. The whole picture counts as one panel even when it shows several.

## Style Lab

Open **Style Lab** to try a workflow before laying out a page. Pick one in its **Workflow** list: **Ideogram 4.6** or **Moss**, which come with the app (ComfyUI is asked for their models first, and a missing one is named), any model ComfyUI has from a family PromptWaffle knows (Krea 2, MOSS, Qwen Image 2.1, Flux 3 Klein, Anima, H3 Image, FIBO 2), listed by family, or the workflow the **Generate** panel has. A model from the list becomes a plain text-to-image workflow with that family's text encoder, VAE, steps, CFG and page size, so **Add a LoRA** works on it as on Moss. **Other…** opens the Generate panel to load another; pick **Generate panel’s workflow** afterwards. Picking here does not change the Generate panel’s own workflow. The page list is hidden while Style Lab is open, because tests belong to the whole comic. **Workflow settings** scrolls beside the preview, with test history below the image. Set the test seed, what it does **After each test** (Fixed, Random, Incremental or Decremental), and the dimensions and edit the settings your workflow exposes, such as checkpoint, steps, CFG, denoise, sampler and scheduler. **Load options from ComfyUI** lists the choices for those settings. **Add a LoRA** shows every LoRA ComfyUI has as a card with its preview picture, grouped by folder, with a search box; the folder that fits the workflow's model (MOSS Image for a Moss setup) comes first. Pick where it goes in **Insert after**, click a card to add it. An added LoRA shows as its picture and name, with its strength, **Move up** and **Remove**. Adjacent compatible LoRAs on a single chain can be reordered.

**Generate test** saves the image and its workflow settings in this comic’s test history. While it is being made, a box over the picture area says so, with the run's time, as on Page and Lettering; it goes when the picture comes or the run fails. Under a test, **Compare** shows it beside another test: **Side by side**, or **Slider**, one over the other with a line to drag across the picture. Click a test below to change the right side; **Stop comparing** goes back. The bin deletes the test; it goes to the comic's trash, and **Start ▸ Trash** puts it back.

**Saved styles** keep a style to use again in any comic. Choose a test, type a name under **Save the chosen test as** and press **Save style**: the test's workflow, settings, LoRAs and Look are kept (not the test subject), with its picture as the cover (with no test yet, the workflow and prompt on the right are kept, without a cover). **Browse styles** shows them as cards in the picture area, with a search box; **Use** loads a style's workflow, settings and prompt into Style Lab, ready for **Generate test**. **Export…** saves a style as a PNG picture that carries the style inside it, to keep or share; **Import…** takes such a picture back, or any picture ComfyUI saved, whose workflow and prompt text come along as a new style. The pencil (or a double-click on the name) renames a style; Enter keeps the new name, Escape leaves it. The bin moves a style to **Deleted styles**, under the cards, where **Put back** returns it. Select a thumbnail, then **Restore test setup** to keep experimenting from it, or **Use this test's setup and prompt** to apply that saved workflow and prompt as the comic’s style. To keep the comic's Look and take only the workflow and its settings (LoRAs included), press **Use settings for comic** beside Generate test; it needs no test image. Page renders use the chosen workflow with the dimensions from Layout and the page generation seed controls. A workflow without editable dimensions can make a test image but cannot be applied to the comic. While a Style Lab setup is in use, the workflow chosen in the Generate panel is not used for pages; **Stop using this setup**, under **Prompt and run** below **Generate page** on the **Page** tab, goes back to it. Test images stay separate from page renders and book exports.

The **Assistant** stays beside the comic as you move between tabs. Drag its bottom-left corner to resize it, or use the toolbar button to close it.

Set the shared medium, linework, colors and gutters in **Style Lab**: write it in **Look** (what the test shows goes in **Test subject**, which stays out of the comic) and press **Use Look as comic style**. Every page uses it.

## Page

In the **Page** tab the right side shows the page's name, a **Look** line, and four closed sections, each with its current value beside its name: **Layout and format**, **Scene**, **Cast** and **Chapter**. **Look** shows the comic's style; pressing it opens **Style Lab**, the one place it is changed. Press one to open it; it stays open as you move between pages.

**Page** is for arranging panels, writing shots, and making the art. The **Art** card at the foot of the right side has the **Whole page** / **Panel by panel** switch, **Generate page** (or **Generate panel**), the run's state under it, and then, under **Tools for the render shown**, four coloured tiles that hold the art tools: **Prompt and run** (blue), **Replace characters** (purple), **Remove text** (orange) and **Approve page** (green). Each tile shows what it is set to; click one to open its box under the tiles, outlined in the same colour, and again to close it. **Approve page** approves at once. Compare is under the renders. **Lettering** holds **Draw as placed**, **Letter with model**, and the tools beside the page. Selecting a take in the Lettering strip keeps you on that tab. A step that cannot run yet is greyed out; hold the mouse over it to read why.

### The page

The page is 1024 × 1536, a 2:3 sheet. Each panel shows its number in reading order: tier by tier from the top, left to right inside a tier. The numbers follow the panels as you move them.

- Drag a panel to move it.
- Click a panel, then drag one of its eight handles to resize it.
- Edges snap to the page margin, to other panels' edges and to one gutter away from them. Hold **Alt** to place a panel freely.

### Panel tools and layouts

Start in the **Page** tab with **Frames** chosen, and open **Layout and format** on the right. The page takes the middle of the window; the panel tools sit in a bar over it while Frames is showing.

- **Add panel** puts a new panel in the middle of the page.
- **Split left/right** and **Split top/bottom** turn the selected panel into two with a gutter between.
- **Remove** deletes the selected panel.

The layout list starts with six: 5 panels top wide, 4 panels grid, 3 panels tiers, 6 panels grid, 5 panels bottom wide and Splash. Picking one replaces the page's panels.

To keep your own, type a name and press **Save layout**. It joins the list; saving under a name that is already there replaces it. The bin beside it deletes the saved layout with that name. **changed** beside the list means the page no longer matches the layout it started from.

### Page format

The first list under **Page ▸ Layout and format** is the page's shape: **Comic page** (1024 × 1536), **Strip** (1536 × 512), **Tall scroll** (768 × 2304, for vertical-scroll comics), **Square** (1024 × 1024) or **Landscape page** (1536 × 1024). Shots, lettering and cast stay. Between page, square and landscape the panels stretch with the page. A strip and a tall scroll have their own starting layouts (panels in a row, panels stacked), so moving to or from one takes the layout with the same number of panels. **New page** and **Duplicate page** keep the shape, so set it on the first page.

**Generate page** makes the art at the page's size when the workflow has a size it can set; the two workflows that come with PromptWaffle do. In a script, a `Format:` line before Page 1 (`page`, `strip`, `tall scroll` or `webtoon`, `square`, `landscape`) sets the shape for every page.

### Reading direction

**Read right to left**, under **Page ▸ Layout and format**, numbers the panels of each tier from the right, as in manga. Tiers still run top to bottom. Panel numbers, the exported script, the art prompt and the lettering order all follow. Nothing moves on the page: each box keeps its place and its text, so tick it before writing the shots, or check the numbers after. **New page** and **Duplicate page** keep the choice, and so does a change of layout or format.

In a script, `Reading: right to left` before Page 1 sets it for every page, so Panel 1 is the top-right panel. This is the order of panels on a page; **Pages turn right to left** in the Final proof view is the separate setting for which way an exported book turns.

### Scene and cast

**Who is drawn in a panel: @ names.** Write a character in a shot as `@dex` (the character's @ name, set in the Character Builder; by default the first name): that person is drawn in the panel, and the image model is sent their description. A plain name is only words: "Dex's hand reaches in" draws a hand, not Dex. Under the shot box, **Drawn here** lists the page's cast by @ name; clicking one puts it at the cursor. An @ name no character has is shown in red and sent as a plain word. Once any shot on a page uses an @ name, only @-named people are drawn in its panels' own art (Panel by panel); a page without @ names finds people by their names, as before. The model always reads the full name, never the @.

Open **Page ▸ Scene** and use **Scene direction** to describe the setting, mood and composition shared by this page’s panels. Keep the individual camera angles and actions in their panel shot descriptions.

A page made before this change may have its own style. It shows under **Scene** as **This page's own style (older pages)**; clear it to use the comic's look again. New pages have none. Switching pages keeps each page's scene.

Use **Add a character** to pick someone from your Character Builder library. Their appearance comes from the library and updates when you edit it there. Use the field below their description for details specific to this page, such as an outfit, expression, or prop. Use the last field for a relationship the drawing should show, such as how tall the characters are relative to one another.

Use **New character** beside the cast picker to open Character Builder from this page. **Save and add to page** saves the character to your library and adds them to the current page’s cast in one step.

The **×** beside a character removes them from the page. Characters deleted from the library are skipped in the prompt.

### Panels

Under the sections, **Panels**: use the numbered buttons to select the panel you want, or click its box on the page. The selected button and the panel outline highlight together. Each box in **Frames** shows the start of its shot and how many lettering rows it has; in **Art** you can click a panel on the picture to open it. Each panel has its **Shot description**: what the camera sees. What a panel says is written in the **Lettering** tab, not here.

Use **Copy** or **Clear** next to a writing field to copy its exact contents or empty it.

A panel's text stays with it when you move, split or remove panels. If you pick a layout with fewer panels, the text that no longer has a panel is kept on the last one.

### The prompt sent

**Prompt sent**, folded at the foot of the right side, is the prompt **Generate page** sends, made from:

1. the page’s visual style and scene direction
2. the characters' appearances and page notes, followed by the relationship line
3. the layout in a sentence ("Five panels in three tiers: one wide panel in the top tier, ...")
4. each panel with shot text or lettering, in reading order

You can rewrite it there. Your words are kept with the page and are what **Generate page** (and **Generate all pages**) sends; the fold says **Your own words** while they are in use, and **Use the made prompt** goes back to the one made from the panels. **Full prompt reference**, in the same fold, has everything for copying.

**Text** controls speech balloons, thoughts and captions. **SFX** controls lettered sound effects. Both are under the **Prompt and run** tile, below **Generate page**, with the **Prose** / **Moss layout** choice, the seed and the workflow. Uncheck both under **Draw in the art** to generate the artwork without lettering. When the workflow has a separate negative prompt input, a **Negative prompt** box for this page appears there too. Both **Prose** and **Moss layout** use these switches. The art prompt asks for closed mouths and leaves room for deferred speech balloons.

### Generate

The quickest start is a workflow that comes with PromptWaffle: on a page with no picture yet, or in the **Generate** panel, press **Use Ideogram 4.6** (Prose) or **Use Moss** (Moss layout or Prose). Both use local models, which must already be in ComfyUI; a missing file is named when you press the button. To use your own graph instead, open **Workflow**, choose your art graph in the embedded ComfyUI editor, and press **Use for Generate**. Check the chosen prompt input in the Generate panel. Return to **Comic**, choose **Prose** or **Moss layout** in step 1, and press **Generate page**. Press **Use for Generate** again after changing the art graph in the editor.

The top of the Comic view shows the loaded workflow and the seed that will be sent next. **Fixed** keeps that number, **Incremental** adds one after each submission, and **Random** draws the next seed after each submission.

Choose **Moss layout** for a compact JSON prompt with one box per panel. Only a Moss model reads that JSON: with any other workflow loaded, Generate stops once to say so (press it again to send anyway), and **Prose** is the mode to use. A one-panel splash uses Moss’s single-image canvas. The Text and SFX switches control whether lettering boxes are sent with the art. Balloons and captions share the top third of their panel, ordered left to right. SFX go near the lower right. Placement notes describe where the lettering belongs within the shot. Use the displayed canvas dimensions in your ComfyUI workflow so the boxes line up with the image.

### Panel by panel

Under **Art**, **Whole page** draws the page in one picture, as above; **Panel by panel** draws each panel on its own and puts it in its frame. Pick a panel with the numbered buttons (a green dot marks one that has art of its own) or click it on the page, then **Generate panel**: its prompt is that panel's shot, with the cast, the scene and the comic's look, and it says the picture is a single panel. It uses the same workflow as the page (the Style Lab settings when the comic has them). **Generate all panels** draws every panel in reading order, one run at a time, and stops at a run that fails.

**Size**: **Panel shape** draws each panel at its frame's shape, about one megapixel (a 992 × 493 frame is drawn at 1456 × 720), and scales it into the frame; **Set size** sets the long side in pixels (256 to 2048) and the other side follows each frame's shape. Either way, a frame you resize is drawn at its new shape, and the size beside the buttons shows what the next run makes. **Fit**: **Fill (crop)** covers the frame and cuts off what sticks out; **Whole (bars)** shows all of it with white bars. **Zoom** and dragging the chosen panel on the page move the art inside its frame (the mouse wheel zooms too); **Reset** puts it back. The chosen panel shows handles on its corners and edges: drag them, or anywhere along a side, to resize its frame right there (Frames has the rest of the panel tools). **Fit to render** finds the panels the model drew in the render shown (by the blank gutters between them) and moves the page's frames onto them, so the words, lettering and panel art follow the picture; it only moves them when it finds as many panels as the page has (art that runs across a gutter joins two panels into one). A page with one frame, such as an imported picture, takes the panels it finds as its frames. **Reset panels** beside it puts the frames back where the page's layout first had them (Undo brings yours back); each panel keeps its words and art. **Snap on/off** beside Frames and Art: on, a dragged edge catches on the page margin, other panels' edges and a gutter away from them, and a pink line shows the line it caught on; off, it goes wherever you put it, across other panels too (Alt skips snapping for one drag). Press **Delete** (or the bin beside Reset) to throw away the chosen panel's art: it goes to the comic trash and the panel shows its other try, or nothing. Each try is kept under the panel's buttons; click one to put it in the frame. **Approve page** and the **Edit** tab use the page made from the panels: when the panels changed since **Make page**, they make it first, so what you approve and edit is what you see.

A panel without art of its own shows the page render under it, so you can draw the whole page first and redo one panel. **Under** chooses what the panels go on: **Page render**, or **Blank page** (white, with only the layout's frames) for a page render whose panels do not line up with the layout, as happens when a whole-page run does not keep to its frames. **Make page from panels** joins them into a new render (each frame with a black border, on the render shown, or on white when there is none; a lettered take is passed over for the newest art take, so its words do not end up in the art), which Edit, Lettering and Final proof use like any other. A panel's art moves with it when panels are split or removed; picking another layout clears it.

### Generate all pages

**Start ▸ Generate all pages…** makes art for every page that has no render yet, in page order, one run at a time. It uses the Art mode chosen on screen (Prose or Moss layout) and the loaded workflow, and asks first, saying how many runs that is. Pages that already have a render are left alone; make another take of those with **Generate page**. A page that cannot be sent (no shot text, or a layout Moss refuses) is named and left out.

While it runs, the page rail shows "Generating page 2 of 5" with **Stop**. Stop drops the page being made and sends no more. If a run fails, it stops there and says which page.

### Review the result

The finished image appears in **Page** under **Art**. Use **Fit** to switch between the full page and actual pixels. Earlier versions stay under **Renders** for this page, including after reopening the app. Each version shows the seed it used. Select a version and choose **Use render seed** at the top to copy that seed into the next run and switch to Fixed. The current image remains visible during a new run. When a prompt edit changes what you would send, the inspector shows that the page has changed since the displayed render.

Each render in the **Renders** strip is named for what it is: Prose art, Moss art, Lettered, Image edit or Text removed. Choose **Compare**, then pick another take, to see the two side by side; unlettered art is always on the left and the lettered take on the right. The trash button deletes the selected take after asking. Choose **Prefer render** to use that take when you return to the page and when you export it. The render tooltip includes the workflow when it was recorded. **Export draft** in the **Comic** menu creates a CBZ in page order, using the preferred render or the latest render for each page. Export stops if any page lacks an image or a preferred image is missing. Choose a new destination filename when a CBZ with that name already exists.

In **Page**, choose the green **Approve page** tile under **Generate page** for the exact image you reviewed, or **Approve page** under **Review** in Lettering for the picture shown there. That image becomes preferred and the Pages list shows the approval. A newer alternate render preserves the approval. Editing the page’s content, changing its preferred render, or choosing **Reopen review** clears it. **Export approved** becomes available when every page has its approved image.

### Replace characters

The purple **Replace characters** tile, under **Generate page**, redraws chosen panels of the shown render with one or two other characters. Pick the panels, who is replaced and by whom, then **Generate swap**. The replacement needs a reference picture in Character Builder; **With** lists each of its reference pictures by name, so you choose the outfit. **Use replacement cast** puts the new characters on the page's cast. This is early: results vary by page.

## Lettering

Open **Lettering**, the tab after **Page**. Its right side lists **On this page**, every piece of lettering on the page; click one (in the list or on the picture) and only that piece opens below it to edit. **Draw as placed** and **Letter with model** sit side by side at the foot of the right side. A strip of tools appears beside the picture: **Speech**, **Shout** (a spiky balloon), **Thought**, **Caption** and **SFX**.

To add words without placing them, pick the panel and press **Add words to panel N**. Each piece is one row: choose **Speech**, **Thought**, **Caption** or **SFX** and type the exact words. Give every balloon its own row in reading order, reuse a **Speaker** name for later lines from the same character, and use **Speaker side** to match where the character is in the art. Lettering follows its panel when you change the layout.

Lettering you have not placed yourself keeps off faces:
- The first time Lettering shows a take, SAM 3 (in ComfyUI) looks for the heads in it, which takes a few seconds. The balloons then move off them, and the take keeps what was found.
- Where a panel is all face, the lettering goes where it would anyway.
- Without SAM 3 in ComfyUI, placement is as before.
- A piece you have dragged stays where you put it.
- A balloon's tail points at its speaker's head and stops just short of it: under the chin from below, beside the face, or over the head from above. To tell who is who, SAM 3 looks in each panel for the characters its shot names, by their Character Builder gender and the first thing they wear (or their hair). Where it can't tell, the tail goes to the head on the speaker's side. **Aim tail** still sets a tail by hand.

- **Add:** drag a tool onto the art, or click it and then click the page. Type the words in the box that opens and press Enter (Shift+Enter for a new line, Esc to cancel). This works on a picture with no lettering yet.
- **Move:** drag the piece. It can sit anywhere on the page, across a border or in a gutter.
- **Resize:** click a piece to choose it. Drag a side grip to change the width, or drag a corner to change the width and height independently. The opposite side stays in place, and the text rewraps and fits the box as you drag. The tail keeps pointing at the same spot.
- **Turn:** a piece with no tail (a sound effect, a caption) has a round grip under its box. Drag it to turn the piece; it settles level near 0 degrees.
- **Quick style:** click a piece and the row above the page shows its **Font**, **Shape**, **Size**, **Type** (bold, italic), an **Opacity** slider and a **Blend** mode (Multiply, Screen, Overlay and the rest), which mixes the piece with the art under it. Both show on the page at once and stay in **Draw as placed**. **More…** opens the rest of its **Appearance** on the right.
- **Font:** pick it in the row above the page or in the piece's **Appearance** on the right. **Comic Neue** and **Bangers** ship inside the app, so they look the same on any computer; the rest of the list are faces that come with Windows. **Auto** letters a piece in Comic Neue, or Bangers for a sound effect.
- **Reword:** double-click it, or choose it and press **Edit words**.
- **Remove:** choose it and press **Delete** on the bar or the Delete key. Ctrl+Z brings it back.

A tool is greyed when the picture was rendered with that kind of lettering drawn into the art.

### Placement and tails

Open **Lettering** and pick an editable art take from the strip below the page. Drag the lettering itself to move it. Scroll the mouse wheel over it to change its type size. The square sets where a tail attaches to the balloon. The circle sets the tail endpoint and its length. You can also Tab to any of these handles and nudge it with arrow keys. Hold Shift for a larger step. **Reset placement** restores the row's automatic position and tail.

Use **Aim tail** on a speech or thought row in **Lettering**, then click the actual speaker in the panel. This moves the tail tip while preserving the balloon position and reading order. Press Escape to cancel aiming.

**Pin positions** holds the current balloon locations in that panel while you move an item or edit its styling.

### Appearance and styles

The chosen piece's **Appearance** is always open on the right, starting with **Opacity** and **Blend**; use it to set the shape, width and height as percentages of the panel, type size, alignment, type style, and text and fill colors. Use **Plain text** for titles, credits, or unboxed dialogue. Speech and thought tails can be straight, curved, dotted, or hidden. **Tail width** sets the width at the attachment. Leave a size field empty for automatic sizing. **Reset**, beside the **Appearance** heading, restores the defaults for that item.

Choose a built-in style such as **Radio** or **Thought** and press **Apply**. Use **Save as style** to store the current appearance under a name for this comic. To style several items at once, tick **All matching**. The match uses the selected row’s current lettering type and appearance. Applying a style keeps each row’s wording, speaker, and placement. Applied styles stay editable on each row.

For lettering over detailed artwork, set **Outline (px)** and the outline colour in Appearance.

### Draw it: by hand or with a model

The foot of the right side has two cards.

**By hand.** **Draw as placed** saves it as a new full-resolution **Lettered** render beside the original. The words and positions are exactly yours. If a specified size will not fit, the error identifies the lettering row and panel.

**With a model.** **Letter with model** sends the lettered page to an image-edit model in ComfyUI, which redraws your placed lettering as comic lettering with the same words in the same places. If the open render is not yet a Lettered one, it is drawn as placed first. At once the page opens side by side: the version lettered by hand (as you placed it) on the left, and on the right a box that says the model is still lettering, with the run's time. When the run ends the model's version (**Model lettered**) takes the box's place: check every word, because a model can misspell. While a page's art is being made in **Page**, a box over the page says so, with the run's time, until the picture comes.

The line under the buttons names the model. **Use Ideogram 4.6 edit** sets a bundled workflow in one click; it needs the Ideogram 4.6 Dev models that ComfyUI's own "Ideogram 4.6 Dev: Image Edit" template uses, and ComfyUI names any that are missing when the run is sent. To use another edit graph instead, open it in **Workflow** and choose **Use for Lettering**; if it has several **Load Image** nodes, choose the one that receives the page in the Generate panel.

Under **Other model jobs**, **Model places it too** sends the unlettered art and the lettering text and leaves placement to the model. A row's **Placement note for the model**, folded under it, goes into the edit prompt as written. An edit model needs the target named: say which figure by panel and look, which empty area the lettering goes in, and how much of it may be covered. For example: “in the white gap at the top centre, just behind the witch in the top-left panel with the wide hat; her hat brim covers only the first letters of each line, every word stays readable; no box or balloon”. A vague note such as “behind the top witch” gives a different result on every run.

**Remove text** (the orange tile on the Page tab, and a step in Lettering): if the image model drew speech balloons, captions, sound effects or other text, select that render and press **Remove text and balloons**. The edit model takes them all out and paints the art behind them; the answer is a new **Text removed** render, and the one you started from stays. Its words then all wait for the Lettering tab. The list beside it chooses the edit model: **Ideogram 4.6 edit** (comes with PromptWaffle, and is used when none is chosen), any of **Your edit workflows** from the Edit tab that has no mask, or **The workflow open in the Workflow view**. It is the same model Lettering's **With a model** uses. A take the app lettered cannot be sent; pick its art take.

**Lettering style**, on the right in Lettering, is how the letters look on every page of the comic, so pages match. Pick a starting point (Classic comic, Manga, Webcomic, Noir, Children's book, Retro 1960s) and change its words if you like. Lettering models cannot use a font by name: describe the letters by weight, shape and mood (bold, condensed, rounded, rough ink, upper-case), the balloons, and an era or genre. It goes into the made prompt of every page.

**Lettering prompt sent**, folded on the right, is what **Letter with model** sends. Rewrite it there if you like: your words are kept with the page and sent instead, until **Use the made prompt**. If you restructure the layout after an art render, its edit uses the lettering saved with its original panel order.

## Final proof

**Final proof**, after **Edit** in the top bar, shows every page of the comic at once, each with the picture an export would use: the approved or preferred render, or the newest one.

- **Order.** Drag a page onto another to move it there, or pick a page and use **Earlier** and **Later**. Pages named Page N are renumbered to match.
- **Notes.** Pick a page and write under it. A note is for you: it is never drawn on the page and never exported. A page with a note shows a small mark.
- **Approve.** **Approve page** approves the picture shown. **Open page** (or a double-click) goes back to that page in the editor.
- **Book details.** Title, writer, artist, letterer, publisher, series, issue, year, language, genre, age rating, tags, copyright, website, summary and whether pages turn right to left. Language is a tag such as `en`, `ja` or `pt-BR`; leave it empty for English. Tags are words with commas between. The year is written to the book only as four digits. All are optional; with no title the comic's own name is used. They go into the EPUB (creator, contributors, publisher, date, subjects, rights), the CBZ's ComicInfo.xml (Writer, Penciller, Letterer, Publisher, Year, Genre, Tags, AgeRating, Web; the copyright line as Notes) and the PDF (genre and tags as keywords).
- **Words not drawn.** A page whose lettering is placed but not yet drawn on its picture is named above Export book, because the book would have it without words. **Draw the words on them** draws them as Draw as placed does and makes that the page's picture. Words placed for panels moved since the picture was made cannot be drawn on it. Generate the page again, or use Reset panels.
- **Bundle.** Choose a format and **Export book**:
  - **EPUB**: a fixed-layout e-book, one page a screen, for e-readers, phones and tablets.
  - **CBZ**: a comic archive with a `ComicInfo.xml`, so reader apps show the details.
  - **PDF**: one page a sheet at 300 to the inch. Pictures are stored as high-quality JPEG to keep the file small.
  - **Image folder**: numbered pictures in a folder named after the book, made inside the folder you pick. Exporting again replaces the pictures from last time. If that folder holds any other files, the export stops and leaves them alone.

A page that is not approved is exported all the same, and the view says which ones are not. A page with no picture at all stops the export and is named. The **Export draft** and **Export approved** buttons in Start make the same CBZ, with the book details; **Export approved** uses each page's approved picture and stops if a page is not approved.

## Pages, chapters and trash

The **Pages** list on the left shows a render for each page. **New page** copies the layout, characters, their notes, the relationship line, and the art-pass switches. It starts with empty panel text and lettering. **Duplicate page**, beside it, copies everything on the page (layout, shots, lettering, cast and art direction) except its renders, approval and note, and places the copy straight after it. Rename the current page in the **Page** inspector. Use the trash button beside **New page** to delete the selected page. The confirmation names the page; the page and its saved renders go to the comic's trash (**Start ▸ Trash**), where **Put back** restores them. The next page opens after deletion, or the preceding page if you removed the last one.

### Page order and undo

The arrows beside **Pages** move the open page one place earlier or later. The order is kept with the comic and is the order of an export. A new page goes to the end. After a move, pages named **Page N** take the number of their place ("Page 3 — The kitchen" moved first becomes "Page 1 — The kitchen"); pages with other names, such as "Cover", keep them but still count as a place.

The two arrows at the right of the tabs undo and redo changes to the open page: panel moves and splits, shot text, lettering, and the layout. **Ctrl+Z** and **Ctrl+Y** do the same when you are not typing in a text box. The history is kept while the page is open and holds 50 steps. Renaming, moving or deleting a page is not undone.

### Chapters

A page can start a chapter. Select the page and type the title in **Chapter starts here**, under the page name on the **Page** tab. The title then heads that page in the pages list and on its card in the Final proof view. Clear the field to end the chapter there. The title belongs to the page: move the page and the chapter moves with it. **Duplicate page** and **New page** do not copy it.

In a script, put `Chapter: title` on its own line just before the `Page` line it starts on. An exported script writes the same line.

In an exported EPUB the contents list groups the pages under their chapters; pages before the first chapter come under **Opening**. A book with no chapters lists its pages as before. An exported PDF has a bookmark for each chapter, with **Opening** in the same way. CBZ and the image folder do not carry chapters.

### Trash

Deleting a page, a render, a Style Lab test, a saved layout, an earlier Assistant chat or a whole comic moves it to a trash; nothing is removed yet. **Start ▸ Trash…** lists what is there, newest first. **Put back** returns a thing to where it was: a page comes back with its renders and its place in the order. If something else has taken its name since, rename that first. A render can only go back to a page that exists, so put the page back before its render.

**Empty trash…** asks once more, then removes everything in the list for good. The trash is the folder `comics/trash` in the library (and in each comic's own folder for its pages and renders); it takes disk space until it is emptied, and backups leave it out. In a comic other than the Original comic, the list also holds the Original comic's deleted pages and renders, marked "Original comic".

## Where it is kept

In your library's `comics` folder: pages in `comics/pages`, saved layouts in `comics/layouts`, page images and their prompt and seed in `comics/renders`, and the comic style in `comics/comic.json`. Everything saves itself as you type or render.

Backups hold the `comics` folder too, except the page images in `renders`: they are large, so copy that folder yourself if you want them kept. Exporting a CBZ over an existing file replaces it once you confirm in the save dialog.
