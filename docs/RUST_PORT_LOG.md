# Rust port log

NEXT (2026-12-15, Assistant step by step): built and run live (round 9 in docs/AUDIT_2026-12-15_COMIC_RUN.md); open: panel art drawn as two pictures, model reload time with unload on.

Earlier NEXT (2026-12-15, second test pass): he said "Keep testing and looking for issues with tools".
- Seven fixes, listed in the audit file's Second pass section. The big one: `edit_models::graph` fed ConditioningZeroOut at CFG 3.5, so every Krea 2 Raw edit was noise.
- Proven with `$S/krea/try.py`, which re-sends ComfyUI's last Fix graph with one change at a time.
- Uncommitted with the first pass; waiting for his word.
- Then he asked that lettering not hide faces. Done:
  - `comic_lettering::find_faces` (SAM 3, "head:20" at 0.3) → `comic::mask_boxes` → `Render::faces`;
  - it runs when Lettering shows a take, or inside `apply` if not yet done;
  - `comicLabels(..., faces)` avoids them.
- Tails (his next ask): `comic::who_to_find` searches each panel for the cast it names, and `whose_heads` gives each head a name (`Face.who`). The JS tail goes to the speaker's own head.
- Also fixed: the Start page count, and `assistant::send` now returns false on a refusal, so the box keeps the words.
- Third and fourth rounds: Make page skips lettered takes; `comic::test_look` keeps the test subject out of styles; `find_panels` 2 px floor; `fitted_to` takes found panels on one-frame pages. Audit items 11-13.
- Only Stamp is still untried.

NEXT (2026-12-15, audit fixes): he said "Yes, start fixing all of them. Don't run a test until you fixed everything." Every item of docs/AUDIT_2026-12-15_COMIC_RUN.md was fixed or ruled out; that file's Fixes section says how and what was checked live.
- Two fixes came from the one live pass:
  - Replace with two people: the instruction now says where the selected one stands. JS editPrepare returns `side` from the centroid of the selected pixels, and SWAP_WHO is replaced.
  - Final proof: a words_stale warning for words placed on moved panels.
- The seed item was wrong; the renders' seeds differ.
- Not checked live: the Assistant chat moving to the new comic, and the Start page count for an unsaved page.
- Uncommitted; waiting for his word.

NEXT (2026-12-15, Fit to render): he asked for "a tool that could find the new panels after a page generates and then adjust the panels to that". Prototype first ($S/panels/find.py, read-only on his renders): gutter XY-cut found 3/3, 3/3, 5/5, 5/5 (offset bottom row) and missed one 2-panel page whose art crosses the gutter (found 1). Core: find_panels(file) -> (w, h, rects): page colour = median of a 4 px border; a pixel is gutter within 28 grey levels; Gutters::cut trims page colour, then cuts along runs of >97 % blank rows/columns at least 0.4 % of the page long, rows then columns, depth 4; leaves over 1 % of the page are panels. Layout::fitted_to(found, w, h) scales to the layout and gives each frame the found panel it overlaps most (greedy IoU), None unless the counts match. App #comicFitPanelsBtn "Fit to render" beside Reset panels, on the render shown, via store.change (undoable); a count mismatch changes nothing and says how many were found. Test panels_are_found_in_a_page_picture_by_their_gutters_and_the_frames_moved_onto_them. Driven: test Page 2 on Moss render 2: frames 16/521/1027 x 992 moved to 22/19 981 x 489, 22/523 1002 x 489, 22/1027 1002 x 490 (the cat's tail runs past the border to the right edge). Not built: running it by itself after Generate page. On main as PR #129 on his word.

NEXT (2026-12-15, Reset panels): he asked "can we get a reset panels to what they were originally for that page". His pages are mostly "Script layout" (from Import script), not presets, so the name alone cannot rebuild them. Page.original_panels is kept by Page::new and set_layout; Page::original_panels(data) takes it when as many panels as now, else the oldest render's ArtPass layout of the same count and page size, else the preset of the same name; None when nothing differs. #comicResetPanelsBtn beside Snap (Frames and Art) sets layout.panels through store.change (undoable); texts, lettering and panel art stay by index. Driven: test Page 2 panel 2 from 642 back to 493, read from its oldest render. On main as PR #128 on his word.

NEXT (2026-12-15, side grips): he said "still struggling to move the selection boxes with my mouse" after PR #126. Measured: a scripted hand-speed drag ($S/rt/dbg4.mjs, a move every 8 ms) moves the frame on every move with frames under 17 ms; a real mouse drag (computer-use on the test window) moved panel 2's bottom too. So the likely trouble is the target: eight 10 px squares. Now each side of the chosen panel is a 14 px grip along its length (.comic-edge, HANDLES filtered to one-letter dirs, on the Frames sheet and the art overlay) and each square's ::after takes the mouse 6 px around it. Real mouse on panel 2's bottom side away from its square: the frame grew. Not asked yet: on the art, dragging inside a panel moves its art, not the frame (Frames moves frames); if he meant moving whole boxes there, that is next. On main as PR #127 on his word.

NEXT (2026-12-15, snap guides): he said "sometimes the dragging gets hung up on something invisible, not smooth when im resizing edges". The invisible things are the snap lines (Layout::lines: the margins, each other panel's edges and a gutter beyond them, within NEAR = 7 screen px). Now Layout::snapped_on(i, rect, edges) names the lines the dragged edges sit on; PageStore.guides holds them during a drag and guide_lines() draws them pink (.comic-snap-guide) on the Frames sheet and the art overlay; cleared on mouse up/leave. The move handler works on page.peek() and writes the page only when the rect changed (each write redraws the whole Comic view). Driven with a slow scripted drag ($S/rt/dbg2.mjs, 15 ms a step): panel 2 bottom edge caught on the gutter above panel 3, one pink line shown on that edge only. On main as PR #126 on his word.

NEXT (2026-12-15, snap switch; Approve/Edit use the panels' page): he said "the snap lock on page for panels can be hindering ... sometimes i might want to go across another image" and "if i hit approve page then go to edit the new page is not there". His data (comic acc0374f33ae570c, Page 4): panel 2 art made 09:36, no Make page, approved_render = 0000000009 (the whole-page render from 12-14): Approve took `chosen`, the render under the panels, and Edit opened on it. Now: Page.panels_made (render, key); core panels_key (sha of panel_art, layout, panel_blank), made_from_panels, make_page_from_panels (moved from the app's Make page). App page_from_panels(store) makes it when stale, else returns the made one; Make page uses it (says "up to date" when nothing changed), Approve in panel mode approves it, the Edit button makes it and last_comic_render selects it. PageStore.snap; #comicSnapBtn "Snap on/off" beside Frames/Art; off = near 0 (as Alt). Also: on the art the frame drag now measures panels_box itself (it was set into `sheet`, which the Frames sheet could overwrite). drive.mjs drags move before the app has measured the page (scale 0), so they move nothing; a slower scripted drag ($S/rt/dbg.mjs) did. Driven: Approve on Page 2 made render 9 (workflow Panels) and approved it, Edit showed render 9; Snap off, panel 2 bottom across panel 3 (h 493 -> 708). On main as PR #125 on his word.

NEXT (2026-12-15, panel draw size follows the frame): he said "when i change the panel size the panel by panel generation size doesnt scale to match that new size and shape". Cause: Custom (Page.panel_size) was a fixed W x H used as is for every panel; only Panel shape followed the frame. panel_draw_size now always uses the frame's shape; panel_size's larger side is the long side (old saved pairs read the same way), clamped 256-2048, rounded to 16. Custom is now "Set size" with one #comicPanelLong input; #comicPanelSizeNote always shows the drawn size. Core test extended (square frame 1536 x 1536, half-width frame 768 x 1536). Driven: panel 3 at 1024 long side 1024 x 400, frame dragged taller -> 1024 x 416, long side 1536 -> 1536 x 624, Panel shape -> 1616 x 656. On main as PR #124 on his word.

NEXT (2026-12-15, panel art delete, frame handles on the art, narrow card): asked "if i select a panel i generated i should be able to delete it ... select hit del", "let me draw or expand the highlighted panel by grabbing edges or corner", and (screenshot) "some of the text buttons don't fit when assistant is open". comic::delete_panel_try bins the PNG (TrashKind::Render, "Panel N try of <page>"); PanelArtBox delete_try drops it from tries and chooses the newest other try (or none); #comicPanelDeleteTry beside Reset; tutorial.rs keys: Delete on the Art view (comicArtBtn pressed) clicks it, else comicRemovePanelBtn as before. ComicStage: in panel mode the overlay is also the `sheet` the grab measures, and the selected render-panel gets the 8 HANDLES with start(); the old `.comic-render-panel span` badge rule had pinned handles top/left, overridden. Art card CSS: min-width 0, wrapping rows, minmax grids, Custom W x H on its own row. The Art-view hint says to drag a corner or edge in panel mode. Driven: panel 3 bottom edge dragged up (h 493 -> 385), Delete on panel 3 (try 4 to trash, chosen none), card fits beside the open Assistant. On main as PR #123 on his word.

NEXT (2026-12-15, panels on a blank page): he said "if i already generated a page before doing panel to panel i need a way to get a clear page ... sometimes when you generate an entire page it doesnt keep to the true size" (the model's frames do not match the layout's). Page.panel_blank; PanelArtBox row Under: Page render / Blank page; ComicStage shows the white page (layout frames dashed) instead of the render; Make page composes on white at the layout's size. Found while trying it: clicking a panel try panicked (AlreadyBorrowed): `if let Some(..) = panel_try_size(.., page.peek().id(), ..)` kept the peek guard alive through set_art's write; the size is read first now. Driven: Blank page on Page 2, try click, Make page made render 8 at 1024 x 1536 on white. On main as PR #122 on his word.

NEXT (2026-12-15, Page Art card): he sent a screenshot of the Page tab's foot: "needs cleaning and made to look like they all function together, a bit of a disorganized mess". Mockup shown, he said "Yes, build it". ComicGenerateFooter on the Page tab (tiles): the art step is .in-card (column: Art + workflow hint, PanelArtBox, Generate/Cancel, run_note), the tiles follow as the card's lower half with a "Tools for the render shown" head; run_note (applying / run status / page changed) moved under Generate there, still at the foot in Lettering. PanelArtBox: labelled rows (Panel, Size with the drawn size, Fit, Zoom, Tries), long text moved to title, Generate panel full width, All panels / Make page side by side. Seen in the test app in both modes. On main as PR #121 on his word.

NEXT (2026-12-14, Page panel by panel): asked "some people may want to do panel by panel ... maintaining the ability to do full page ... know the dimension of the panel it is generating or allow user to set size of generation and crop or zoom to fit it to the panel"; mockup shown, he said "Yes, build it". Page gains panel_by_panel, panel_art (PanelArt: panel index, tries, chosen (id, w, h), fit Fill/Whole, zoom, dx/dy as share of the frame; PanelArt::place does the fit maths for both the on-screen preview and compose_panels), panel_size (custom, page-wide). panel_draw_size: frame shape at ~1 MP in sixteens, clamped 256-2048. panel_prompt: look, scene, cast, relation, "A single comic panel filling the whole picture: no panel borders, no other panels, no page.", the shot, in-art lettering, art instructions. Tries saved as PNG in comics/renders/<page>/panels/<id>.png by the run's save thread, which also writes them into the page file; GenState.panel_try mirrors that into the open page. generate::generate_panels (batch like Generate all pages); ComicRun.panel sets the canvas size and refuses a workflow without one. PanelArtBox in the footer (switch, chips, Size, Fit, Zoom, tries, Generate panel N / all / Make page from panels); ComicStage draws the chosen art in each frame over the render (or a white page when there is none), drag/wheel on the chosen panel. split/remove shift panel_art; set_layout clears it. Make page composes on the render shown, saves Output::Art with workflow "Panels" and art_pass, selected via last_comic_render. Test panels_drawn_on_their_own_are_sized_placed_and_joined_into_a_page. Driven on old-test Page 2 (MOSS Style Lab): panel 2 drawn at 1456 x 720 for a 992 x 493 frame, dragged and zoomed 150% (saved dx -0.15, zoom 1.5), Make page made render 7 at 1152 x 1728 with panel 2 swapped in. Known: the footer box is tall and pushes the inspector's upper part into its scroll. On main as PR #120 on his word.

NEXT (2026-12-14, Edit Comic style): asked "select a panel i want to re render ... run it on the settings and such we picked at the start of style lab and with a character ... in the fix menu", then "use a panel with multiple panels not 1 page". comfy::style_as_edit turns the adopted StyleSetup (style-lab/active-workflow.json, any family) into an EditWorkflow: new LoadImage, LoadImageMask, VAEEncode (the VAEDecode's vae), SetLatentNoiseMask in place of the sampler's latent_image; EditWorkflow::filled then sets denoise = Strength and the prompt at default_target. Id COMIC_STYLE_ID ("comic-style") rides the Model::Mine path (edit.mine), offered under "This comic" only when the file exists. comic_style_words: typed words, else the shot (page.texts[i]) of Selection.panel or the panel holding the selection's middle; plus the Character's name and comic::look; plus page style_override or comic style. Fix enabled with an empty box in this mode. Test a_style_lab_workflow_becomes_a_redraw_of_the_selection. Driven on old-test (Purrfect Appetite given cf136f168c7ac459's MOSS Style Lab: moss sft int8 + Wetside style + Kromoss 8-step LoRAs, 30 steps cfg 3): Page 2 (3 panels), Panel tool on the middle panel, box empty, Strength 70%: 1 answer in 18 s, cat at microwave redrawn in the panel only. On main as PR #119 on his word.

NEXT (2026-12-14, Assistant looks at the page): asked "when using vision it needs to be able to look at the page currently displayed in page, i dont need to see its thinking ... look at the page and fix any images from the original prompt" and "when its done writing it should unload until needed again". The Check task already sent a picture but the preferred render, not the one on screen, and was told not to rewrite. Now: Assistant.shown (page id, render id) is set by ComicWorkspace from the render shown; a "Show it the page" checkbox (auto-ticked by look/see/picture/image/render/drawn/art in the draft) sends open_render(shown) with the message and makes it a revision of the open page plus assistant::look_note (list what is off, then rewrite the shots). Replies now show notes_beside_script (text outside the fences, ** stripped) above the script: the model's "what's off" list had been hidden. without_thinking drops everything before a lone </think> (templates that open the thinking themselves). settings.unload now also unloads after every answer (spawned after the turn is pushed). Driven with LM Studio qwen4-35b-a3b-uncensored (vision) on the test copy: Page 4 Edited art 2 (orange-haired man) vs shot "young woman, long black hair, green dress": it listed gender, hair, clothing, expression, gave the page with Apply to page; model was unloaded afterwards. A first try failed "failed to process mtmd chunk": he had another LM Studio instance open. The test copy's assistant settings now point at that model with unload on. On main as PR #118 on his word.

NEXT (2026-12-14, Edit Stamp/Clean up, lettering style, Lettering approve, Pages import): asked "stamp and eraser tools for cleaning up images with appropriate size sliders and choosing what to stamp maybe also a cleanup function"; "set our default lettering style ... consistent page to page"; "in lettering there is no approve"; "in page i cant import a prompt". Eraser already existed (Paint group, E): it got Softness and the size slider. Stamp (K) copies from the Alt+clicked spot at a fixed offset (aligned, as Photoshop), onto the chosen layer, from the page as seen or the chosen layer (Sample select). First build had the offset sign backwards (copied from the opposite side); fixed and driven: hand and hair copied along the stroke. Clean up (J) makes the stroke the selection and runs Remove (instruction model) with "the stray marks, specks, smudges and blemishes" unless the Fix prompt has words; driven with Ideogram 4.6: 1 answer in 34 s. Size is now a range (editBrush, 2-400) with [ and ]; Softness (editSoft) blurs the stroke mask. Ideogram docs: no font names, describe weight/shape/mood and genre/era, quote the words; so Comic.lettering_style (comic.json) with six starting points (generate::LETTERING_STYLES) goes into polish_prompt in place of the fixed style phrase; a page's own lettering prompt still wins. Approve in Lettering: the footer's approve filter dropped !lettering_preview(); driven: "Approved · reopen". Pages head has comicImportScriptBtn (file-plus) opening ImportScript. drive.mjs gained drag:x1,y1,x2,y2[,alt] (real CDP mouse). Edit's step tile showed 142/8192 during Ideogram (a non-sampler node's progress). Also: Lettering hid the Review step by CSS (.comic-review-step in the lettering display:none list), removed; Lettering style moved out of the folded Lettering prompt sent. He hit "Not importable: Line 9 — Use a speaker or Caption..." in the Assistant: line 9 was `Kenna [laughter]:` (a delivery note); comic_script::lettering refused any unknown [tag]. Now unknown tags are passed over; an unclosed [ still refuses. Test a_delivery_note_in_brackets_is_passed_over; the old test that wanted `Lan [loud]:` refused now checks `Lan [loud: Hi`. On main as PR #117 on his word.

NEXT (2026-12-14, step progress): he asked for "1/12 or 20/30 depending on number of steps ... instead of a timer". ComfyUI sends progress only over /ws to the client_id that queued the run; the webview cannot be the client (ComfyUI's origin check refused our iframe), so generate::StepWatch opens it from Rust with tungstenite 0.28 (already in Cargo.lock through another crate; default-features off, handshake only), one random client id per run (was the shared "promptwaffle"), a thread with a 500 ms read timeout, stopped on drop. queue_prompt status "Generating… step N of M (P%)", seconds until the first step; comic_edit run_graph sets EditState.steps, shown on the answer-being-made tile as N/M. https addresses: no socket, seconds as before. Driven: Page 4 generate showed step 3, 13, 19, 25 of 30; Edit Fix (Krea 2) tile showed 3/28 .. 25/28. On main as PR #116 on his word.

NEXT (2026-12-14, Edit Use this one): he said "i make changes in edit that page im happy with needs a clear button to say use this one because when i move to lettering it only shows original image not the one i prefer after editing". Cause: Make take saved a new take but left preferred_render on the original, and Lettering opens on the preferred take. #editUseThisBtn (green, after Deselect in EditOptions): with visible layers make_take_then(prefer=true), else the open take; both set Gen.prefer_comic_render, which ComicWorkspace's effect applies to the open page (preferred_render, render_choice, save_page). Driven on old-test Page 4: preferred went 1 -> 2 ("Edited art 2 · Preferred"), Lettering showed render 2. On main as PR #116 on his word.

NEXT (2026-12-14, characters in subfolders): after the New folder button (still uncommitted) he said "if i move a character into their own snippets folder under characters when i go to set it on the right hand menu for an image to give to character the character no longer shows up". Cause: characters::load_reporting read only snippets/characters/*.json. Now walks every folder under it except the top images/; in a subfolder a JSON without type "character" is passed over (plain notes beside it); filePath keeps the subfolder so a save stays there. Test a_character_moved_into_a_folder_is_still_read. Driven: Cat moved to characters/Cat/ in old-test, shows in Character Builder; Give to a character uses the same load (not clicked, no generated shot). On main as PR #116 on his word.

NEXT (2026-12-14, top-level snippet folder): he said "cant easily make a new top level snippet folder" (it was only in the ⋯ menu). sidebar.rs: the Snippets tree heading now holds #newTopFolderBtn "New folder", opening Modal::NewFolder (creates at the top level). The heading shows only when boards are listed and there is no search, as before; the ⋯ menu item stays. Driven: made "Top test" at the snippets root in old-test. On main as PR #116 on his word.

NEXT (2026-12-14, Page tab art tiles): with the Edit-before-Lettering move still uncommitted, he said the Page tab tools ("Prompt and run", "Replace characters with Ideogram", Remove text, Approve) are "a bit hidden not easy to glance ... maybe color buttons"; mockup shown, he said "Yes, build tiles". ComicGenerateFooter: art_tool signal, tiles = !lettering_preview(); .comic-art-tiles with #comicTile-run/swap/remove (toggle a box) and #comicTile-approve (toggle_approve Callback, shared with #comicApproveRender); run details and CharacterSwapTools (new open: Option<bool> prop; empty-cast note when open) get open from the tile and .comic-tool-box (summary hidden); Remove step and Review step only in Lettering or when picked. Colours blue/purple/orange/green as in the mockup. Driven: four tiles with hints, Remove and Run boxes open alone, swap shows the no-cast note, Approve tile approves and reopens Page 4, Lettering shows no tiles and its old steps. On main as PR #115 on his word.

NEXT (2026-12-14, Edit tab before Lettering): he said "i think we need to move edit tab before the lettering tab". Swapped the two buttons in comic.rs comic-view-toggle (order now Start, Style Lab, Page, Edit, Lettering, Final proof); tour has no Edit step (its Lettering step finds the button by id). README tab list, wiki Comic-Pages tab list, CHANGELOG. On main as PR #115 on his word.

NEXT (2026-12-14, up to 4 reference pictures per character, ears/tail, page Cast note to the Assistant): he said "id like the ability to set upto 4 refrence images into a character that way we might have different scenes we need to change how they look outfits etc" and "make sure the other workflows that use this feature can see them all". Plan: keep imagePath1 = display (profile) picture, imagePath2 = reference 1 (old sheet, so old characters keep theirs), imagePath3..5 = references 2-4, imageName2..5 = their names (default "Reference N"). core characters: Character::references() / reference_file(slot); reference_sheet_file = first reference present; ImageRole::Reference(slot); save() takes 5 picked; duplicate copies 1..=5. Every user picks any reference: Character Builder (4 slots with names), Edit Replace with character (Picture: display or any reference), Edit Reference picture from a character, Page tab character swap (CharacterReplacement.picture slot, serde default = first), Generate Give to a character (profile picture, a reference slot, or a new one).
Same batch, his later words: "also the assistant while writing if we have a character selected on a page under cast it should take that as the characters description if the user has placed one there also on character builder there needs to be a place for tail and ears". All done: core Character::references/reference_file/reference_name, REFERENCE_SLOTS [2,3,4,5], ImageRole::Reference(slot), save() takes &[Option<Picked>] (5 slots), duplicate copies 1..=5; Builder shows display + filled refs + one empty slot, name box writes imageName<n> (dirty() counts renames), Remove also drops the name; Edit Replace Picture select #editSwapPicture (refs by name then display), Edit Reference #editReferenceCharacter optgroups "<id>:<slot>"; Page tab swap With = optgroups, CharacterReplacement.picture (serde default 0 = first ref); Give to a character: Profile picture / In place of <name> / New reference picture. FIELDS 12 with ears, tail last (index 10, 11); prompt puts them after eyes; comic::look includes them. Assistant: assistant::page_cast_note from every page of the active comic with a Cast note, appended to the write instructions in the Comic view. Also fixed .comic-edit-more .comic-input flex: none (select was 160 px tall, old). Driven on old-test: Builder shows Reference picture 1-3 with names, Ears/Tail inputs; Edit Picture list "Character sheet, Park outfit, Display picture", switching to Park outfit loads it; Reference list shows every picture, Park outfit becomes the reference; Page 4 Cast note "winter coat, red scarf, wool hat" for Cat -> Assistant wrote "A cat wearing a winter coat, red scarf, and wool hat". Not driven: Page tab swap With list (no page with a render and a cast in old-test), Give to a character (no generated shot). 284 tests. On main as PR #114 on his word.

NEXT (2026-12-14, Replace with character keeps expression + Prompt sent): he said "when using the replace character it tend to make the replacing character not in the same pose or facial expression looking direction ... also a way to see the prompt being sent if we need to edit it". A/B straight on ComfyUI (scratchpad swap/ab.py, Ideogram 4.6 edit graph with node 70 ref, crop of the park page 4 woman waving and smiling, Daisy 1 sheet as image 2): old swap_instruction gave the sheet's blank neutral face on 2 of 2 seeds; image-1-first words naming mouth/eyebrows/eye openness/gaze and "its calm reference views are not the expression to draw" kept the smile on 3 of 3 (v4), pose kept, clothes switched 2 of 3 (seed 11 kept the dress in every wording). Character-first wording (v3) lost the smile again: order matters. swap_instruction now v4. Swap.custom: Option<String>, textarea #editSwapPromptText in details #editSwapPrompt shows custom or the built instruction (live with the box words); plan() sends custom when non-empty; "Use the made prompt" clears; swap_pick clears. Driven: edited prompt with a marker word, Select all, Replace with Daisy 1 -> marker in tries.json, answer in 63 s kept the wave and a smile. Page tab CharacterSwapTools (character_swap_prompt, several people) not changed. On main as PR #113 on his word.

NEXT (2026-12-14, Remove text + Assistant Resend): he said "the assistant needs a resend button, in lettering and page tabs we need an edit button that removes all text and texts balloons if the generation makes them, if user wants can use whatever edit workflow ... default ideogram4.6". Resend: assistant.rs resend() drains the last Turn::User and everything after, then send() with its text; #assistantResendBtn when not busy and a user turn exists. Remove text: the old Clean art (Lettering > Other model jobs, CleanArt output, only renders with cleanup_pass = art made with text/sfx off, needed a lettering workflow) is replaced by .comic-remove-step in the shared comic footer (hidden in layout view), #comicRemoveText for any render but LetteringEdit/Overlay, Render::text_removal_pass (pass with text/sfx off, None for imported), generate::remove_text (uses the lettering workflow, else sets bundled Ideogram 4.6 edit first after checking its models), select #comicRemoveTextModel: ideogram / mine-<EditWorkflow id> (mask()==None, adopt_lettering) / open (use_open_workflow Lettering). Take label "Text removed". Driven on old-test Purrfect Appetite page 2: Ideogram removed EPIC MEAL TIME and YOK SGEED, art kept, new render; Lettering tab shows the block; Resend replaced the page-7 answer with a new one. On main as PR #112 on his word.

NEXT (2026-12-14, Generate out of the toolbar): he said "when i go to comics generate follows when it should not", then "you can remove it from the top". Cause: on the board GeneratePanel shows whatever gen.open is, so the toolbar button (or any run) left gen.open true unseen, and Comic shows the panel when gen.open. ViewSwitch now sets gen.open=false on entering Comic; GenerateButton (#generateToggleBtn) removed from board_markup and generate.rs with its narrow-toolbar CSS; board tour step 10 points at #generatePanel with new words. Still opens: Workflow view "Use for Generate" (#workflowUseForGenerateBtn), Comic "Choose another"/"other" workflow pick. ComfyUI light stays in the panel (use_status_lights polls on its own). Driven on old-test: board panel yes, button gone, Comic panel no, back on board panel yes. On main as PR #111 on his word.

NEXT (2026-12-14, reference remove + Give to a character): he said "cant remove refrence images ... on prompts when generating images i have no way to assign the image to a character as a profile pic or as a refrence image". Measured on old-test: the toolbar thumb is 44x44, its .controls-overlay (inset auto 2px 2px auto) was 0x0 at the corner and the older .controls-overlay button:first-child/last-child rules kept the buttons position:absolute, so Expand/Remove landed at x 1650, past the section edge 1648, and overflow:hidden cut them off. CSS: buttons position:static in the overlay row, overlay background none; now inside (1603/1625, y 34, 20x20); Remove clicked at its spot took the board from 1 picture to 0. AssignShotImage existed since b244920 but was the last button, far below the settings; now first and full width, labelled "Give to a character", role option "Profile picture" (ImageRole::Display; role_words in generate.rs), button "Save profile picture"; WorkflowEditor open: !basics_elsewhere (folded in the Generate panel). Driven: generated, gave it to Daisy 1 as profile picture -> imagePath1 = assigned_2adobgiy0.png. On main as PR #110 on his word.

NEXT (2026-12-14, base models only in git): he said "in the git only provide the base checkpoint workflows none of the others ... for general public only provide the base ones". Checked: every workflow file in git (app/assets/*.json, workflows/comic/*.json) already names only base files (Ideogram 4.6, Moss SFT, FIBO 2 Edit Turbo, SAM 3.1); the Style Lab / Generate model list is built at run time from each user's ComfyUI, nothing per checkpoint is stored. His fine-tunes were only in edit_models.rs: DEFAULT_FILE (MoonMaster Krea2 Turbo) -> krea2_turbo_fp8_scaled.safetensors (base, ComfyUI template name; missing -> first Krea 2 installed, his saved editModel kept), the "kroma" pattern dropped, test names switched to base files. git grep for his fine-tune names in app/core/comfyui-node/workflows now finds none (the archive design doc and this log still mention MoonMaster as history). On main as PR #110 on his word.

NEXT (2026-12-14, Generate Workflow list): he said "you forgot the workflow selector like in style lab". The Change <details> (bundled buttons, two selects, last-run and open-workflow buttons) is now one select#generateWorkflowPick inside label.generate-field: first option (disabled, selected) = workflow_label + node count, then bundled-N, model-N in optgroups per family, style-<id> under Saved styles, open/last under From ComfyUI. Old .generate-workflow CSS removed; ids generateUseBundledN/generateUseLastBtn/generateUseOpenBtn/generateModelPick/generateStylePick gone (nothing else referenced them). In every view, not only the board. Driven on old-test: list shows 9 groups, picking the saved style "Moss kitchen, green" loads it (first line "Moss kitchen, green · 15 nodes"). On main as PR #109 on his word.

NEXT (2026-12-14, Generate panel on Prompts): he said "make the generate tab permanent on prompts tabs and give it all the options as in the comic style maker". GeneratePanel shows on the board when gen.open OR the Assistant panel is not open (they share the right side; Assistant shows only while gen.open is false, so no loop), no close button on the board. Change gains #generateModelPick (edit_models::installed minus FIBO 2 Edit -> art_graph -> adopt, target 5/value) and #generateStylePick (style_library setup -> adopt + target + seed mode). On the board WorkflowEditor (Style Lab's) with new prop basics_elsewhere (hides its prompt/seed/size, the panel has its own); on_change saves the graph with comfy::save_workflow. .generate-run sticky bottom -14px so the scrolled settings do not show in the panel's bottom padding. Driven on old-test: panel there with no close, 26 models / 3 styles listed, Anima picked -> 896x1344, Add a LoRA shown, Generate made a picture in 11 s. On main as PR #108 on his word.

NEXT (2026-12-14, Saved styles): he said "style lab needs a way to save styles as well with a place to browse and choose ones we have made or import, similar to how lora manager does recipes". Core pw_core::style_library: library at <app data>/style-library, laid out as a comic (comics/styles/<id>/{style.json,cover.png}) so comic::bin/trash/restore keep deleted ones (TrashKind::Style). Style = name, prompt, StyleSetup, saved. Export = the cover PNG with the style JSON in a tEXt chunk "promptwaffle-style" (chunk parser and writer by hand, crc32fast added as a direct dep; it was already in the lock); import reads that chunk, else ComfyUI's "prompt" chunk (API graph; prompt from a node titled Prompt, else the longest text typed into a *TextEncode*; seed from seed/noise_seed). Asset route /comic-render/style-library/<id> (before the page pattern, same part count). App app/src/style_library.rs StyleLibrary grid in the picture area; Save style in a "Saved styles" fieldset on the right. Decided: Save takes the CHOSEN TEST's own setup.json and prompt (first try saved the current right-hand setup, so a Moss cover got Anima settings), falling back to the current setup without cover. Driven on old-test: save two, delete -> Deleted styles -> Put back, Use loads Moss with 2 LoRAs and the prompt. He then asked to name/rename styles: style_library::rename + pencil on each card / double-click the name, inline input (Enter keeps, Escape leaves, blur keeps); driven: renamed to "Moss kitchen, green". Not driven: Import…/Export… file dialogs (covered by core tests style_library.rs: export->import round trip, ComfyUI tEXt import). On main as PR #107 on his word.

NEXT (2026-12-14, Style Lab model list): he said "in style lab we need to add whatever other models I have on my system so krea2/anima/etc just the bases along with what's needed to run images with the lora manager". Reused edit_models FAMILIES (Edit tab's tuned table): edit_models::art_graph(address, file) builds a t2i graph with the bundled ids (5 Prompt, 30/31 Page width/height, 1 UNETLoader so the LoRA picker chains LoraLoaderModelOnly), EmptyFlux2LatentImage for flux2-VAE families else EmptyLatentImage, Anima prefix through a StringConcatenate "Quality words" node, per-family 2:3 size (Krea/FIBO 832x1248, Anima 896x1344, Qwen 1344x2016, H3 2048x3072, rest 1024x1536). Style Lab Workflow list: optgroups per family from edit_models::installed (FIBO 2 Edit left out). Run for real on ComfyUI, seed 12345, cat-in-kitchen prompt: Anima WAI-ANIMA1, Qwen 2.1 int8, Klein bf16, FIBO 2 dev, H3 2048x3072 all good; Krea2 raw at 8 steps CFG 1 = pale sketch, at 28/3.5 with ConditioningZeroOut negative = speckled; with an empty CLIPTextEncode negative = good. So sampling(): krea2_raw -> 28/3.5, and any CFG>1 graph uses a text negative (also in Edit's graph). In the app (old-test, Bedroom): picked Anima, test made, Add a LoRA shown. On main as PR #107 on his word.

NEXT (2026-12-14, Style Lab delete + compare): he said "the style lab needs a way to delete images and also a way to compare, both a side by side option and a slider option". Core: TrashKind::StyleTest and comic::delete_style_test(comic_data, page, id) bin "style-lab/comics/renders/<page>/<id>" into the COMIC's trash (restore allows that prefix only for StyleTest), so Start ▸ Trash lists it; comic::render_size reads the picture header. App: #styleCompareBtn and #styleDeleteTest (red confirm) under the chosen test; #styleCompare with #styleCompareSide/#styleCompareSlider/#styleCompareStop; while comparing a thumbnail click sets the right side (dashed outline). Slider: .style-wipe container-type size, frame sized min(100cqw, 100cqh*w/h) with the left test's aspect, right under, left clipped by inset(), invisible range input (#styleWipe) over it. First try put the line across the whole area (letterbox) and then the picture overflowed; fixed with the measured frame. Checked on old-test (Bedroom Temptation, 2 real Moss tests): side by side, slider at 35% on the picture, delete -> trash "Style test" -> Put back -> 2 tests. Test a_style_lab_test_goes_to_the_comic_trash_and_comes_back. On main as PR #106 on his word.

NEXT (2026-12-14, Style Lab making box): he said "like we did with lettering and page, in style we need the image appearance area to show when it's generating an image". StyleLab shows #styleMaking (the .comic-stage-making box and card, same as Page) over .comic-style-viewer (now position: relative) while gen.busy() and gen.comic_page is this comic's Style Lab test page, so another run does not show it. Checked live on old-test (The Bedroom Temptation, Moss workflow, local ComfyUI): box with "Generating… 2 s" on Generate test, gone after ~30 s with the picture shown. On main as PR #105 on his word.

NEXT (2026-12-14, page size tiles + more book details): he said "for page setup in the start instead of having a drop down menu just show visible examples they can click on, also an option for custom size, give more metadata options". Page setup: #comicStartFormats tiles (data-format), each a box drawn to the page shape inside 64x48, plus Custom with #comicStartWidth/#comicStartHeight (rounded to 8, clamped 256-4096 on Apply). Book (core comic.rs) gained artist, letterer, publisher, year, genre, tags, age_rating (AGE_RATINGS, ComicInfo values), rights, website (all serde-skipped when empty, so old comic.json files read as before). Exports: ComicInfo in schema order (Notes=rights, Year only 4 digits, Penciller, Letterer, Publisher, Genre, Tags, Web, AgeRating); EPUB dc:contributor with marc:relators role (ill/ctb), dc:publisher, dc:date, dc:subject per genre/tag, dc:rights; PDF /Keywords. BookDetails is a two-column grid (Final proof and Start). Checked on old-test: Custom 1001x1400 -> 1000x1400 on all 6 Purrfect pages and back to Comic page; book fields saved to comic.json. Export test extended; 277 pass. On main as PR #104 on his word.

NEXT (2026-12-14, Assistant comic list stale): he said "in start when i click new comic and make one then go to assistant ... the new comic is not there it doesnt update". The projects memo read only open() and ui.data. Now it also reads a memo of chat_comic (a new, imported or deleted comic switches to another, so it changes) and a relist signal bumped on the select's focus and mousedown (a rename keeps the same comic). Checked on old-test: new -> listed and chosen, rename -> new title after a press, delete -> gone. On main as PR #103 on his word.

NEXT (2026-12-14, Assistant comic picker): he said "in assistant we need a way to assign what comic he is working on or in". The Assistant already followed the Comic view's open comic (follow_comic; chat in comics/assistant-chat.json) but nothing on the panel said which. Added select#assistantComic above Task: "None (Prompts board)" + every comic (comic_projects::list); work_in() sets the active comic, ui.open_comic, Comic view on, and keeps the panel open (on the board it closes Generate, which shares the side). Disabled while an answer is written (follow_comic would stop it). Checked on old-test: Comic -> board -> Step Sibling -> Purrfect, rail and chat follow (Purrfect's chat came back). Then he said "the assistant lets remove style, we can set that in style lab just make sure it carries into the comic": select#assistantLook and Assistant.look removed (and looks()); send() now passes the working comic's comic.style (chat_comic -> load_comic) to library_note, reworded "This comic's look, set in its Style Lab. Write shots that suit it..."; nothing on the Prompts board. Carry: pages added to a comic are drawn with its comic.style (Page::prompt); a new comic from a script gets the script Style line as comic.style (create_with_pages). 277 pass. On main as PR #102 on his word.

NEXT (2026-12-14, Start Comics card audit): he said "audit and improve the layout on the comic section, delete can go next to open". Found: delete far away in More; rows gave only the name; Import images (adds to the OPEN comic) sat under Comics as if it made one; three equal buttons wrapped; each row was one button so nothing could sit in it. Done: rows are div.comic-start-row with the open button (name + page count from comic::pages) and, on the open row, "Open" and #comicDeleteProject (bin, not on the Original comic); Import images moved to This comic as "Add pictures as pages…"; New comic is primary; hint dropped. Checked on old-test: rows all 46px, bin opens the red confirm, Cancel closes it. On main as PR #101 on his word.

NEXT (2026-12-14, Start tab): he said "lets add a new tab infront of style thats some sort of starting page ... make new comic, setup page settings, page size, meta data, etc", then "i just think the drop down menu is to confusing", then "make sure when they switch to comic they land on start". Built: #comicStartBtn first in the Comic tabs (ui.comic_start, kept when another comic opens; generate.rs show() sets it when the Comic view is entered from another view; Escape leaves it). The Comic ▾ dropdown and the bin beside it are gone; the rail keeps only the #comicProject picker. ComicMenu with start: true renders section#comicStart in three columns: Comics (list, New comic, Import script, Import images) + More (tour, Trash, red Delete comic); This comic (Rename, ComicPageSetup) + Make and export (Generate all pages, Export draft/approved); Book details (BookDetails, moved out of comic_proof.rs and shared with Final proof). Page setup says what sizes the pages are now and Apply to every page (confirm) runs new core comic::change_every_page with layout.on_page + rtl; only changed pages are written. Tour step 1 now points at Start. Also fixed: Rename did not redraw the title (the title list is read when the renaming box closes). Checked on old-test via drive.mjs: Purrfect Appetite all 6 pages to Square and back to Comic page (files 1024x1024 then 1024x1536), New comic, Rename, Import script dialog, Delete comic (to trash), Prompts -> Comic lands on Start. 277 tests pass (new every_page_takes_one_size_and_reading_direction). Not clicked by hand. On main as PR #100 on his word.

NEXT (2026-12-14, delete comic): he said "i can create new comics, but i cant delete entire comics, this should have a red are you sure warning". Delete comic... already existed, last item of the small Comic menu (greyed on the Original comic); his library (read only): Original comic (0 pages) and The Horizon's Whisper (open), so he most likely did not see it. Added a bin beside Comic ▾ (comicDeleteQuick, disabled on Original), both calling one ask_delete; the message now says "Are you sure? ... all N pages ...". ConfirmModal shows any danger confirm's message in a red .confirm-danger box with a warning sign (every delete, not only comics). Run on old-test: bin -> red confirm -> Delete comic -> switched to Original comic, folder gone; Comic > Trash > Put back -> back with 6 pages. The red box first had a 4 px left stripe; the design hook flagged it (side-tab), removed. On main as PR #99 on his word.

NEXT (2026-12-14, delete earlier chats): he said "we added chat history also ability to choose or make new chats but no way to delete older chats". A bin beside each Earlier chats row moves the file to the comic's trash (new TrashKind::Chat; core comic::delete_assistant_chat takes only a digits.json name, so nothing outside comics/assistant-chats); Comic > Trash lists it as "Chat" with its first words, Put back restores it, and the restored callback redraws the Assistant (the list is read when drawn; without that it stayed empty until another change). Test an_earlier_assistant_chat_goes_to_the_trash_and_comes_back. Run on old-test: delete -> trash entry -> Put back -> same bytes, listed again. On main as PR #98 on his word.

NEXT (2026-12-13, cleanup): he asked "the git needs a major clean up ... do a full audit of the git, readme and wiki"; audit in docs/CLEANUP_AUDIT_2026-12-13.md; he said "Yes, all of it". DONE before commit: 9 agent worktrees (.claude/worktrees/agent-*, about 57 GB of build folders, all 0 commits ahead of origin/main, none dirty) removed with their branches, and layout-fixes; local main fast-forwarded. GitHub: release 1.5.1 (no files) deleted, tags v1.2.3-v1.2.6, v1.3.0, 1.5.1 deleted; kept v1-electron-final and v2.1.0. Repo: scripts/build-rust-installer.js, package.json build block and electron-builder/prettier, .prettierrc, .prettierignore, .git-blame-ignore-revs removed (STATUS's "installer script stays for that day" was his 12-11 line; his 12-13 yes overrides, the files are in history). Nine docs moved to docs/archive; DESIGN.md kept at root (the impeccable tooling reads it there). Wiki: Comic Pages reordered by tab (Start, Style Lab, Page, Lettering, Final proof, pages/chapters/trash), Edit split out to Comic-Edit.md; stale names fixed (Output inspector, Panel tab, Render tab, Reset appearance, Apply to matching rows, Step 2 Lettering); 1.x Send to ComfyUI paragraph dropped. The More... tooltip said "in the Panel tab"; now "in Appearance on the right". README: Comic bullet split per tab, Assistant and Comic Edit in the guide list. Pictures v2-main-window (fresh starter library) and v2-comic (test copy's cat comic, Lettering tab; its test opacity/blend reset) retaken at 1616x1039; Generate light is red because ComfyUI was off. On main as PR #97 on his word.

NEXT (2026-12-13, on his ask "when sam selects something can it not just outline but also highlight… a tool… replace with character… select a character from my database… refrence image… maintaining there pose… some options"): selection wash (violet 75/255 inside, off while previewing an answer); Kind::Character (persisted as character flag on tries and recipes; Redo keeps the built instruction, recognised by SWAP_LEAD) with EditState.swap (character, sheet or display picture, keep clothes); runs on the instruction model (Ideogram; FIBO; a workflow of his with a reference input and no mask). Run for real on old-test: By words "cat" panel 3, Replace with Cat (reference sheet) -> Ideogram answer in 20 s, his outfit right, but drawn standing front-on like the sheet: a cat's pose cannot carry to a person, so pose-keeping is untested on a person. Then, on his word "run the replace test with a person to person": made Page 3 — Park (seated waving woman, Moss) on old-test; Replace with Cat kept the pose (seated, legs crossed, waving) and the outfit, but a band of her hair and her shoe stayed: editPrepare capped the square at min(w,h)=1152 < the 1340 px selection, so top and bottom never went to the model. Square now up to max(w,h), grey and unmasked past the page. Rerun: clean. Also on his ask "a slider i can expand the outer edges in or out… a description of what strength, and feather do… it didnt select everything": Edge slider (-60..60 px, editEdge from the base selection, one undo step), Character runs widen the selection by 2.5% of the long side, Strength/Feather/Edge explained. Found: after one restart the layer list showed empty and the next keep overwrote layer-0001.png (not reproduced on the next two restarts); next_layer_id now skips layer files on disk; "Character " counted in run numbering. His screenshots: opening the Assistant in Edit drew the layers ~170 px right of the page; ResizeObserver watched only the image, which moved without resizing; now also watches the layer's parent (checked: img and layer both at 315 px with Assistant open). On main as PR #86 on his word. Then his report "in page tab the by hand and with model that go in lettering are in there": .comic-letter-choice { display: grid !important } (PR #84) beat the Page-tab hide rule; hide rule now !important (checked: render view none,none; lettering view grid,grid). On main as PR #87 on his word. Then his report (screenshot of a tall selection): "the generated change gets cut off at top bottom and sides of screen… allow people to drag" and "trying to drag the slider… it tries to move whole section". Strip (EditReel) went "above" a selection starting at the page top, off the view; now above only if y > 0.1, else inside the page foot; wrapped in .comic-edit-reel-move with a grip (pointer drag, translate, clamped to the nearest non-visible-overflow ancestor; MutationObserver re-clamps). Layer rows: pointerdown on an input/select/button sets row.draggable=false until pointerup. Checked by script: strip 814-888 in page 186-898, drag moves it, far drag stops at view top; slider held -> draggable false, after -> true. Not tried with a real mouse. On main as PR #88 on his word. Then "our right panels are getting all screwy … words in this section for page when page is more about layout": inventory and proposal in docs/COMIC_PANELS_RETHINK_2026-12-13.md; his answers: words Lettering only, Look/workflow Style Lab only, Approve in Page and Final proof, Cast per page. Built: Page Words removed (ComicLettering words_only prop now unused), Look fold -> Look line (opens Style Lab) + Scene fold, page style override shown only when set, Page Prompt sent without lettering prompt, Lettering Add words to panel N, draw cards side by side at the foot (descriptions hidden there). Also his "wildcard studio doesn't need to show up in comic": button hidden when comic_view. Not done: Lettering's Prompt sent still shows the page prompt too; Page 1 layout/art mismatch (1 panel vs 3-panel art) left as is. 273 tests pass. On main as PR #89 on his word. Then "can the assistant's chat stay for each comic so if i close or agent gets shut down … that chat follows the comic": Turn/Reply serde; chat saved to <comic data>/comics/assistant-chat.json (Store::write_file), loaded by follow_comic from ComicView's effect on (comic_view, project); Prompts board chat kept in memory (board_turns) while a comic's shows; switching halts a running answer; New chat (empty turns) deletes the file. Checked on old-test: sent one message (2 turns saved), restart -> chat back; Original comic shows none; back to Purrfect Appetite shows it. On main as PR #90 on his word. Then "is there a way to start a new chat or open a different comic conversation" -> his "Yes, keep old chats": New chat and Task change go through new_chat(): a comic's non-empty chat is written to comics/assistant-chats/<millis>.json first (if that fails the chat stays); Earlier chats (details above the turns) lists them newest first; opening one sets the shown chat aside and moves the earlier file back as the current chat. Checked on old-test: New chat -> current file gone, 1 file in assistant-chats, list shows "A one-page comic: the cat finds a fish…· 2 messages"; opening it -> chat back, folder empty. On main as PR #91 on his word. Then "when i click letter with model … blank render on the left and the original on right but it doesnt replace … should show the setup image … on the left and when the render is done it should be on the right … indicator showing its still rendering", and "do the same generation effect on the page tab". Cause: the completion effect in Lettering selects only editable takes, and a LetteringEdit take is not, so the compare's right side stayed the old render. Now PageStore.letter_wait = the placed take while the model runs (cleared when gen.busy goes true->false); compared = (placed, None) shows a waiting box; while comparing, a finished take is selected whatever it is. Page: ComicStage making = gen status while this page's run is busy (not in Lettering/Edit). Labels: "Lettered by hand" / "Model lettered". Checked on old-test: Page 2 Letter with model -> left Lettered 3 (1152 px), right waiting; after ~40 s right = the model's take. Page 3 Generate page -> box shown with time; he stopped ComfyUI mid-run (other work slowing it) -> box gone, status "Could not reach ComfyUI". On main as PR #92 on his word. Then "i used agent to make a new page the review import it has 2 panels, i tell it to add page it shows only one panel the script doesnt update the new page diagram". Reproduced on old-test: Review and import a 1-page 2-panel script into the open comic (Page 3, 1 panel, open) -> Page 4 made with 2 panels, but the view stayed on Page 3. Also the dialog's "Add page" button appends a blank 1-panel page to the script and previews it, easy to take for "add to comic". Now place_pages sets comic.page to the first page put in (after renumbering), so the remounted workspace opens it; the button reads "Blank page" with a title pointing at Add to comic. Test: script_pages_go_first… asserts load_page after an End import is the new 2-panel page (fails without the fix). Checked in the app: import with Page 3 open -> opens Page 5 — Alley, 2 panels. On main as PR #93 on his word. Then "didnt work i hit review and import it shows it as page 1 but i already have a page 1 so i ask it to make a blank page which makes page 2 and it shows 1 panel". So the dialog misled him: the script's "Page 1" read as a clash, Put it in defaulted to A new comic, and he reached for Blank page. Now: Put it in defaults to the open comic when ui.comic_view is on; each place row shows "→ <name it will get>" (comic_production::becomes simulates place_pages' order; core renumbered made pub). Checked on old-test: menu import shows "→ Page 6 — The Discovery", default Purrfect Appetite; Assistant Review and import, After Page 2 -> opened "Page 3 — The Discovery", 2 panels, later pages renumbered. On main as PR #94 on his word. Then "i ask it to make page 3 after it made page 2 and it re types all the pages plus the new one". Cause: comic_script::parse required pages to start at Page 1, so an answer with only Page 3 got "Expected Page 1", went back to the model as a refusal, and it rewrote Pages 1-3; the skill even said to number added pages from 1. Now the first page may have any number and the rest follow on; create_with_pages renumbers a new comic from 1; the skill and open_comic_note say write only the asked pages, never ones listed or already written in this chat, numbered as they will stand (next = Page N). Test a_script_may_start_at_a_later_page... Checked with his local qwen3.5-4b on old-test (6 pages): "next page" -> one page (named Page 6 — Alley, goes in as Page 7); "now the page after that" in the same chat -> only Page 7. On main as PR #95 on his word. Then "have the appearance permanently open … one thing that's missing is a slider at top for the selected text to blend and opacity". LetteringStyle gains opacity: Option<u8> (percent, None = 100) and blend: String (canvas composite name, list in comic::LETTERING_BLENDS); both skipped when default, so old files read the same. Appearance is a div with a heading, Opacity range + Blend select first; the quick row above the page has them too. comic_lettering.js paintComicLabel paints a piece with opacity/blend on its own full-size sheet, then draws it with globalAlpha/globalCompositeOperation (inside the panel clip), so fill/outline/text don't show through each other; the on-page preview sheet carries the art under it only when some piece blends (canvas.comicArt, redrawn in drawComicPanels on drags). Checked on old-test Page 2: thought 45% multiply, caption 60% multiply from the quick row (side panel followed); Draw as placed -> render 5's caption shows the cabinets through it. Then "get everything to clearly fit without needing to scroll": the inspector body was 1501/744 px with a piece chosen; compacted inside .comic-inspector only (fixed 36 px button heights and 8 px top margins overridden, 4-column Appearance grid with short labels, presets in one row, Aim tail in the Speaker row, placement note folded, footer cards tighter) -> 774/774 at 1920x1040. Then "Lettering prompt sent ... be able to edit it" and "do the same for page and prompt sent": Page gains lettering_prompt and art_prompt (empty = made); Page::prompt returns art_prompt for art outputs, made_prompt is the old one; Letter with model sends lettering_prompt_for(page, placed). Both folds are textareas; typing the made text back clears the own words; "Use the made prompt" clears. Lettering's fold no longer shows the page prompt (open item since PR #89). Test a_page_sends_its_own_prompt_words... Checked on old-test: edits saved to the page file and cleared by the button, both tabs. Not run against ComfyUI (he had stopped it). On main as PR #96 on his word.

NEXT (2026-12-13, on his ask "in edit i have no way to unselect… answers are dots but nothing shows what they are for… loading indicator… find… a window pops up on image i can type in"): Edit Deselect button + Esc (Ctrl+D refused: Comic uses it for duplicate page); Answers labelled 1-8 with a line; EditState.pending (run, asked, place) -> EditReel shows waiting tiles (spinner on the running one) and a glowing box; By words askWords popup at the click. Found while testing: editSnapPanel shrank dark panels to a sliver (frame-skip ran through dark art), so Panel/Object/By words found nothing on Purrfect Appetite; frame search now limited to 3% of the page. Run for real on old-test: By words "cat" found the cat (377x397), Fix x4 Krea 2 showed 1 done + spinner + 2 waiting at 12 s, 4 answers in 29 s. On main as PR #85 on his word.

NEXT (2026-12-13, on his ask "make the lettering by hand, generate lettering… clearer… the assistant needs work… telling it to replace a page makes a new page… serious testing… pageordering, writing over pages, new layouts, title on a cover"): his comic (trash 1797148371-0) showed the cause: the Assistant always wrote a new comic and import defaulted to New page. Built: comic_script Place lines (first/after/replaces/end, before Panel 1 only, one per page), comic::Spot + place_pages (refuses a missing target or two replaces of one page before writing), Assistant open_comic_note (pages listed, Place line on each), Subtitle/Credits presets + SKILL cover rules, Lettering By hand / With a model cards, "Go to Art" hint. Agent wrote core/tests/page_stress.rs (55 tests): 18 failed on 9 issues; fixed: legacy pages get a stable id from file name in pages(), missing target refused, new_page numbers after count, renumber skips a file a kept page owns, layouts_for case-insensitive, set_layout ignores empty layout, create_with_pages refuses duplicate names. 273 tests pass. Checked on old-test by drive.mjs: Place first + replaces Page 2, missing name asks. Not run: the Assistant with a real model writing Place lines; Subtitle/Credits drawn on real art. On main as PR #84 on his word.

NEXT (2026-12-12, on his ask "i should be able to add new pages in here also on lettering the buttons and options for generating should be at top not bottom"): import dialog Add page (appends "Page N / Panel 1: Describe the shot." to the script); Lettering tab puts the Draw/Letter-with-model footer first in the inspector (CSS order). Checked on old-test by drive.mjs; on main as PR #84 on his word.

NEXT (2026-12-12, page renumber + import into open comic, on his ask "when i re order pages they should re number themselves… being able to say what page a prompt goes to when importing and also being able to add pages in import"): core comic::renumber_pages (after Earlier/Later and Final proof moves; only "Page N…" names; new files written before old removed, so swaps work) and comic::put_pages (replace keeps name/id/renders/preferred/chapter/cast, clears approval; new pages at end; then renumber). Import dialog: "Put it in" new comic / open comic, per-page New page / Replace. Workspace reloads after import into the open comic. Tested on scratch copy old-test by drive.mjs. On main as PR #83 on his word ("Yes, push"); not yet tried by hand.

NEXT (2026-12-12, Comic tabs rethink): he chose "Merge into Page". Built uncommitted: tabs Style Lab · Page (Frames/Art switch, Layout+Render merged) · Lettering · Edit · Final proof; inspector sub-tabs gone; Page panel = page sections, panel shot, Words (kind+text), folded Prompt sent, Art, Review; Lettering panel = On this page, chosen piece, Draw; Edit Inspector button gone; L/R keys = Page Frames/Art; tour updated. Decision 2 unanswered, built to the default (words written in Page, placed in Lettering). Checked on the scratch copy at 1920 and 1280 by drive.mjs; all tests pass. On main as PR #82 on his word ("Yes, push"); not yet tried by hand.

NEXT (2026-12-12, Style Lab Use settings for comic + test seed rule, on his ask "use these settings for comic if i dont want to use the prompt… test seed needs options random incremental or just the one i want"): on main as PR #81 on his word "Yes, push". Not run: seed advancing after a real test (ComfyUI stuck).

NEXT (2026-12-12, added LoRAs show picture and name, on his ask "when i add a lora to the workflow it should show name and small image"): on main as PR #80 on his word "Yes, push". LoRA node box: 48 px preview + name + folder, path on hover; raw lora_name field hidden; Move up / Remove. Still not run: a test image with a LoRA (ComfyUI stuck).

NEXT (2026-12-12, Style Lab LoRA picker, on his ask "in style lab how come i cant load my loras… should show me available ones with their represented image"): built and on main as PR #79 on his word "Yes, push". Cards from /experiment/models/loras with previews from /experiment/models/preview/loras/<i>/<file>; grouped by top folder, fitting folder first, click adds. Checked on the copy: 134 LoRAs, 101 pictures, add works. Not run: a test image with an added LoRA (ComfyUI stuck). Idea not built: trigger words (only in LoraManager .metadata.json files).

NEXT (2026-12-12, old library + book export check, on his word "Ok do so"; committed 793a1ca and on main as PR #78 on his word "Push first", with the audit and layout fixes): layout fixes merged into redesign and pushed (e8f4ed8). His real 2.1.0 library copied read-only to scratchpad old/ and opened in this build: no toasts, no panic, boards/snippets/wildcards/profiles/assistant tasks/3 comics all show; opening rewrote no file (sha1 diff: only promptwaffle.lock added). 2.1.0 comic trash reads; Put back of a page brought its 3 renders back. Found and fixed: reference pictures doubled the toolbar (now 44 px thumbs in the row, toolbar never wraps); Export book enabled with a page lacking a picture (now disabled) and no disabled look on .control-btn (added). Book export checked on the copy: EPUB/CBZ/PDF/folder all written; RTL in all three (spine rtl, Manga YesAndRightToLeft, /Direction /R2L); language, author, page order after Earlier/Later, chapters -> EPUB nav groups and PDF bookmarks all correct. NOT done: new art, lettering and an Edit fix end to end, because ComfyUI is stuck on prompt d59748a7 (our earlier Live Fix test; /interrupt sent twice, still running; GPU full with LM Studio + Blender); PDF/EPUB not opened in a real reader (no fitz/pypdf here). Untried: Import images (file dialog only, ignores PW_TEST_DIALOG_FILE).

NEXT (2026-12-12, layout fixes): all 31 layout findings fixed on LOCAL branch layout-fixes (not pushed, not on redesign) on his word "Yes make all fixes"; P15 left (ids), P7 drag not done; pictures sent; merge into redesign + push only on his word. Before that — layout audit: docs/AUDIT_LAYOUT_2026-12-12.md written on his word "Do a audit on layout and placement etc"; nothing fixed yet; screenshots in scratchpad lay/1920 and lay/1280. Before that — audit fixes done: every finding of docs/AUDIT_2026-12-12.md and of the second look is fixed and merged on redesign (merges 58ae957 fe59240 5ebbf22 ac391e2 1b18661, round 2 60fb42b ab7b4a0 f928e63 ac849a5). 214 tests pass. Status note at the top of the audit doc. Not on main: waits for his "push". Not tried by anyone: restore, drag onto Delete, nudge undo, launch.bat, :80 address, paid node. Older: on his word "Make all fixes then run again". Four fixers in their own worktrees/branches: Edit (M6-M10, E1-E12), Comic (M11, M12, M16, C1, C3, C4, C7-C11, M18 last), Generate/Assistant (M13-M15, C2, G1-G10), Data (M1-M5, M17, C5, C6, D1-D12). Rules in scratchpad aud/fix-rules.md. Then: merge the branches into redesign, write CHANGELOG/log/STATUS, run again (tests, clippy, walk, reviewers). Merged into redesign: Generate (58ae957), Comic (fe59240, M18 6 of 9 pieces; fixer resumed to finish M18 and use g.cancellable() for Comic Cancel), Data (5ebbf22, main.rs conflict kept both), Edit (ac391e2, two conflicts kept both); follow-ups a0ffe68. CHANGELOG written, not committed. Fixer reports in scratchpad aud/fixer-*.md.

NEXT (2026-12-12, full audit written): docs/AUDIT_2026-12-12.md. Tests all pass, clippy style only, cargo audit unchanged; every view walked at 1920 and 1280; four read-only reviewers. 18 majors (M1-M18), section 8 gives the order. Nothing fixed yet; waiting for his choice. Reviewer notes in scratchpad aud/review-*.md.

NEXT (2026-12-12, Redo one panel committed on redesign as e8ed0c4, not on main; then Regions tried with FIBO 2 Edit: 2 of 2 in 19 s, the cat asleep as asked but FIBO repaints the background behind it, so the "changed" paste leaves a pale square (the instruction path, not Regions); Cancel mid-run stopped it, and its message said "0 of 2 regions fixed..., each kept as a layer", now "Cancelled after 0 of 2 regions."): "Redo on what is visible now" was already there (a layer's Redo hides it and runs on the page as it is). Built instead the audit's "Redo one panel": EditPanel carries the page's shot text, the Panel tool records which panel it picked (cleared by any other selection change or undo), and the Fix panel shows "Use panel N's words" to put that text in the prompt box. Driven: panel 3 of Mug Cat page 1, Krea 2 Turbo, "The red mug falls through the air, coffee spilling.", 1 answer in 15 s; button follows the panel clicked; gone after undo; fits at 1280. Picture scratchpad panel-words.png.

NEXT (2026-12-12, Regions on main as PR #77 on his word): Fix panel has Regions: kept selections (selections.json now has an optional "prompt") listed with their words; Add area keeps the selection with the prompt box words; Fix each loads each area (replace), runs fix_now (start_fix's body, now async, one answer) and keeps the first answer as a layer, then the next area. Driven: two rects on Prose art 3 with Krea 2 Turbo, "a red balloon" (panel 1) and "a black cat sitting" (panel 4): 2 of 2 in 31 s, layers Fix 87 and Fix 88; words edited in the list kept in selections.json; fits at 1280. Not run with other models, Cancel mid-run not tried, nothing by hand. Pictures scratchpad reg-page.png, reg-panel.png.

NEXT (2026-12-12, Extend wording change on main as PR #76 on his word; README names the Edit tab and its models): Detail and Extend run with each redraw family (they already used the picked file). Detail at 25% on the woman's face (panel 4): all seven keep the face, finer lines, 10-23 s. Extend on panel 2 with the old EXTEND_WORDS ("comic book art, the scene continues ... no frame, no border", empty prompt): only Krea 2 continued the scene (with an arch); MOSS drew a title and other panels, Anima a face and blank page, FIBO dev comic people, H3 a stamp border, Flux/Qwen rubble and slabs. "comic book art" read as a comic page. New words: "one single continuous illustration, the same scene seen wider, the background continues to the edges, same art style and colours, no panels, no frame, no border, no text, no new people": Krea 2 trees and houses, MOSS sun and plants, FIBO 2 trees, Flux 3 a soft tree, Qwen fair; Anima leaves the room plain with paper flaps, H3 odd bits (made for 4+ MP). Pictures scratchpad extend-fams.png (old) and extend-fams2.png (new), detail-fams.png. Live not run per family (it is Fix at 60%; Fix times per family are in the model-list note).

NEXT (2026-12-12, Your workflows and FIBO 2 Edit on main as PR #75 on his word 'Yes then continue' (to Commit and push)): his rule "use any compatible setups in comfy, not locked to specific workflows; they might require the nodes". core comfy::EditWorkflow {id, name, nodes} in comfyui/edit-workflows.json: picture() = first LoadImage, reference() = second, mask() = LoadImageMask node or Alpha (some input links [picture, 1]) or None (instruction), prompt_target() = default_target, problem(), filled() (picture/mask with channel red/reference/prompt via prepare, seeds, denoise = strength when it masks); picture_with_mask() puts the mask in the alpha (white -> clear). App: Model::Mine + EditState.mine/workflows; a masking one serves Fix, Live, Extend (with Strength); an instruction one serves Fix and Remove; Detail stays built-in. List group "Your workflows" + "Add my ComfyUI workflow (last run)…" (takes /history last run like Generate's use-last-run; same nodes twice is refused as already there); row under the list: kind, Rename, x. Choices kept: settings.editMine, editModelKind, editInstructModel=mine. Driven: A = Anima inpaint with InpaintModelConditioning reading Load Image's alpha (titled "Positive"/"Negative" encoders) -> Added as "redraws the selection", Fix "a green frog jumping" put a frog in the mask in 10 s; B = Qwen Image 2.1 TextEncodeQwenImage21 edit -> "follows what you write", frog swap in 12 s; rename kept after restart; x removes it; an EmptyImage->SaveImage last run is refused ("no Load Image node"). Not tried by hand; a Load Image Mask workflow tried only in the core test.

NEXT (2026-12-12, FIBO 2 Edit committed on redesign on his 'Commit then begin working' (not on main); next: Your workflows (his: use any compatible ComfyUI setup, not only bundled ones)): Model::Fibo with bundled app/assets/fibo2_edit.json (fibo2_edit_turbo int8, qwen3vl_4b_bf16 type fibo2, flux2-vae; TextEncodeFibo2 with the crop as images.image_1 at width/height 0 (~1 MP), CFGGuider cfg 1, BasicScheduler simple 8 steps, euler, scaled back to the crop's size, then Ideogram46Snapback as Ideogram's graph does, so paste mode "changed" works unchanged). Same node ids as the Ideogram graph for its roles (5 text, 55 picture, 11 noise, 18 save); a reference goes to node 9 images.image_2. Shown in the list only when UNETLoader has a fibo2_edit file (edit_models::installed lists it as INSTRUCT_FIBO). EditState.instruct = the instruction model picked last, kept in app-state.json settings.editInstructModel; Remove uses it (was always Ideogram); Redo/Again of a Remove use the model that made it. core state: load_setting/save_setting(key) replace load/save_edit_model. Run straight in ComfyUI on the mug crop: Remove clean in 28 s cold, duck swap in 9 s. In the app: Fix "Turn the mug into a yellow rubber duck" 2 answers in 17 s (nearly the same duck twice: little seed variety), Remove 5-9 s, Remove after switching back to Krea 2 still used FIBO. A "lost click" was my script: drive.mjs wait:N is milliseconds. Not tried by hand; reference picture with FIBO not tried.

NEXT (2026-12-12, Edit model list and Extend on main as PR #74 on his word 'Commit and push'; krea2_inpaint.json removed, edit_models::graph replaces it): his rule "we have other models, not just Krea 2" (Flux, MOSS, Krea, Qwen, H3, Anima...). New app/src/edit_models.rs: a table per family (name patterns, text encoder files + CLIPLoader type, VAE, steps/CFG/sampler/scheduler, AuraFlow shift, negative or ZeroOut, prompt prefix, Guide yes/no), settings from comfy-draftsman get_model_guidance; graph() builds the inpaint graph with the old krea2_inpaint.json node ids (5 prompt, 7 picture, 8 mask, 11 sampler) so Detail's upscale and Guide fit unchanged; installed() lists UNETLoader files by family, Krea 2 first. The Fix panel's #editModel has an optgroup per family plus "Instruction edit: Ideogram 4.6"; choice kept in app-state.json settings.editModelFile; Recipe/FixResult/SavedTry carry `file` so Redo and Again use the same model. Driven on the test page, rect on the mug, "a red umbrella", 1 answer each, ComfyUI history checked for the unet: Krea 2 50 s (cold), MOSS SFT DeBand+ 54 s, Qwen 2.1 int8 11 s, Flux 3 Klein 12 s, Anima WAI 12 s, H3 Image 25 s (stray plant: made for 4+ MP), FIBO 2 dev 17 s; all drew an umbrella. Untested: Detail/Live/Extend on non-Krea models, the turbo variants of Anima/MOSS (run at 10 steps CFG 1 by rule, not tried). FIBO and H3 use plain CLIPTextEncode, not their own conditioning nodes; worked here.

NEXT (2026-12-12, Extend committed on redesign on his 'Yes continue' (not on main); next: model list for Edit, his rule: offer every family ComfyUI has, not only Krea 2): #editExtendBtn (needs a selection) and an Extend block under the gear (sides, By 5-50%, EditState.extend). extendPrepare in comic_edit.js: the selection's box as seen, made smaller by the amount, room to the ticked sides (split on an axis with none), sent near 1 MP in steps of 16 (not square); the room starts as the picture's edge rows/columns pulled outwards then blurred; mask white except the smaller picture inset by an 8% band; paste draws the answer over the box, then the smaller original at full sharpness fading over the band, clipped to the selection. Krea 2 at 100%, prompt + EXTEND_WORDS ("... seamlessly to the edges ... no frame, no border"). Extend flows through Recipe/FixResult/SavedTry (Redo, Again). Refused on the way: a blurred copy of the whole as the fill -> Krea 2 drew a frame and dark border round the picture; whole page with nothing selected -> a giant face behind the page, so Extend now needs a selection. Driven: panel 2 at 20% both ways -> sky, street and houses round the cat in 20 s for 2 (one answer added an arch); panel 3 left-only 30% with "a kitchen" -> kitchen on the left, but its plain cream background stays as a card. Not tried by hand. The test page has hidden test layers (Extend 23, Paint 1, Paint 2).

NEXT (2026-12-12, Live mode, on main as PR #73 on his word 'Commit and push'): #editLive checkbox and #editLiveStrength (EditState.live_strength, 60%) in the Paint options row. paintStroke (paint, not on a mask) sends {kind:"live", place} = stroke box grown by brush size + 25%, as page shares; run_live -> start_fix(.., live: Some(place)) = Krea 2, 1 answer, no guide, prompt or LIVE_WORDS; editPrepare(detail, region) builds a rect selection for the region. The area is joined with the last Live answer's place (first build dropped the old answer and lost the redrawn sun - seen, fixed); after the run other Live answers are dropped. Busy: area waits in live_next (joined), runs when the run ends. FixResult/SavedTry carry `live`; Try card says Live; Again redoes the same area. Driven: scribbled sun -> comic sun in 12 s; two later strokes -> runs of 10 s each, the last answer had the yellow bars as clouds and the sun redrawn. Options row at 1280 fits (Brush, Colour, Live, Strength). Not tried by hand; test page now has two test paint layers.

NEXT (2026-12-12, never-run Edit paths run by script): Reference from Character… works: test library's Mara given her portrait as imagePath2 (audit-lib only), Ideogram Fix on panel 4's woman with "the woman, with her face and hair as in image 2" -> node 70 loaded edit-reference, both answers took her copper bob (one also her red coat and scarf), in the page's comic style, 88 s for 2. The first try sent no reference: the pick was scripted 2 s after switching the model to Ideogram and did not take; picked again it did. Not seen by hand, likely a script race. File… NOT run: it opens a Windows file dialog; desktop control needs his approval at the PC, and typing into the dialog by script was refused. Detail through the Try card works: card says Detail (teal), Again ran Detail again (denoise 0.25, OmniSR_X4, Detail words, 13 s then 6 s), Enter kept "Detail 16". Again starts a new Try (the last one folds under "earlier tries"), as built in J. Tool keys and kept Tries on main as PR #72 on his word 'Commit and push'.

NEXT (2026-12-12, Edit tool keys, on main as PR #72): TOOLS rows carry a key (M O G A C N T W S B X D E F Q Y; L R P left alone, they are the Comic view's Layout/Render/Final proof in tutorial.rs KEYS); buttons get data-edit-key, aria-keyshortcuts and "Name (K): how" tips; comic_edit.js keydown clicks the matching tool for a plain letter, after the reel keys, not while typing. tutorial SHORTCUTS Comic group has one line for them. Driven: all 16 keys picked their tool; w typed in the prompt left the tool alone; L still opened Layout. Kept Tries commit 3375a74 is on redesign, not main.

NEXT (2026-12-12, Tries kept with the take, on main as PR #72): unkept answers sync to <take>/edit/tries/ (tries.json = SavedTry without pictures; <n>.png, <n>-sel.png, <n>-thumb.png, <n>-ref.png) by a use_effect on edit.results in EditCanvas (write_tries in spawn_blocking, one at a time behind a static Mutex; writes only missing PNGs, deletes PNGs no longer listed); read_tries on take open, runs/run_seq numbered on past them (and past Detail/Remove layer names, not only Fix). Driven: Fix 2 answers -> 6 PNGs + json; restart -> Try card back (2 answers, wheel/keys/wipe), Enter kept answer 2 as Fix 10 and its PNGs went; x on the Try -> tries.json [] and no PNGs. No cap on how many are kept.

NEXT (2026-12-12, Remove committed and on main as PR #71 on his word 'Commit and push'; not tried by hand): #editRemoveBtn beside Detail; start_fix(.., remove) runs Ideogram 4.6 with remove_instruction(words) ("Remove <words or 'the object in the centre of the picture'> and show the background behind it..."); no reference, paste mode "changed"; Recipe/FixResult carry `remove` (serde default) so Redo and Again repeat it; layer kind and Try card "remove" (rose #f472b6). Krea 2 was tried first and refused: duck selection filled with the colours round it (smooth relaxation fill in JS), then Krea 2 inpaint at 50, 65 and 80% with "nothing there, only the background" - every one of 6 answers drew a new object (ball, bald head, shoe). Ideogram with the generic centre prompt took the duck out in 2 of 2 (one kept the blue splash behind it), again 2 of 2 from the button with an empty prompt, 84 s for two; Enter kept it as "Remove 8". Fill code dropped.

NEXT (2026-12-12, audit F-H committed and on main as PR #70 on his word 'Commit and push'; Edit audit A-J all on main, none tried by hand yet): F: comic-renders split into .comic-renders-tools (heading, Prefer, Compare, bin; flex none) and .comic-render-takes (scrolls). G: .comic-pages is a container (comic-pages); names nowrap with ellipsis; page buttons 24 px in one row, 20 px between 91 and 120 px wide, under 90 px names/approved/count hide (thumbnails only); splits.js pages min 76, shut below 50. H: comicUndoBtn/comicRedoBtn not rendered in Edit view. Also fixed a C regression: .comic-edit-options nowrap made the workspace 776 px wide at 1280 with the Assistant at 400, running under it; now wraps. Driven at 1280: buttons one row ending at 159 < pages edge 167, Compare 448 < takes 502, undo pair gone in Edit; 77 px pages shows thumbnails only. Audit list A-J now all built.

NEXT (2026-12-12, audit E committed and on main as PR #69 on his word 'Commit and push'; next F-H): EditLayers rows are one 34 px grid row (eye, .comic-edit-kind chip, name, .comic-edit-layer-marks for mask/strength/blend, lock); slider, blend and buttons only inside .comic-edit-layer-more when the layer is the active one. layer_kind(): recipe.detail/"Detail*" teal, recipe/"Fix*" violet, "Paint*" orange, name containing "mark" red, else grey. Fixes found while driving: rows flex-shrank inside the scrolling list (flex: none), eye buttons had an 8 px global top margin (margin 0), grid auto-placement pushed the marks to row 2 (grid-row: 1). Driven at 1920: 8 layers + take at 34 px each, chosen opens to ~150; double-click rename still opens the box.

NEXT (2026-12-12, audit D committed and on main as PR #68 on his word 'Commit and push'; next E, F-H): TOOLS in comic_edit.rs now (group, colour, tools); By colour and Brush select merged into "Colour, brush". Each group is div.comic-edit-toolgroup with --group colour: 3 px bar, coloured name, chosen tool border/fill in that colour. Squares 34 px (30 px and names hidden under max-height 900px); scrollbar hidden; group name has width 0/min-width 100% so it cannot widen the box (it made the box 113 px and the page overlap it at 1280). Driven: 1920 box 96x526 no scroll, page 469 wide; 1280 box 87x390 no scroll, page 287 wide, page starts after the box.

NEXT (2026-12-12, audit A committed and on main as PR #67 on his word 'Commit and push'; next D, E, F-H): app/assets/splits.js (run once from ComicView) sets --pw-pages/--pw-inspector/--pw-edit-side/--pw-assistant on <html> from [data-split] handles (right edge of .comic-pages, left edge of .comic-inspector and .comic-edit-side, right edge of .comic-pane for the Assistant); double-click removes one; pages/inspector below 70/160 px shut to a 14 px strip (data-pages-shut/data-inspector-shut on <html>). Widths go through hidden textarea #comicSplitsInput to pw_core::state::save_layout (app-state.json "layout"; load_layout drops text, negative, >4000 and unknown keys; test dragged_pane_widths_are_kept_and_junk_is_refused passes). The 13%/29% grid with the Assistant open is now clamp(122px,11%,164px)/clamp(260px,26%,400px). Driven at 1920: pages 155->235, inspector 367->467, Assistant 434->380, Edit column 258->318, pages shut to 14; widths back after restart; double-click reset to 161/164. 1280 shot fine. Not done: tools|canvas handle (left for D, which redoes the tool column).

NEXT (2026-12-12, audit C committed and on main as PR #66 on his word 'Commit and push'): options row labels carry comic-edit-opt-{select,colour-tools,brush,words,paint,shape}; CSS shows each only when .comic-edit-view[data-tool] matches (JS now sets data-tool="rect" at start). Paint/Eraser hide modes and Feather. Modes are drawn SVGs (old square left, new right, filled where the result is). Driven at 1920: row 36 px for rect, wand, brush, paint, rub, words, panel, each showing the right fields; page 469x703 (was 441x661). 1280: 304x455 (was 251x377), one row. Next audit: A, D, E, F-H.

NEXT (2026-12-12, audit B and J committed and on main as PR #65 on his word 'Commit and push'; next audit items C, A, D, E, F-H): B = Edit hides the inspector (pane class edit-wide, button comicEditInspectorBtn beside Fit, signal edit_inspector in comic.rs). J = Tries: EditFix moved into div.comic-edit-side (right column, Fix panel over Layers); FixResult has run + place (selection box as page shares, from editPrepare); EditState.chosen/run_seq; choose()/step()/drop_run(); EditTry card at top of EditLayers (dots, Keep N, Again, x, earlier tries folded); EditReel on the page inside #comicEditLayer (thumbs, keys 1-8/Enter/Esc via the capture keydown, wheel steps); JS wipe line (.comic-edit-wipe, drawComp clips the preview right of it); answers 1-8 as dots; results strip removed. Driven at 1920x1040: 4 answers in 44-51 s, key 3/wheel/Esc/key 2 picked right, wipe drag showed page left/answer right, Enter kept answer 2 as "Fix 6" and the Try kept the other 3; inspector toggle and gear menu work; slider inside the panel. 1280x800: page 251x377 (was 94x142). Again (same prompt put back, second Try made, first folded as '1 earlier try'), opening the earlier Try, and x (drops the shown Try) also driven and work. Not tried: Ideogram reference inside the gear menu, Detail through the Try, a person at the screen.

NEXT (2026-12-12, Edit screen audit, no code): docs/AUDIT_EDIT_UI_2026-12-12.md written on his request (can't resize, panels waste room, tools misaligned, colour indicators). Measured at 1280, 1920 (standard, his ask: use a standard size, his own window is extra large) and maximized 5120. Proposed fixes A-H; mockup at 1920 in scratchpad mock/edit.png (page 500x755 vs 355x533 now). Then he showed Krita AI Diffusion's docker (prompt, strength slider, Generate with a count, big grid of results grouped by run, click to show on the canvas, Apply) and asked for the same idea: added as fix I (Fix panel above Layers, count 1-8, big answers grouped by run, click shows and holds on the page, arrows step, Keep), mockup redrawn with it. He then said: not a copy of theirs, our own if not better design. So J: answers in a reel on the page next to the selection, chosen one drawn in place, wheel/1-8/Enter/Esc, a wipe line to compare page and answer, the run waits as a dashed Try at the top of Layers (dots, Keep N, Again, earlier tries folded), count as dots. Mockup scratchpad edit-mockup-ours.png (mock/edit2.html). Waiting for his word; suggested B+J, then C, A, D, E, F-H.

NEXT (2026-12-12, Detail prefers OmniSR, committed and sent to main on his word "Commit and push"): on his word 'OmniSR at 25%', pick_upscaler takes an OmniSR 4x model first, then any 4x, then any (unit test covers NMKD+OmniSR_X2 -> NMKD). App run on the same face: OmniSR_X4 at 0.25, 10 s, no speckles in hair, eyes stay grey, small nose highlight; kept as layer-0008. Sheet scratchpad detail-omni-app.png.

NEXT (2026-12-12, Detail speckle test, no code yet): the app's Detail graph from the shipped run (crop edit-crop (15).png, mask edit-mask (7).png) rerun with NMKD vs OmniSR_X4 at 15/20/25% x seeds 1-3, then OmniSR at 30/35/40% x seeds 1-2. The speckles come from 4x_NMKD-Superscale: scratchy light marks in the hair at every strength and seed. OmniSR_X4: none at any strength. OmniSR 25%: clean, slightly crisper, less added detail than NMKD. OmniSR 30-35%: lashes and crisp eyes, clean, but eye colour drifts grey -> brown on seed 1; 40% adds blush and nose highlights. Proposed: prefer OmniSR over NMKD in pick_upscaler, keep 25%. Sheets scratchpad speckle-sheet.png, speckle-omni.png.

NEXT (2026-12-12, Detail button, committed and sent to main on his word "Commit and push"): Detail beside Fix, always Krea 2 at 25% (DETAIL_STRENGTH), prompt optional ('comic book art, clean black ink lines, sharp detail' appended or used alone). editPrepare(detail) sends a tight square (15% pad, min 64) at the page's own pixels; the graph gains 30 UpscaleModelLoader (4x preferred, latent upscalers skipped; refuses without any), 31 ImageUpscaleWithModel, 32 ImageScale lanczos to 1024, into VAEEncode. Same soft-edge mask and paste as Fix. Recipe.detail, layer named 'Detail N[: words]', Redo runs Detail. Found on the way: newer ComfyUI lists upscale models as ['COMBO', {options}], so both forms are read. Live: face in panel 4, 256 px crop, 12 s, same face with lashes, shaded lids, lip shine, a few light speckles in the hair; Keep wrote recipe detail true; Redo ran again (edit_00034). Sheet scratchpad detail-app-sheet.png.

NEXT (2026-12-12, detail pass test, no code): 240 px crops from the 1024x1536 take (woman's face panel 4, cat head panel 1) -> 4x_NMKD-Superscale -> 960 px -> Krea 2 img2img (krea2_inpaint graph minus mask, 8 steps, seed 7, short comic prompt) at 25/40/55%. Upscale alone: same drawing, smoother lines. 25%: same face and cat, finer ink hatching in hair and fur, sharper eyes; stays on model. 40%: expression softens, glossy lips, cat gains whisker dots; drifting. 55%: different, painterly person with blush; cat gets an orange patch. Shrunk back to page size the gain is small (25% only: crisper eyes); it pays off when the page is exported or printed larger than 1024 wide. Sheet scratchpad detail-sheet.png.

NEXT (2026-12-12, Reference on Ideogram Fix, committed and sent to main on his word "Commit and push"): Reference picker (Character… for characters with a reference sheet, File…, From selection) shown when the model is Ideogram. Picture made PNG at most 1024 px (pw_core::images::reference_png, unit test). Sent as node 70 LoadImage -> 59 images.image1 and 7 images.image2; the prompt gets 'Image 2 is a reference: draw it with the same look as in image 2 (face, hair, clothes, colours and details), in image 1's style. Keep everything else in image 1 unchanged.' Kept result writes <id>-ref.png and recipe.reference; Redo reads it (refuses if missing), duplicate copies it, merge/delete remove it. Live on audit-lib: From selection on the woman in panel 4, selection in panel 1, 'Add the woman standing behind the table, looking at the cat': 20 s, she appears with the same face, hair and green sweater; Keep wrote layer-0006-ref.png; Redo restored model, prompt and reference and ran (17 s, ComfyUI history shows edit-reference.png). Not tried: Character… (audit-lib has no character with a sheet), File… (system dialog). Sheet scratchpad ref-app-sheet.png.

NEXT (2026-12-12, Ideogram reference test, no code): bundled ideogram46_lettering graph (the Fix Ideogram graph), image 1 = mug crop, reference wired as ReferenceMultiLatent images.image1 and Ideogram46MagicPrompt images.image2, prompt naming 'image 2'. Mug, seed 99: copies the carved granite mug with its star medallion, in the panel's style, rest unchanged; without the reference it makes a plain stone mug. Character, seed 5: reference = the woman cropped from panel 4; added behind the table with the same face, hair and green sweater; without it a different woman in navy. Asked for 'on the left', placed right. Verdict: Ideogram 4.6 is the model for a Fix reference. Sheet scratchpad idref-sheet.png.

NEXT (2026-12-12, Krea 2 reference test, no code): Krea 2 in ComfyUI reads reference latents (model_base Krea2.extra_conds) but its default_ref_method is None, so a method must be set (FluxKontextMultiReferenceLatentMethod). Same seed 99, prompt 'a mug', reference = carved granite mug crop, Fix mask on the red mug: no ref = plain mug; index and index_timestep_zero = patchy green mug with blocky marks; offset and uxo/uno = copies the star medallion and carved shape but blue, smeared and blocky. Verdict: Krea 2 Turbo was not trained for references; not usable for keeping characters on model. Ideogram 4.6 (already a Fix model, already used with references by character swap) is the next thing to test. Sheet scratchpad ref-sheet.png.

NEXT (2026-12-12, guide Hold and soft Fix edge, committed and sent to main on his word "Commit and push"): Hold (guide_strength, 10-150%, kept in the recipe) goes to PromptWaffleKrea2Guide strength (history shows 0.5 at 50%). Same seed 4242 on the mug: hold 100 keeps the mug shape (and adds a dark backdrop, as Depth did before), 60 and 30 lose it, near no guide. Seam: Fix mask was grow 8 / feather 6 and paste alpha grow 6 / feather 3; now one fade for both, feather = 12% of the selection's longer side (6-48 page px), grown by max(8, feather/2). Same-seed ComfyUI test at 60% denoise, feather 0/40/100/180 crop px with and without DifferentialDiffusion: any soft edge removes the light rectangle; the torn band on the table lip is the model redrawing inside the selection and fades with width. In the app at 60%: rectangle gone, faint marks on the lip remain. Sheets scratchpad seam-sheet.png, seam-widths.png, hold-sheet.png.

NEXT (2026-12-12, Lines and blend check, nothing to commit from it): Lines in the app refuses (no Krea 2 lines control file exists). Experiment in ComfyUI, seed 4242, red mug crop: Canny fed through depth-control-lora (rgb and grey alike) keeps the mug outline but darkens the whole selection square (black canny background read as far depth): a real lines file is needed. Blend modes on Red marks (layer-0004) at (600,1096), take 135,182,114 under layer 208,32,32: multiply 110,23,14, screen 233,191,132, overlay 211,127,29, darken 135,32,32, lighten 208,182,114, normal 208,32,32, each equal to its formula. Sheets scratchpad lines-sheet.png, blend-sheet.png.

NEXT (2026-12-12, strength check, committed and sent to main on his word "commit and push"): he asked to test the strength slider. Fix Strength = KSampler denoise; on the red mug from the same crop, change inside the selection 96.5 / 25.2 / 8.1 / 4.2 (0-255) at 100/60/30/10%, outside 0.8 each time (sheet scratchpad strength-sheet.png). Layer opacity slider: exact 50/50 mix measured (231,43,35 over 203,133,55 -> 217,88,45). Found and fixed: the auto-previewed unkept answer was drawn into comp, and Fix/Object/colour tools read comp, so a second Fix redrew the answer (crops 11-13 were the previous answers). Now drawComp keeps a 'clean' copy before the preview and those read it; checked: two Fix runs in a row sent the same crop. Opacity slider now previews on input (editOpacity), saves on change; checked live 100/0/100.

NEXT (2026-12-12, Guide on our own nodes, committed and sent to main on his word "Commit and push"; real run done: files downloaded on his yes (depth-control-lora.safetensors in Models/Lora, Depth-Anything-V2-Large-hf in ComfyUI/models/depth_anything), listed without a restart. Depth Fix on audit-lib red mug, "a carved stone mug, grey granite": 2 answers in 30 s keep the mug shape and handle; Guide None, 1 answer in 12 s, makes a bigger handleless pot. Sheet scratchpad guide-sheet.png): he said no third-party node pack. comfyui-node/promptwaffle/krea2_guide.py adds PromptWaffleKrea2Guide (control file from loras: first.weight [6144,128] replaces the DiT input layer via object patch 'diffusion_model.first', control tokens added to the first image tokens; blocks.N.*.A/B as LoRA down/up, no alpha) and PromptWaffleDepth (transformers DepthAnythingForDepthEstimation, models/depth_anything/<hf folder>). Concat order checked from the weights: columns 0-63 of the file's first.weight correlate 0.993 with MoonMaster's own first.weight, 64-127 0.064, so noisy first, control second. Control latent = VAE encode at latent size, process_latent_in, patchify like process_img. Checked with small tensors against ComfyUI's rearrange, Linear and LoRAAdapter (all equal). App now asks for these nodes; live message checked. Node copied into his ComfyUI with install-comfyui-node.bat; not loaded until he restarts ComfyUI. Not run with the model: needs his restart, the 862 MB control file and a Depth-Anything-V2 HF folder.

NEXT (2026-12-11, Edit tab masks, painting, the rest of the list and Guide; committed and sent to main on his word "commit push to main"): after masks and painting he said "keep going before committing, work through all the stuff we talked about". Built and driven live on audit-lib, Prose art 3 (pictures scratchpad edit-mask-*.png, edit-more-*.png):
- Paint/Eraser on the clicked layer, New paint layer, + Mask with Hide/Show selected (mask = <id>-mask.png, white shown). Stroke 33997 -> 44125 px; inside a rect selection 0/255/0 across its edge; mask Show/Hide 10609 <-> 20000 px, kept after a restart.
- One undo list (selection + pixel steps, last 12 pixel steps kept); Ctrl+Z/Ctrl+Y go to it while Edit is open (tutorial.rs key router asks comicEditLayer.editCommand first): rect 40000 -> 0 -> 40000.
- Layers: rename (double-click), lock (paint refused with a message), blend select (the take is drawn into the comp canvas when any layer blends, so compN counts the whole page then), duplicate (copies png, mask, sel), merge down (bakes mask/opacity/blend into the lower one in JS; files of the upper removed), drag rows to reorder (DragEvent driven: bottom and back).
- Selection: Bezier (40000-square + curve = 47125), Magnetic lasso (Dijkstra live-wire on Sobel cost in the two points' padded box; mug square 3002 px), Move selection (moved +100 px exactly), scale by corner (3002 -> 11744, about 4x), From chosen layer, Sample = Chosen layer for wand/similar, Keep selection (sel-NNNN.png + selections.json), put back, forget.
- Fix: Answers 1-4 (2 answers in 24 s with Krea 2), Cancel (POST /interrupt and delete from /queue; "Cancelled after 2 answers", ComfyUI queue empty), kept results carry a recipe (prompt, model, strength) and <id>-sel.png; Redo hides the layer, loads its selection and prompt, runs Fix (1 answer in 9 s).
- Guide (Krea 2 only): None/Depth/Lines. Adds DepthAnythingV2Preprocessor (vits, already on disk) or Canny on the crop -> Krea2ControlImageEncode (match_latent_size, latent from node 9) -> Krea2ControlLoRALoader(model 1) -> Krea2ControlApply -> DifferentialDiffusion. Node names read from facok/comfyui-krea2-controlnet nodes.py. Lora picked by name: 'control' + 'depth' / 'canny'|'line'. Kept in the recipe. Live: without the pack Fix says to install it. Not run with the pack: he will download it and the depth file (Patil/Krea-2-depth-controlnet, 862 MB, loras folder).
Nothing tried by hand.

NEXT (2026-12-11, Edit tab step 4, committed 2af2c54): Object and By words selection with SAM 3 (bundled rust/app/assets/sam3_select.json: CheckpointLoaderSimple sam3.1_multiplex_fp16 + SAM3_Detect, threshold 0.5, refine 2). SAM searches the drawn frame of the clicked panel only (whole page found one cat of two in the prototype), on the page as seen; the mask goes into the selection in the mode held at the click. The canvas sends a short note through the textarea and the app fetches the picture by eval: a 479 KB textarea input event never reached Rust. resolve_models now also checks CheckpointLoaderSimple. Fix's ComfyUI run split out as run_graph and shared. Live on audit-lib: Object click on the panel 1 cat 305x481 in a few s; Shift + By words "mug" in panel 2 found the duck layer that replaced it; "woman" in panel 4 found her, the cat in front left out but for flecks; a thin strip at panel 1's left frame also came in. No panic. Pictures scratchpad edit-step4-*.png.

NEXT (2026-12-11, Edit tab step 3, NOT COMMITTED, waiting for Ronan's word on the pictures): Make take (Layers panel) saves the page as seen, take + visible layers, as a new render of a new kind Output::ImageEdit ("Edited art N", prompt = the layer names, seed and art_pass of the source take, workflow "Edit tab") and opens it; layers stay with the old take. Edited art counts as art (cleanup_pass, no "Page changed" note). Model choice Krea 2 / Ideogram 4.6 (bundled ideogram46_lettering.json, no mask; pasted where it changed, within 40 px of the selection, as in the prototype); both graphs' model files are looked up in ComfyUI first (generate::resolve_models, split out of bundled_art) and missing ones are named. Live: Make take made render 0000000006 (image_edit, 1024x1536, art_pass kept) and opened it in Edit; Ideogram replaced the falling mug with a blue teapot in 16 s (30877 px kept). A first Ideogram try with the selection off the mug drew the teapot outside it, and nothing was pasted, as meant. Pictures in scratchpad edit-step3-*.png.

NEXT (2026-12-11, Edit tab step 2, NOT COMMITTED, waiting for Ronan's word on the pictures): Fix/Refine with Krea 2 inpaint (bundled rust/app/assets/krea2_inpaint.json, the graph proven in the prototype), a results strip (hover previews on the page, Keep, discard) and a Layers panel (show/hide, opacity, up/down, delete) saved per take in comics/renders/<page>/<render>/edit/ (layers.json + layer-NNNN.png). The canvas cuts the Krita-style square round the selection from what is visible (take + layers), ComfyUI fills it at 1024, and the canvas pastes it back inside the selection as it was at Fix time (grown 6, feathered 3). Colour tools and Panel now read the take with its layers. Live on the throwaway audit-lib against his ComfyUI: mug -> yellow rubber duck in 16 s; Refine 40% on panel 2 in 14 s (barely changes at 40%); wand on the duck layer selected the duck (158x135), grown 8, "blue rubber duck with pirate hat" in 14 s on top of it; Keep wrote the PNG and list; layers came back after a restart; hide drew 0 px, 50% gave mean alpha 120; move up and delete (file removed) worked. Seen: a layer made while another was hidden covers it (the "made on top of" note in EDIT_TAB_DESIGN.md). Pictures in scratchpad edit-step2-*.png. Next: step 3, Make take ("Image edit N", flattened), Ideogram option.

NEXT (2026-12-11, Edit tab step 1, NOT COMMITTED, waiting for Ronan's word on the pictures): on his "Start building". New Edit tab after Render (comicEditViewBtn): rust/app/src/comic_edit.rs (EditTools, EditCanvas, EditOptions) + rust/app/assets/comic_edit.js (startComicEdit), styles at the end of style.css, wired in comic.rs (edit_view signal). Selection only, no generation yet. Driven on the throwaway audit-lib, Prose art 3 (1024x1536), every tool and command read back by pixel count: rect 230x170; Add ellipse; Alt subtracts; Shift square 200x200; Shift+Alt intersect 100x100; Either 160000 px; polygon 245x430; lasso; magic wand (threshold 45) 441x408; similar colour across the page; brush 10020 px then eraser 8260; panel snaps to the drawn frame 435x668; Grow 10 = 220x220 (first try 218, cut fixed), Shrink, Border, Feather, Smooth, Invert, Select all, Deselect, Reselect, Ctrl+I, selection undo/redo, a click with no drag clears. No panic in the log. Pictures in scratchpad edit-step1-a/b/c.png. Next step: Fix/Refine with Krea 2 inpaint, results strip, layers saved per page (design in docs/EDIT_TAB_DESIGN.md).

NEXT (2026-12-11, live model lettering pass, after PR #56): same throwaway audit-lib, his ComfyUI idle. Lettering tab > Use Ideogram 4.6 edit > Letter with model: render 0000000004 "lettering_overlay" (PromptWaffle lettering, hand drawn as placed) at once, then 0000000005 "lettering_edit" (Ideogram 4.6 edit) about 20 s later, both 1024x1536; ComfyUI success, no panic. The model kept the art, kept AGAIN? in its balloon and redrew CRASH as an SFX burst. Still not tried: a remote or key-protected model server.

NEXT (2026-12-11, live Style Lab run, after PR #55): on the throwaway audit-lib against his ComfyUI (queue empty, local nodes only). Generate test with bundled Ideogram 4.6: done in 12 s, image + render.json + setup.json under style-lab/, no Generate shots added. "Use this setup for the comic" wrote style-lab/active-workflow.json; Render > Generate page then made render 0000000003 with workflow "Ideogram 4.6", the Style Lab prompt first, the test seed, at the Layout size 1024x1536; ComfyUI reported success, no panic in the log. The "size 28 draws small" note was not a bug: type size is in page pixels (scale is 1 at 1024x1536, comic_lettering.js paintComicLettering), and the page is shown about 470 px wide. Still not tried: a model lettering pass, a remote or key-protected model server.

NEXT (2026-12-11, Comic tabs audit fixes 4-5): on Ronan's "Yes fix items". (5) Style Lab: a Workflow list replaces "Pick workflow in Generate" + "Copy Generate workflow": bundled Ideogram 4.6 / Moss (model paths resolved against ComfyUI by generate::bundled_art, split out of use_bundled_art; does not change Generate's workflow), Generate panel's workflow, Other (opens Generate). Pages list hidden in Style Lab. Checked: picking Ideogram 4.6 asked his ComfyUI for models only (no run), filled the editor, enabled Generate test, wrote style-lab/workflow-draft.json, survived restart; select was 160 px tall from .comic-select flex-basis, fixed. (4) Lettering: LetteringQuick in the tool row for the chosen piece (font, shape, size, type, More... opens Appearance at the row); FONT/SHAPE/TREATMENT lists moved to file level and shared. Checked: chose "Again?" from On this page, set Bangers 28, drawn on the art and saved in Page 1.json; More opens the row's Appearance at the top of the inspector. Use Ideogram 4.6 edit is a button. Audit 4b (takes not marked lettered) was wrong: lettered takes are named "Lettered N". Lettering tests 7 pass. Seen, not changed: size 28 still drew small; Codex's fit-to-box may cap it. Not tried: a real Style Lab test run. COMMITTED on redesign with Codex's Comic work as one commit on Ronan's "As one"; on main since PR #55 (2026-12-11) on his "Yes" to pushing it; copies of Codex's files before these fixes in scratchpad codex-base/*.pre-fix.

NEXT (2026-12-11, Comic tabs audit fixes 1-3): on Ronan's "Start making fixes". (1) Header: grid of tabs | space | tools (undo, redo, Fit); Fit stays in place, hidden when there is no picture; the h2 is kept for screen readers only (the page list and pressed tab say the same); tabs measured at x 201 in all five tabs with the Assistant open, one row, header no longer wraps. (2) Overlap: .comic-inspector had no grid column size, so it grew to its 440 px content inside a 321 px column and spilled under the dock; grid-template-columns minmax(0, 1fr) fixes it (measured 321/321); Generate page and Approve page visible. (3) Lettering in three places: kept the names (one name everywhere); the panel's Lettering list now says "What this panel says. Place it on the art in the Lettering tab." (hidden in the Lettering tab itself). Bigger move (rows only in Lettering) left for Ronan to decide. Pictures sent; COMMITTED on redesign with Codex's Comic work as one commit on Ronan's "As one"; on main since PR #55 (2026-12-11) on his "Yes" to pushing it. Copies of comic.rs and style.css as Codex left them: scratchpad codex-base/*.pre-fix.

NEXT (2026-12-11, Comic tabs audit, looked at only, nothing changed): Ronan asked for an audit of Codex's new tabs (uncommitted). Pictured Style Lab, Layout, Lettering, Render and Final proof at 1616 x 1039 on a copy of the test comics, Assistant open and closed. Found: (1) the tab row moves and changes shape per tab (right-aligned without undo in Style Lab and Final proof, after the title in Layout, two rows with the title cut to "Pag..." in Render and Lettering while the Assistant is open); (2) the Assistant dock covers the inspector in Render and Lettering (Generate page, Approve page and the Page values cut off) instead of making room; (3) lettering lives in three places (Lettering tab, Panel tab "Lettering / Add lettering", Render step 2 "Open Lettering"); (4) Lettering tab: style controls for a placed balloon are deep in Panel > row > Appearance, no quick bar by the art, takes strip does not say which take is lettered; the model-lettering setup is an underlined link; (5) Style Lab empty state sends you to the Generate panel to pick a workflow, then "Copy Generate workflow"; no workflow picker in the tab; pages rail stays though Style Lab is per comic; (6) tab order puts Lettering before Render though lettering needs a render (Ronan approved this order earlier; asked again). Live generation not tried.

NEXT (2026-12-11, Assistant model picker in Settings): built at Ronan's request ("move the settings into settings, let me pick the model in LM Studio like this example", picture of SpriteWaffle's list). Settings > Assistant now lists LM Studio (127.0.0.1:1234) and Ollama (127.0.0.1:11434) plus servers added by name; each running server lists its models with Use / chosen and LM Studio's badges (tools, sees pictures, up to N, loaded N), read from /api/v1/models then /api/v0/models the way SpriteWaffle's sw-agent does. Servers are asked only while the Assistant is on. The panel keeps only its connection line; its gear and that line open Settings; think, temperature, API key, unload and the tasks folder moved to Settings. Checked on a throwaway library against his running LM Studio (list read only, nothing loaded): ten models with badges, Use saved model and server to assistant/settings.json, Ollama shown not running, panel line shows the choice, gear opens Settings, no errors in the log. Core tests 20 pass. Not tried: adding a server on another machine, a server that needs a key. Pictures sent; COMMITTED on redesign with Codex's Comic work as one commit on Ronan's "As one"; on main since PR #55 (2026-12-11) on his "Yes" to pushing it (show before commit). Codex's uncommitted Comic work shares assistant.rs, style.css, CHANGELOG, Comic-Pages.md and this log: copies of them as they were before this change are in the scratchpad codex-base folder, so the two can be committed apart.

NEXT (2026-12-11, lettering resize): Ronan reported that a corner could not reshape the box freely and asked for automatic text fit. The old handle measured a radial scale and changed type size; the new handle uses independent width and height with the opposite corner anchored. Preview and Draw as placed share the fit calculation. The type wraps and fits live, and resizing keeps the tail aimed at its previous point. A box too small to contain the text holds its last readable shape. Desktop test widened the same box from 64 to 118 px at about 20 px high, then made it 53 px high at 118 px wide. The top-left corner held and the released size persisted. Draw as placed saved the resized result. Seven lettering tests passed. Screenshot shown before commit.

NEXT (2026-12-11, Comic tab audit): Ronan reported Generate following into Layout and missing lettering tools. Style Lab could leave the shared Generate panel open, successful tests also entered shared Generate shots, and selecting a page take cleared lettering mode. Layout now hides render actions, leaving Style Lab closes its Generate panel, and successful style tests stay in Style Lab history. Lettering starts on editable art when available, keeps the tab while selecting takes, and keeps that art open after Draw as placed creates a new take. Compare, approval and page generation stay in Render. Keyboard shortcuts skip hidden controls and the tour opens the tab it describes. Verified in a throwaway desktop library with a ComfyUI stand-in: switched between two art takes, saw Speech, Shout, Thought, Caption and SFX, placed a speech balloon and saved the third take with Draw as placed. Ctrl+Enter in Layout sent no job; Final proof and the tour switched as intended. Five lettering tests passed. A live model lettering pass was not run. Changes awaiting visual review.

NEXT (2026-12-11, Style Lab preview layout): moved the workflow controls beside the preview at Ronan's request. The selected image stays fitted, with its actions and test thumbnails underneath. Desktop smoke at 1400 px verified that scrolling the controls by 348 px kept the preview at 427 × 554 px in the same position. The saved-workflow page generation and restart checks still passed against the local stand-in. Screenshot shown before commit.

NEXT (2026-12-11, Style Lab workflow controls): Ronan approved saving the full workflow with each test and explicitly applying it for future comic renders, with sizes from Layout. The app keeps a per-comic draft plus a workflow snapshot beside every new test image. It edits compatible LoRA branches and exposed settings from the copied ComfyUI graph. Desktop smoke with a local ComfyUI stand-in verified that a test at 640 × 512 used Pencil.safetensors at 0.65, Heun, Karras and 31 steps. After changing the draft to 9 steps, applying the saved test still sent 31 steps and the original LoRA and sampler settings on a comic render at its Layout size of 1024 × 1536. Reopening the app kept the image and restored its setup. The graph test verifies add, reorder and remove on standard branches. A live ComfyUI render remains unverified. Built and awaiting visual review.

NEXT (2026-12-11, Comic workspace): Ronan approved Style Lab first, Lettering after Layout, and a resizable Assistant dock. Build passes. Desktop smoke with a local ComfyUI stand-in returned two test images; after reopening both survived with their draft and the page render list stayed empty. A second comic had an empty Style Lab and switching back restored both tests. Generate settings sent the test prompt at the chosen 640 × 512 size. The Assistant stayed open with Generate and across tabs, retaining its test reply. Dragging the bottom-left handle widened it from 434 to 479 px at a 1400 px viewport. Test data only. ComfyUI was unavailable, so a real generation is unverified. Changes are awaiting visual review.

NEXT (2026-12-11, 2.1.0 published): DONE on Ronan's "Publish 2.1.0"; the two doc edits that say so are COMMITTED on redesign on his "Commit and push"; on main since PR #54 (2026-12-11). gh release create v2.1.0 --target d97539b (main, equal to redesign, clean tree, version 2.1.0), title "PromptWaffle 2.1.0", body = docs/RELEASE_NOTES_2.1.0.md without its first heading, marked latest, NO installer attached (his ruling: .bat only). Checked: not a draft, not a prerelease, 0 assets, releases/latest answers v2.1.0, so the app's What's new link opens it. FROM NOW: changes go under [Unreleased] in CHANGELOG.md, not [2.1.0]; update.bat users get main, which will run ahead of the tag.

NEXT (2026-12-11, GitHub wiki): the wiki is PUBLISHED; the three doc edits that say so are COMMITTED on redesign on his "Commit"; on main since PR #53 (2026-12-11) on his "Push to main". He saved a first Home page on github.com ("its done"), which created PromptWaffle.wiki.git; I cloned it (branch master), copied the 12 files of docs/wiki over it and pushed (wiki commit 28d5b46). Checked: the wiki's Home, Getting-Started, Comic-Pages, Data-and-Backup and Keyboard-Shortcuts answer 200, and Data-and-Backup has today's "If a file is damaged" section. docs/STATUS.md and the release notes' user-guide link now point at the wiki. To update it later: copy docs/wiki/*.md into a clone of the wiki and push, with gh as the credential helper.

NEXT (2026-12-11, damaged files, audit B5 and B6): picture sent, COMMITTED on redesign on Ronan's "Commit"; on main since PR #52 (2026-12-11) on his "Push to main". He said "Continue" with nothing queued; these were the two items docs/STATUS.md listed as needed before a release, so I took them (my choice, not his words). B5, rust/core/src/board.rs: a boards/app-state.json that does not parse made Boards::save, the sidebar save and the tour-flag save return the parse error for ever ("[pw] could not save the comic tour flag: EOF while parsing" in the log), and nothing told the user. NOW board::set_aside_damaged, called first thing in AppData::load (rust/app/src/main.rs), renames app-state.json / boards.json to <name>.damaged.json when they are not JSON or (app-state) not an object with object settings and uiState; the app then starts as with the file missing, and Main raises an error notice, which stays until closed. I first did this inside save (copy aside, use the template) and dropped it: the other writers in state.rs still failed until the first board save. B6, rust/core/src/comic.rs: read_all skipped a page or layout file that did not parse. NOW comic::unreadable lists them and the Comic view shows them under the page count (#comicUnreadable); new_page, duplicate_page and import_images take the names on disk (page_files) as taken, not only the readable pages; save_page copies an unreadable file it is about to write over to <name>.damaged.json. TESTS: boards.rs a_damaged_state_file_is_set_aside_and_saving_works_again, a_state_file_with_a_wrong_shape_counts_as_damaged; comic_projects.rs a_page_file_that_cannot_be_read_is_listed_and_never_written_over; whole workspace 20 groups ok. RUN on a throwaway library (scratchpad dmg-lib) with a cut-off app-state.json and a cut-off comics/pages/Page 2.json: both notices shown; the file was renamed at start; the tour flag saved (it had failed before); second start had no notice and four boards. SIDE EFFECT to know: with app-state gone the first-run tours show again, since their flags were in it. SEEN, not mine, not changed: adding a card logs Dioxus "Copy Value ... hoisted" warnings from ui.rs:306-309 in a debug build. NOT covered: a damaged board file under snippets/, a damaged render.json.

NEXT (2026-12-11, Workflow toolbar measured): COMMITTED on redesign on Ronan's "Yes"; on main since PR #51 (2026-12-11) on his second "Yes". The one layout PR #50 left unmeasured. Workflow view, 1280 to 2560 wide: one row (65 px) at all eight widths, words on Characters and Wildcards from 1500. To measure it, rust/app/tests/drive.mjs had to change: with the Workflow view open the debugging port lists two pages (ComfyUI's editor first) and the driver took the first, so every command went to ComfyUI; it now takes the page whose address contains "dioxus". Nothing in the app changed.

NEXT (2026-12-11, toolbar check): picture sent; committed and on main since PR #50 (2026-12-11) on Ronan's "Commit push to main". He said "Yes, check" (the Workflow toolbar and the folded library, left unchecked in PR #49). FOUND: Workflow and Comic views one row at every width tried, but (a) with the library widened (481 px, "Widen the sidebar") the Prompts toolbar still wrapped at every width but 1920, and (b) in Comic and Workflow, where the library is a 45 px rail, Characters and Wildcards were icons although there was room for their words. Both because the labels were chosen by window width. CHANGED in rust/app/assets/style.css: .board-header is a size container named toolbar, and the three label rules are @container rules on its width (1890, 1740, 1390) instead of @media on the window (2259, 2109, 1759); the narrow-sidebar rule stays @media 1599. MEASURED with drive.mjs at 1280 to 2560: Prompts, normal library: same as before the change (one row from 1500). Prompts, widened: one row from 1760 (was only 1920). Comic: one row throughout, words on Characters and Wildcards from 1500 (was 1760). View menu still opens on top, under its button (it is outside the toolbar element, so the containment does not touch it). Comic README picture retaken. NOT checked: the Workflow view after this change (it was one row before it, and has fewer buttons).

NEXT (2026-12-11, toolbar one row): pictures sent, COMMITTED on redesign on Ronan's "Commit"; on main since PR #49 (2026-12-11) on his "Push to main". He said "Yes, fix it" to the toolbar wrapping. TWO CAUSES, both in rust/app/assets/style.css. (1) .control-group is a column, and Generate and Assistant share one group, so Assistant sat under Generate at every width: the redesign block now makes groups rows. (2) The "Toolbar fits one row" breakpoints (1899, 1549) were set before Generate and Assistant were in the row, so it never fitted under about 2200: they are now 2259 (full labels above), 2109 (short labels above), a new 1759 (under it Characters and Wildcards are icons with their titles), and the narrow sidebar starts at 1599 instead of 1549. MEASURED with drive.mjs, Prompts view, button rows and header height: one row (65 px) at 1550, 1580, 1600, 1740, 1760, 1920, 2090, 2110, 2240, 2260, 2560; one row but tight (73 px) at 1500; two rows (109 px, was 148) at 1440 and 1280. The four README pictures were retaken at 1616 wide with the fixed toolbar. NOT checked: the Workflow view's toolbar, the window with the library folded.

NEXT (2026-12-11, pictures): sent to Ronan, COMMITTED on redesign on his "Commit"; on main since PR #48 (2026-12-11) on his "Push to main". He said "Cleanup images take updated pictures". The three README pictures were of 5 December (before Settings, the Assistant button, the status light, the Comic view); retaken from the debug build at 2.1.0, 1616 x 1039, with rust/app/tests/drive.mjs and a PrintWindow grab: screenshots/v2-main-window.png, v2-character-builder.png, v2-wildcard-studio.png (fresh starter library), and a new screenshots/v2-comic.png (the throwaway test comic "Mug Cat", art made earlier on his ComfyUI with the bundled Ideogram 4.6 workflow; its pages were renamed Page 1..6 through the app for the picture). README shows the comic picture. REMOVED from git: docs/screenshots/rust-m0-sidebar.png, a milestone-0 picture nothing shows (this log names it once, further down; it is in history). KEPT, in use: the four starter character portraits, the icon and logo. SEEN while taking them: the toolbar wraps to two rows with Generate above Assistant even at 1920 wide; the pictures show it as it is.

NEXT (2026-12-11, readme, wiki and git check): on Ronan's "Push to main cleanup git, check readme and wiki". README AND WIKI, found and fixed: Getting Started still said Settings holds "whether to look for updates at start" (gone with the updater) and its toolbar list lacked Assistant; README's Building section told how to build the installer (he wants none documented) and had no word on Settings or the status lights; Data and Backup said "2.0" and "when you run from source"; Home undersold the Comic page; both install texts now name Git, which the clone needs. The release notes linked to the GitHub wiki, WHICH DOES NOT EXIST (github.com/.../wiki redirects to the repository; the wiki's git repository is only created when a first page is saved on github.com, his to do): the link now goes to the README's user guide. GIT, found already clean: two branches (main, redesign) here and on GitHub, no stash, no extra worktree, no stale remote ref, no open PR; the only thing done was git gc on this clone (3609 loose objects packed). LEFT: tag "1.5.1" has no v where the others do; it is the published release's tag, so it stays.

NEXT (2026-12-11, no exe installer): COMMITTED on redesign on Ronan's "Commit"; on main since PR #47 (2026-12-11), with the readme and wiki check above. Asked whether to make the README announce an installer, he said: "I don't want an exe installer right now a .bat will suffice until we are ready". This is his ruling of 2026-12-05 again (promptwaffle-bat-launcher memory); I had drifted from it by offering to rebuild the installer and writing release notes around it. PUT RIGHT: docs/RELEASE_NOTES_2.1.0.md now describes running from source (clone, launch.bat, update.bat) with no installer, checksum or SmartScreen lines; Settings' sentence says to run update.bat; the app menu entry is "What's new" (it was "Get the latest version", which promised a download that does not exist) and still opens the releases page; README and Getting Started already said "no installer for 2.x yet" and are unchanged. The installer in dist-rust (git-ignored) is left on disk, unused.

NEXT (2026-12-11, release notes): docs/RELEASE_NOTES_2.1.0.md written on Ronan's "Write the release notes for 2.1.0" and committed on redesign on his "Commit"; on main since PR #46 (2026-12-11) on his "Push to main". Written for a 1.5.1 user, since 2.0.0 was never published and no 1.x install is told about 2.x any more. BEFORE PUBLISHING: its SHA-256 line is for the installer built 2026-12-11 from 8c5365c and must be redone if the installer is rebuilt; README and docs/wiki/Getting-Started.md still say "There is no installer for 2.x yet", which stops being true on publishing. NOT tested: installing over 1.x, the app on Windows 10 without WebView2.

NEXT (2026-12-11, serde_json update): DONE, COMMITTED on redesign on Ronan's "Commit"; on main since PR #45 (2026-12-11) on his "Push to main". The installer in dist-rust predates it and must be rebuilt before publishing. He said "Do the serde_json update" (audit B7; it had waited because it downloads from crates.io). cargo update -p serde_json -p serde changed only Cargo.lock: serde_json 1.0.154 -> 1.0.157, serde, serde_core and serde_derive 1.0.229 (yanked) -> 1.0.230. RUN: build; all tests (20 groups); cargo audit --no-fetch against the advisory list of the same day: no vulnerability, five warnings in transitive crates (fxhash, paste, proc-macro-error unmaintained; glib, rand 0.7.3 unsound); the debug build read the test library (3 comics, 6 pages, 6 cards, 7 folders) and wrote a setting. The line is under [2.1.0] in the changelog, which is still unpublished.

NEXT (2026-12-11, stale files): DONE, COMMITTED on redesign on Ronan's "Yes"; on main since PR #44 (2026-12-11) on his "Yes, update the Gitgore so we don't commit stuff not a part of it", which also put PRODUCT.md in .gitignore (so the LEFT ALONE list below no longer has it untracked). He said "Do a cleanup on the stale files" (audit R5, R6, R7). Sent to the Recycle Bin, not deleted for good: dist/ (360 MB, the Electron 1.5.2 build of 3 December, git-ignored; 1.5.2 was never published and can be rebuilt from tag v1-electron-final) and CLEANUP_AUDIT.md (the Electron-era audit, git-ignored; the one fact in it still needed, the pre-rewrite history backup at F:/Cursor Projects/Promptwaffle-history-backup-2026-12-03.bundle, is in the promptwaffle-phased-cleanup memory). .gitignore now covers .agents/, .claude/, .codex/, .impeccable/ and *.mp4, so git add -A can no longer commit them. package.json's output folder is dist-rust (the script already passed it). Local main fast-forwarded to origin/main (it was 149 behind). LEFT ALONE, his files: PRODUCT.md (out of date, untracked), promptwaffle-demo.mp4 (now ignored, not moved), dist-rust/ (today's 2.1.0 installer), node_modules/, rust/target/.

NEXT (2026-12-11, no latest.yml): BUILT, COMMITTED on redesign on Ronan's "Yes commit"; on main since PR #43 (2026-12-11) on his "Yes". Asked whether the 2.1.0 release should carry latest.yml for 1.x installs, he said "Yes leave out". package.json: build.publish is null (electron-builder then writes no latest.yml) and nsis.differentialPackage is false (no .blockmap, which only an updater reads). scripts/build-rust-installer.js fails if a feed file appears anyway and prints only the .exe. RUN: node scripts/build-rust-installer.js built dist-rust/PromptWaffle-Setup-2.1.0.exe with no latest.yml and no blockmap (tools were already in electron-builder's cache; nothing was downloaded). The old dist-rust (2.0.0 installer, git-ignored) was replaced by the build. Consequence he accepted: 1.x users are not told about 2.x. NOT run: the installer itself.

NEXT (2026-12-11, updater removed, version 2.1.0): BUILT, COMMITTED on redesign on Ronan's "Commit" after the screenshots; on main since PR #42 (2026-12-11) on his "Push to main". rust/app/examples/fake_installer.rs, the old updater test's stand-in installer, went in the same push. His words: "Update the release number, use whatever is the logical way of doing it. We're gonna remove the updater completely. I think with all the security issues lately, it'd be better if they actually go and just download the new version." DONE: rust/app/src/update.rs, rust/core/src/update.rs and core/tests/update.rs deleted; gone with them the check at start, Install Later on quit, the three update boxes, Check for updates in the app menu, Ctrl+Shift+U, Settings' Check at start and Check now, AppSettings.check_updates (an old file's checkForUpdates is left alone and unread), PW_UPDATE_BASE, PW_TEST_OPEN=downloading, and the update styles. IN THEIR PLACE (my addition, not asked for; easy to drop): "Get the latest version" in the app menu and "Releases page" in Settings open github.com/.../releases/latest in the browser (ui::open_releases); the app itself asks that address nothing. VERSION: 2.1.0 in rust/Cargo.toml, package.json, package-lock.json; CHANGELOG's Unreleased became [2.1.0] - 2026-12-11 (2.0.0 stays as the from-source rewrite of 4 December, never published), with the entries about updater fixes taken out and the removal under Removed. NOT DECIDED, his call: scripts/build-rust-installer.js still writes latest.yml, which makes 1.x installs offer the update through their own Electron updater (see the promptwaffle-update-feed memory: not to be changed without asking). NOT run: the installer build.

NEXT (2026-12-11, click-through with drive.mjs): Ronan said "Yes, test it". The day's untried interface work was driven in the debug build (throwaway library, fake ComfyUI on 8189, PC still locked). PASSED: Page tab (each heading opens and closes, stays open across pages, shows the changed value after the right-to-left tick and the chapter box); Prompt and run (opens; Prose / Moss changes its line; the two ticks give "some lettering held" / nothing / "no lettering drawn"); Settings (opened from the app menu; Check at start and page format saved to app-state.json as checkForUpdates and comicPageFormat; a new comic came out 1536 x 512 with Strip chosen; Assistant on, Test against a dead address; Keyboard shortcuts; Done); the empty-page hint and the "No panel is described yet" question (no run started on Cancel); three duplicates named copy, copy 2, copy 3; status light red then green within 10 s with the panel wording; Moss layout on the Ideogram workflow warned on the first press (no POST /prompt), sent on the second, and the lost run was reported about 10 s later. FOUND AND FIXED (committed on redesign on his "Commit and push"; on main since PR #41, 2026-12-11, on his "Yes"): the Assistant's unreachable-server message showed "(os error 10061)"; assistant.rs now passes it through ui::plain_error. NOTED, not changed: Keyboard shortcuts from Settings replaces the Settings dialog, so closing it does not return there; the app menu still lists the entries Settings also has. NOT run: Open folder, Back up, Restore, Verify, Check now (they open Explorer, file dialogs or GitHub), the "Page size not applied" notice, the Comic tour.

NEXT (2026-12-11, Escape and Cancel): BUILT, COMMITTED on redesign on Ronan's "Commit"; on main since PR #40 (2026-12-11) on his "Push to main". Audit X2, X3, X4. X2: update.rs has a Cancel button on "Downloading update" (static WANTED counter; the reader wrapper WhileWanted fails its next read once the counter has moved, and save_verified removes the .part) and update::dismiss for Escape on all three boxes. X3/X4: tutorial.rs close_top takes where Escape was pressed (the key script sends Close, ClosePanel when focus is in a .generate-panel, CloseTyping when in a text box elsewhere); new Ui.comic_escape holds the open Comic view's callback (menu / name box, then Compare, Place lettering with its picked row first, Final proof); panels hide last, and not while typing elsewhere. The key script no longer sends Close while a tail is being aimed, words are typed on the page, or a <dialog> is open (they take their own Escape). The Comic menu list joins the context-menu arrow keys. New test switch PW_TEST_OPEN=downloading. HOW IT WAS RUN WITH THE PC LOCKED: start the debug build with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333 and drive it with node rust/app/tests/drive.mjs (steps eval:<js>, key:<Key>, wait:<ms>); real key events reach the app. Run this way: every case above, Cancel and Escape during a download from a local slow feed (nothing left in the pending folder, a second download starts clean). NOT run: Escape with a lettering row picked, Escape on "Update ready" (it is Install Later, which would start the fake installer on quit).

NEXT (2026-12-11, small Comic fixes): BUILT, COMMITTED on redesign on Ronan's "Commit" after the screenshot; on main since PR #39 (2026-12-11) on his "Push to main". Audit U3, U4, U5, U8. U3: #comicEmptyHint over the Layout sheet when no panel has text. U5: Generate page on a page with no described panel opens a Confirm ("Generate anyway"); new Pending::Run(EventHandler) so the button is not red (DeleteComicPage was the only generic handler and is styled as danger). U8: core comic::duplicate_page strips trailing " copy" / " copy N" before naming, so a copy of a copy is "Page 1 copy 2" (unit test a_copy_of_a_copy_is_numbered_not_named_copy_copy; audit suggested "next free Page N", not done: it would drop a page's own title). U4: the no-workflow message in generate.rs points at the bundled workflows. Run: unit test; the hint seen on a fresh comic (PW_TEST_OPEN=comic). NOT run: the question dialog, the reworded message, a duplicate made in the app.

NEXT (2026-12-11, Comic Page tab): BUILT, COMMITTED on redesign on Ronan's "Commit" after the screenshot (he approved a mockup with "Build it"); on main since PR #38 (2026-12-11) on his "Push to main", untried by hand. Audit U2, U9, U13. comic.rs: the Page tab is the page name plus four folded sections drawn by fold() (Layout and format, Look, Cast, Chapter), each heading showing its current value; open state is a [bool; 4] signal, kept while the Comic view is mounted, not across restarts. The layout card moved from above the tabs' body into the first section. Footer step 1: hint "<workflow> · N of M panels described"; the Prose / Moss toggle, negative prompt and "Draw in the art" ticks moved into the run-settings details, now "Prompt and run · <mode> · seed · <lettering held>"; the Art only button removed (the two ticks do it). DIFFERENT FROM THE MOCKUP: the mockup drew the three steps at the top of the tab; they were already a footer pinned under every tab, so they stayed there. Test switch: PW_TEST_SETTINGS became PW_TEST_OPEN=settings|comic|comic-open (ui::test_open). Run: built; Comic view captured with sections closed and open (PrintWindow, PC locked). NOT run: pressing a section heading, anything inside Prompt and run, the Comic tour over the new layout.

NEXT (2026-12-11, ComfyUI warnings): BUILT, COMMITTED on redesign on Ronan's "Commit"; on main since PR #37 (2026-12-11) on his "Push to main". Audit C1/C2. C1: core comfy::loads_moss (a model-file input value containing "moss"; unit test with the bundled graph's two file names and an SDXL graph whose prompt says moss). generate::queue_prompt: a comic run with Output::Moss on a workflow that does not load one is refused once with the reason (Gen.moss_warned, reset in adopt when the workflow changes; the batch is cleared so Generate all pages stops there); the next press sends it. C2: when put_canvas_size returns None for page art, an info toast says the page size was not applied and the run goes on. NOT run in the app (PC locked, no clicks): both messages, the second press, the batch stopping.

NEXT (2026-12-11, Settings dialog): BUILT, COMMITTED on redesign on Ronan's "Commit" after the screenshot (he approved the mockup with "Build it"); on main since PR #36 (2026-12-11) on his "Push to main". Audit T1/T2. app/src/settings.rs SettingsModal (Modal::Settings; app menu ▸ Settings…, the old menu entries stay): ComfyUI address + light; Assistant on/off, server, model, Test, unload; "A new comic starts on" (page format); data folder + Open folder; Back up/Restore/Verify; "Check at start" + Check now; tours and shortcuts. Panels and dialog write through the same functions: generate::set_address, assistant::{set_enabled,set_address,set_model,set_unload,test_connection}. New in core: state::AppSettings {check_updates, page_format} in app-state.json settings.checkForUpdates / settings.comicPageFormat (load_app_settings, save_app_settings; save_tutorial generalised to save_fields); comic::first_layout(library) used by load_page's empty-comic fallback and comic_projects::create; update::check_at_start returns early when check_updates is false. Test hook: PW_TEST_SETTINGS opens the app with Settings showing (the PC was locked; window captured with PrintWindow). Run: unit test settings_dialog_choices_are_kept_and_change_a_new_comics_first_page; dialog seen open with real values. NOT run: every control in it (no clicks possible), Escape, the menu entry, a new comic in a chosen format in the app, the start-up check staying quiet when off. Not in it by choice: theme, font size, timeouts, moving the data folder, API key/think/temperature (stay behind the Assistant's gear).

NEXT (2026-12-11, status lights): BUILT, COMMITTED on redesign on Ronan's "Commit" after the toolbar screenshot; on main since PR #35 (2026-12-11) on his "Push to main". Audit S1/S3/S4. generate::use_status_lights (started in Main) asks ComfyUI /system_stats every 10 s (3 s timeout) and calls assistant::check_online (GET /models; nothing asked while the Assistant is off; a server not on this computer only while its panel is open). Gen.online / Assistant.online are Option<bool>, written only on change. generate::light draws the dot; on the Generate and Assistant buttons (title says the address), under the ComfyUI address field, on the Assistant's connection line, in the Workflow bar. Lost run: while a run is pending, every fifth second /queue is read (core comfy::in_queue, unit test); in neither queue nor history twice running = "ComfyUI no longer has this run". Run: test app against a fake server on 8189: both lights red with nothing answering, green within one round of it starting. NOT run: the panel wording, the Workflow bar wording, a lost run, a batch that loses a run (his PC was locked: window captured with PrintWindow, no clicks possible). Not done: S2 Assistant error wording, S5, S6.

NEXT (2026-12-11, updater safety): BUILT, COMMITTED on redesign on Ronan's "Commit"; on main since PR #34 (2026-12-11) on his "Push to main" (he chose "Updater safety" from the audit; no visual change). Audit B2: core update::save_verified streams the installer to <file>.part, hashes as it goes, stops past latest.yml's size (1 GiB when none), renames only on a sha512 match, leaves nothing on failure; app download() uses download_agent() (30 s on connect, response and each read; no total limit). B3: use_install_on_quit compares the event's window id with the main window's, so closing the floating viewer no longer runs the installer. B4 in part: repo() honours PW_UPDATE_BASE only in debug builds. Signing NOT done: needs his certificate or a minisign key. Run: unit test for save_verified (right bytes kept, wrong hash and oversize refused, nothing left behind); the ignored test update::tests::downloads_from_the_feed against a local python feed that sent 2 MiB over 40 s (old code died at 30 s): saved, 100%. NOT run: the three dialogs by hand (the PC was locked, computer use saw a black screen), Install Later then closing the viewer, a real GitHub release.

NEXT (2026-12-11, overnight run): Ronan went to bed with "continue on until done, make most logical best choices", then a full system audit. Taken as leave to commit to redesign without showing first; NOT as leave to push to main (that stays his word). Done and COMMITTED on redesign; on main since PR #33 (2026-12-11) on his "Push to main" the next morning, with the audit fixes below: (1) chapters as PDF bookmarks (comic_book::pdf writes an /Outlines tree after the page objects, "Opening" for pages before the first chapter, /PageMode /UseOutlines); run live: exported the 6-page Mug Cat test book, pypdf read bookmarks The Mug -> page 1, The Fall -> page 5. (2) Book.language (stored only when set; Book::language_tag falls back to "en" unless the text has the shape of a tag) written to EPUB dc:language, PDF /Lang, CBZ LanguageISO; field comicBookLanguage in Final proof; run live with "ja", read back from the PDF. (3) Backups keep imported pictures: backup::imported_renders adds renders whose output is Imported; generated renders and the trash stay out. My choice of "imported only" (his open question 5 from the 2026-12-10 audit was never answered; approved or lettered renders are NOT backed up). Unit test restores into an empty library; not run in the app. (4) Naming: lettering tool and list say Caption (was Narration), "take" -> "render" in one message and the wiki, cast group "From a deleted comic" (was "Unavailable project"). Shout (tool) vs Burst (shape) left: different things. The full audit is docs/AUDIT_2026-12-11.md. Audit fixes committed the same night (redesign only): scripts/build-rust-installer.js no longer copies boards/app-state.json into the starter library (root cause of "tour did not start on a fresh library" from the 2026-12-10 audit: that file is git-ignored local UI state in this checkout with tutorialShown true, and both the installer and a run from this checkout seed from it; a clean clone has no such file). I also set tutorialShown to false in this checkout's local, ignored boards/app-state.json before finding it was untracked; with it false the tour was seen starting on a fresh library. Installer not rebuilt; images::remove_image deletes only inside the data folder (unit test); generate.rs editor step-aside selector gained dialog[open] (NOT run); ui::plain_error says "nothing is answering at that address" for os error 10061; three wrong doc claims fixed; docs/STATUS.md and docs/ARCHITECTURE.md written; board_markup.rs header corrected. NOT done, left for Ronan: cargo update for the serde_json advisories, .gitignore, deleting dist/ and stale files, the updater findings, everything medium or large in the audit.

NEXT (2026-12-11, comic tour): BUILT, RUN LIVE, SHOWN, COMMITTED on Ronan's "Commit"; on main since PR #32 (2026-12-11) on his "Push to main" (he chose "Tour for Comic" from the audit list; steps, wording and the auto-open are mine). A second tour in app/src/tutorial.rs: COMIC_STEPS (9, title + text) and COMIC_TARGETS; ui.tour_comic says which tour ui.tour is stepping. tutorial::start_comic opens it, clicks the Layout view and the Page tab first (its targets live there) and saves tutorial.comicTutorialShown (core state::save_comic_tutorial_shown; StartupState.comic_tutorial_shown). Opens by itself 0.7 s after the Comic view is first shown (ComicWorkspace hook), so an existing library sees it once. Comic menu entry comicTour; tutorial::start (Restart tour, Ctrl+Shift+T) runs it instead of the first-run tour while the Comic view is open, since that tour's targets are not on screen there. TOUR_JS now scrolls the target into view (block nearest) before placing. Live on the throwaway library: auto-open on first visit, all 9 steps placed beside their targets, finish toast, no auto-open on the second launch, the menu entry, Ctrl+Shift+T. Not run: a comic with no pages or an empty library, a small window, the tour over an open Final proof view.

NEXT (2026-12-10, chapters): BUILT, RUN LIVE 2026-12-11, SHOWN, COMMITTED f0a614b on Ronan's "Commit"; on main since PR #31 (2026-12-11). Live on the throwaway Mug Cat library: typed "The Mug" on page 1 and "The Fall" on page 6 in comicPageChapter; both head their page in the rail and on the Final proof card. Not run live: script import/export with Chapter, an exported EPUB opened in a reader. CHANGELOG and docs/wiki/Comic-Pages.md "Chapters" written. Design (usage limit hit mid-step; Ronan chose "Chapters" from the audit list, the design is mine). Page.chapter = title of the chapter that starts on that page (empty = none; moves with the page; duplicate_page clears it; new_page does not copy it). Script: `Chapter: title` just before a Page line; refused at end of script, twice in a row, or empty. Script export writes it. comic_book: ProofPage.chapter; EPUB nav nests pages under chapters, pages before the first chapter under "Opening"; a book with no chapters is unchanged. PDF outline and CBZ not done. UI (compiles, never looked at): input comicPageChapter in the Page card, .comic-chapter-head heading in the pages rail (the rail buttons lost their key: attribute to allow it), chapter name in the Final proof card foot. Core tests 170 passed (two new). STILL TO DO: run the app and look at the rail heading, the input and the proof card; CHANGELOG and docs/wiki/Comic-Pages.md entries; screenshot to Ronan; commit only on his word.

NEXT (2026-12-10, comic shortcuts): COMMITTED on redesign on Ronan's "Commit", which also accepted the keys I picked; on main since PR #30 (2026-12-10). All in the KEYS script in app/src/tutorial.rs, before the workflow keys: when .comic-workspace is on screen, no <dialog> is open and focus is not in a .generate-panel (Generate, Assistant), a key clicks the button that does the job by id, so a disabled button means nothing happens. PageUp/PageDown = page before/after; Alt+PageUp/PageDown = comicPageEarlier/Later; Ctrl+Shift+N = comicNewPageBtn; Ctrl+D = comicDuplicatePageBtn; L/R/P = layout/render/final proof; Delete = comicRemovePanelBtn; Ctrl+Enter = comicGenerateBtn; Ctrl+Shift+Enter = comicApproveRender. Letters, Delete, Ctrl+D and page keys are off while typing; Ctrl+Enter works from a text box. Ctrl+N is still New snippet everywhere. tutorial::SHORTCUTS has a Comic group (5 groups now). Live: PageDown, L, R, Alt+PageUp, Alt+PageDown, Ctrl+D, P all did their job. NOT run live: Ctrl+Shift+N, Delete, Ctrl+Enter, Ctrl+Shift+Enter, and the Assistant keeping its Enter.

NEXT (2026-12-10, comic trash): COMMITTED on Ronan's "Commit"; on main since PR #28 (2026-12-10). Own trash folder, not the Windows Recycle Bin (my choice: no new dependency, and Put back knows where things go; he was told and committed it as it is). core comic::bin / trash / restore / empty_trash, TrashKind {Page, Render, Comic, Layout}. An entry is comics/trash/<secs>-<n>/ with item.json (kind, name, deleted, homes) and payload0.. moved by rename. delete_page (page file + renders/<id>), delete_render, delete_layout and comic_projects::delete now call bin. Pages and renders use the comic's own data folder; comics and layouts the library. restore refuses when a home path exists again, when a render's page is gone, or when item.json names a path outside comics/. backup::walk skips comics/trash. UI: Comic menu Trash… (dialog comicTrashDialog, Put back, Empty trash… with a second click); the four delete confirmations now say it goes to the trash. Nothing empties the trash by itself. Live: deleted a rendered page, saw it in the dialog, Put back returned it to its place with its render. NOT run live: render, layout and comic deletes, Empty trash, a refused Put back (all unit-tested). Core tests 168 passed.

NEXT (2026-12-10, right-to-left panels): COMMITTED on Ronan's "Commit"; on main since PR #27 (2026-12-10). Layout.rtl (stored only when true). Layout::reading_order reverses each tier when rtl; rows() and places() stay left-based because they say where a panel is. Page::set_layout and Layout::on_page keep the page's direction. Prose prompt adds one sentence saying the page reads right to left. Script: `Reading: right to left|left to right` before Page 1; export writes it. UI: checkbox comicPageRtl under the format list. It is per page and inherited by New page / Duplicate, like the format; Book.rtl (which way the exported book turns) is a separate switch and import does NOT set it; both are my choices; he was told and committed it as it is. Toggling on a written page renumbers panels and leaves text in its box. Live: ticked on a 2x2 page, numbers became 1 top-right, 2 top-left, 3 bottom-right, 4 bottom-left; Ideogram 4.6 drew each shot in its own box. NOT run live: script import with Reading, lettering by model on an rtl page, Moss layout. Core tests 167 passed.

NEXT (2026-12-10, generate all pages): COMMITTED on Ronan's "Commit"; on main since PR #25 (2026-12-10). core comic::art_queue(data, output, style, people) = pages with no render plus their prompts, and the pages left out with the reason. generate.rs: Gen.batch = Some((page, total)); generate_comic_pages runs generate_comic per page, waits until not busy, stops when batch is cleared (cancel() clears it), when a run was not sent, or when the status is failed. UI: Comic menu entry comicGenerateAll with the generic confirm (its button is the red one, same as deletes; not restyled), rail line comicBatch with Stop. Live on his ComfyUI with bundled Ideogram 4.6: 2 waiting pages made in turn (rail showed "Generating page 1 of 2"); Stop 8 s into a second batch left both pages without a render and the ComfyUI queue empty. NOT run: a failing run mid-batch, Moss layout mode, a page left out. Only pages with NO render are queued, by my choice; he was told and committed it as it is.

NEXT (2026-12-10, page formats): COMMITTED on redesign on Ronan's "Commit", which also accepted the five sizes I picked; on main since PR #23 (2026-12-10). comic::FORMATS = Comic page 1024x1536, Strip 1536x512, Tall scroll 768x2304, Square 1024x1024, Landscape page 1536x1024. No new stored field: a page's Layout already carried width/height, New page and Duplicate copy it. tiers_on / presets_for(width,height) (strip: panels in a row; tall: stacked), layouts_for, Layout::on_page (same kind: stretch with margins kept; to or from strip/tall: that format's preset with the same panel count, else one row / one stack), format_named, script `Format:` line before Page 1, ArtPass::size. generate.rs: a comic art run (not an edit of a render) calls put_canvas_size with the page size; a workflow with no settable size is sent as it is. comic_lettering.js type scale is now sqrt(area / (1024*1536)), the same as before on any 2:3 page. UI: select comicPageFormat above the layout list. Live against his ComfyUI with the bundled Ideogram 4.6 graph: a 4-panel strip at 1536x512 and a 4-panel tall scroll at 768x2304 both came out with the right panels; Draw as placed lettered the strip (type reads a little small there). NOT run live: Moss layout on a strip or tall page (unit test only), export of a book with mixed page sizes, right-to-left (still export-only). Core tests 164 passed, node lettering tests 5 passed.

NEXT (2026-12-10, bundled art workflows): COMMITTED on redesign on Ronan's "Commit" (he chose "Bundled art workflow" from the audit list); on main since PR #22 (2026-12-10). Two API-format graphs of plain ComfyUI nodes in rust/app/assets: ideogram46_art.json (12 steps, Ideogram4Scheduler, EmptyFlux2LatentImage) and moss_art.json (KSampler 30 steps, CFG 3, euler/simple, AuraFlow shift 5, own negative prompt). Prompt in node 5, size in PrimitiveInt 30/31. generate::ART_WORKFLOWS + use_bundled_art: buttons Use Ideogram 4.6 / Use Moss in the Generate panel and in the Comic no-picture guide. On click ComfyUI's /object_info is asked for UNET/CLIP/VAE lists; each file is matched by base name (Ronan keeps Moss under moss\), a missing one is named. Live on a fresh library against his ComfyUI: Moss layout page (4 panels, 1024x1536) done in 42 s; Ideogram 4.6 Prose page done inside 75 s. Moss drew a stray sound-effect word with Art only on (model behaviour). The workflows/comic UI graphs are still loaded by nothing; these two are separate and need no LoRA Manager or PromptWaffle node. Core test the_bundled_art_workflows_take_the_prompt_the_seed_and_the_page_size.

NEXT (2026-12-10, comic audit quick wins): COMMITTED on redesign together with Codex's work below, on Ronan's "Commit with Codex's"; on main since PR #21 (2026-12-10). Character swap is committed unfinished (Codex's proof note below). The assistant session's tightened render-check instructions in assistant.rs were left out, uncommitted. Audit of the Comic view as a comic-making tool was reported in chat (no file). He said "Start on the quick wins". Done in the tree: garbled text in generate.rs fixed (14 spots, all in Codex's uncommitted lines, so it cannot be committed apart from his work); comic.json that cannot be read is copied to comics/comic.damaged.json before it is overwritten; Duplicate page (core duplicate_page, rail button comicDuplicatePageBtn, placed after its source, no renders/approval/note); Import script links library characters named on a page into its cast (same name match as the Assistant); seed words are Random/Fixed/Incremental/Decremental in both Generate and Comic (SeedMode::label; saved names unchanged); page count counts the unsaved first page; hint points at the Layout view; page delete says it cannot be undone; saved-layout delete now asks. Wiki Data-and-Backup lists comics, comfyui, assistant and says imported pictures are not in a backup. README line 15 left alone: no 2.0 release is published (latest is 1.5.1), so 'no installer yet' is right and that audit finding was wrong. Checked: comic_projects tests 9 passed (two new), app builds, live run of duplicate, count, both delete dialogs and the footer text. NOT run live: cast linking on import, the seed dropdowns. Preset removal left without a confirm (lettering keeps its look).

NEXT (Character swap proof): Signal at the Cistern originals use Ivo and Lena. Kade and Mira portraits and sheets were generated from Character Builder cards and assigned. Whole-page Ideogram missed second panels and mixed the two roles on page 2. The rebuilt workflow runs one identity per panel and composites back into the original page. Page 1 panel-wise swap reached both panels. The remaining comparison jobs are running against the isolated swap-comic-panel-library.

Generate size presets (2026-12-10): Seven aspect ratios from the reference and 1–6 MP sit beneath the board Width and Height controls. 1 MP uses a 1024 × 1024 pixel budget and sizes are rounded to 16-pixel steps. The desktop test kept 2 MP when switching aspect ratios. ComfyUI rendered 2:3 at 1184 × 1776, and Reset restored the workflow dimensions. All 14 focused tests passed.

Generate image controls (2026-12-10): Generate accepts a board-only width and height override, including the Resolution Master controller on the local 59-node workflow. It preserves all graph links and original workflow defaults. In an isolated desktop run, the same controller was used with the Moss V1 graph and generated a 512 × 768 portrait. Assign image wrote that render byte-for-byte to each slot on the selected character in turn, leaving the other character and prior slot intact. Reset restored the original workflow dimensions. All 23 focused Comfy and Characters tests passed.

Character project folders (2026-12-10): Character Builder uses comic project IDs as folder assignments and shows legacy characters in Shared. Saving a folder assignment preserves the character ID, file, and cast links. The two existing image slots now mean Display image and Reference sheet; the sheet keeps its original bytes and is ready for later Ideogram wiring. Verified in an isolated desktop run that Lan moved from Shared to Fablestar with his existing cast link and avatar, a 940 × 360 sheet saved byte-for-byte, and a new Vexa created from the comic went into Fablestar and joined its cast. All 36 focused Character, Comic, and Comic Projects tests passed.

Comic art controls (2026-12-10): Art only is beside Generate page and controls both first-pass lettering flags. A page-level Negative prompt override is shown only for a detected separate writable negative branch. The real desktop generated Fablestar page 1 at 512 × 768, seed 184625, 20 steps, with its prior positive prompt unchanged and zero lettering items. The negative reached Moss and reduced stray glyphs, with some remaining. The 32 focused Comfy and Comic tests passed.

Art-only lettering check (2026-12-10): Fablestar page 1 with Text and SFX off generated no scripted lettering in either Moss layout or Prose. The panel art direction still said “for type.” At 512 × 768, 20 steps, CFG 3 and seed 184625, Moss generated stray glyphs. A text/balloon negative reduced visible glyphs but left a cluster at lower left and changed the composition. Both output files are in PW_Comic/Validation/74e6d62a. The Moss V1 graph has a Negative prompt node, and the Ideogram V1 graphs use positive-only guidance.

PW Comic workflows (2026-12-10): Moss, Ideogram 4.6 T2I, and Ideogram 4.6 Edit V1 are installed in the local ComfyUI workflow library. Source and setup are in workflows/comic. The ComfyUI editor exported one and six edit inputs as expected. PromptWaffle core verified prompt/seed injection and the explicit Image 1 source choice for the six-image graph. Local live renders passed for Moss Prose, the saved three-panel Moss layout, Ideogram T2I, and both edit configurations. Both edits preserved the exact 377 × 571 source dimensions. Tests used reduced steps and resolution, with empty user LoRA stacks. Output subfolders are PW_Comic/Validation/8c20a71d and PW_Comic/Validation/50753e68.

NEXT (Final Proof: BUILT and RUN in the test app, UNCOMMITTED, shown to Ronan, waiting on his word, 2026-12-10). Run on the default comic of the scratch library (4 pages): drag a page to first place, Earlier/Later, note, approve, book details all kept across a restart; all four exports written and read back with Python zipfile/minidom and pypdf (EPUB mimetype first and stored, 7 XML files well-formed, details in the OPF; ComicInfo.xml; PDF 4 pages with title/author, page image 1776x2368). NOT checked: epubcheck (not installed) or a real e-reader. Two bugs found and fixed in the run: text fields bound to saved text lost typing on a redraw (now given their text once), and mousedown selected page text. CHANGELOG and wiki updated. Earlier note: Ronan's answers: lives in the Comic top bar; all four formats (EPUB, CBZ with ComicInfo.xml, PDF, image folder) in the first version; an unapproved page warns and is still exported. Core: `rust/core/src/comic_book.rs` (proof list, export), `Comic.book`, `Page.note`, `comic::placed_order`, `image` crate added to core for sizes and PDF (pages stored as JPEG quality 92 at 300 per inch; EPUB language is fixed "en"). App: `rust/app/src/comic_proof.rs`, a "Final proof" button in `comic.rs`, CSS at the end of style.css. Core test `the_book_is_bundled_in_every_format_with_its_details` and the order test pass; app builds. Still to do: run it in the test app (grid, drag, note, details, each export opened in a real reader), CHANGELOG and wiki, screenshot to Ronan before commit. The working tree also holds uncommitted work by Codex (character swap, Generate size controls, character folders, art-only controls, workflows/comic) and by the assistant session (assistant.rs); the same files are shared (comic.rs, style.css, core comic.rs), so commits must be split by hunk or agreed as one. Whole core suite passed with all three sets of changes together (148 tests) at the time of this note. Original request follows.
NEXT (Final Proof tab: ASKED FOR by Ronan 2026-12-10, mockup shown): his words: "another tab this is a Final Proof tab and it shows all the pages, lets you re arrange make comnments, meta data to add if wanted and then bundling for output in different formats a person might use", with a friend's line about full EPUB packaged comics readable on any device. What exists today to build on: page order in comic.json (`Comic.order`), an approved render per page (`Page::approved_render`), and CBZ export of all or approved pages (`comic_projects::export`, zip crate, no metadata). My mockup put it as a fourth view in the Comic top bar after Place lettering: left a grid of every page's chosen render with approved/not and a note marker, drag to reorder, a note box and Open page/Approve for the chosen page; right "Book details" (title, author, series, issue, summary, reading direction) and "Bundle" (EPUB, CBZ, PDF, image folder) with one Export book button and a warning when a page is not approved. Proposed first slice: the view with grid, reorder, notes and details, plus EPUB (fixed layout) and CBZ with ComicInfo.xml, both writable with the zip crate already in core; PDF and image folder after. Open questions put to him: where the tab lives, which formats first, whether an unapproved page blocks export. main = redesign through PR #19.

NEXT (model finish and the art, MEASURED 2026-12-10; Ronan's ruling: "Leave it", no mask to be built unless a page shows a change visible without zooming. With this the lettering redesign proposal has no open slice; untried: picking the bundled fonts from the Font list, undo of move/resize/rotate/delete, a real generated multi-panel render): how far does Letter with model (bundled Ideogram 4.6 edit) move the art outside the lettering? Witches test page, 1776x2368: original (Imported 1) against the model take (Image edit 7), ignoring a mask of where the hand-lettered take (Lettered 6) differs from the original, grown by 30 px (6.6% of the page). Outside that mask: median difference 0, mean 0.10 of 255, 99th percentile 2; 0.26% of pixels differ by more than 4 and 0.06% by more than 16. So the art is already put back: the graph's own Ideogram46Snapback node (change_threshold 15, blur 8, feather 60, shade_match) does it. What is left is ONE stray patch about 60 px across at roughly x 620, y 930, away from any lettering: three brush hatch strokes under the top witch's coat redrawn lighter and thinner. Visible only zoomed in. One page, one run. An exact fix would be for the app to keep the model's pixels only around each placed piece (it knows every piece's box and tail) and take the rest from the original; not built, because it adds a compositing step and could clip a balloon the model drew larger than the hand one. Pictures: rust/target/comic-letter-drift.png (difference x6, lettering areas dimmed) and comic-letter-drift-patch.png (original, hand, model).

Built-in assistant, first slice (2026-12-10, committed on redesign after Ronan's "Yes, first slice" and "Commit"; not on main): an Assistant panel in the Generate panel's place that writes a comic script with a local model. It came from a Discord exchange Ronan pasted (marduk191 asked why the agent is not inside the app). Agreed scope: local and keyless only, one task, suggest-only. It speaks the OpenAI chat format over ureq (`/v1/models`, `/v1/chat/completions`, not streamed), so Ollama, LM Studio and llama.cpp all work, on this machine or another. Settings are `assistant/settings.json` in the data folder (enabled, address, model; off by default; no key is stored or sent; backups do not include that folder). The system prompt is `skills/promptwaffle-comic-script/SKILL.md` compiled in, so the format is described once, and a test runs the skill's example through the importer. The reply's script is checked by `comic_script::parse`; a refusal is sent back with its `Line N` reason up to twice; nothing reaches the library until "Import as new comic", which makes a new comic and opens it (undo is deleting that comic). My deviations from the proposal: the toolbar button is always shown because the app has no settings dialog to hold the on/off switch, so the switch is the panel's first control; no task picker while there is one task. Measured through the real panel in an isolated data folder with LM Studio and Qwen3.5 4B: 5 of 5 ideas importable with no refusal, 32 to 79 s each; an earlier single run was refused once ("Layout has 2 slots for 1 panels") and fixed on the first retry. The writing at 4B is thin: it borrows from the skill's example, gives few panels, named one speaker two ways and once put a `[left]` tag inside a shot. Not done: a larger model is untried; replies are not streamed; chat history is not kept; no hosted API or key (planned in Windows Credential Manager); no prompt-rewrite task; at about 1400 px the toolbar wraps Assistant under Generate. Ronan has not ruled on starting ComfyUI in an internal console; my recommendation was a separate item. ADDED after his "Build them in that order, start with 1" and "Commit, then 2" (2026-12-10), item 1 of the audit list (cast and look, review before import and revising a page, streaming with a real Stop, tasks as editable files with a prompt-rewrite task, settings, vision check and unloading before Generate): the panel has a Cast list of library characters and a Look dropdown of comics that have a style. Ticked characters go to the model as name and look (`library_note`), a chosen look is to be the Style line word for word, and on import a ticked character named on a page (`named_in`, whole word, any case) joins that page's cast. Run on Qwen3.5 4B with Juno and Tobias ticked and the look of an earlier comic: both names used as speakers, Style line identical, both in the cast of both page files. Known: with Cast open the panel is taller than a 900 px window and the message box scrolls away; matching is by name only. ITEM 2 after his "Commit, then 2" and "Commit, then 3": (a) the reply's button is "Review and import" and opens the existing Import dialog with the script in it (`ImportScript` gained an `initial` prop), so the page preview is seen and the text can be edited before Create comic; the cast is then added to the new comic's page files. (b) In the Comic view a Task dropdown offers "Revise the open page": the page goes to the model as a script (`comic_script::write_page`), the answer must be one page with the same panel count or it is sent back, and "Apply to page" hands it to the Comic view through `ui.page_revision`, where `comic_script::revise` sets shots and lettering and the usual `save_page` records an undo step. Layout, cast and the rest stay; a lettering item keeps placement and look when the revision has the same kind in the same row. Run on Qwen3.5 4B: asked for an angrier, longer line and a doorbell SFX; both changed in the page file with layout, cast and id identical, and Undo restored the file exactly. The model also rewrote a shot it was not asked to touch; the app does not enforce "change only what was asked". Not built: adding a page to an existing comic; a revision with another panel count is refused. ITEM 3 after his "Commit, then 3" and "Commit and continue": the answer is streamed (`stream: true`, read line by line from ureq's body reader in the blocking thread, pieces sent over a tokio channel into `partial`) and Stop sets a flag the reader checks, which drops the response and closes the connection. Measured: Stop pressed mid-thinking, then a fresh request to LM Studio answered in 213 ms. Streaming showed that Qwen3.5 4B is a reasoning model: of a 43 s reply about 38 s were `reasoning_content` and 3 s were the script. New setting `think` ("Let the model think first", off by default): off sends `reasoning_effort: none`, which on LM Studio took a two-line answer from 36 s to 1 s; `chat_template_kwargs.enable_thinking` and `reasoning.effort` did nothing there. Checked on LM Studio only. With thinking off, 3 of 5 scripts were refused, every time on a Layout line (slot count or unreadable shape), so `without_bad_layouts` now leaves out a Layout line the importer refuses and the reply says so; the app picks the layout. Five ideas, thinking off, after that: 5 of 5 importable in 2 to 10 s each (it was 32 to 79 s), 2 with a Layout line left out. Cost: an idea that asks for a set layout can lose it. Panel layout: only the conversation area shrinks now, so the message box stays in view (checked at 1400 x 900). Not done: the live text still shows the opening code fence; quality with thinking off was judged by import only. ITEM 4 (committed after his "Replace with Undo, then commit and continue"): tasks are text files in `assistant/tasks/` (first line = name, rest = instructions; three starters and a README written once, when the folder does not exist, so a deleted task stays deleted; `comic-script.md` there replaces the built-in script rules). A task works on the open board's joined prompt; Send needs no typed words; the answer gets "Add as card" (new snippet in folder "Assistant", added to the board, nothing replaced). With LLM assist on, each card has an Assistant button: the task then works on that card alone and "Replace card text" sets the card's `customText` (the snippet file is not touched) as one undo step. Ronan's ruling: replace with Undo, not a new card beside it. Real run on Qwen3.5 4B: Improve the prompt answered in 2 s and became a card; a task file added by hand was listed on reopening the panel and ran; Tags to sentences on one card replaced its text and Ctrl+Z restored it exactly. Open: Add as card doubles the prompt until the old cards are removed; the 4B model's "improvement" mostly re-joined the same words; Open tasks folder and a `comic-script.md` override were not tried in the app (the override has a unit test); the tasks folder is not in backups. ITEM 5 (committed after his "Commit"): `temperature` (0 to 2, empty = server's own), `servers` (each address that passed Test connection, with its model, offered by a datalist on the address field; "Forget this server"), and an API key. The key is kept by the `keyring` crate (v3, new dependency: Windows Credential Manager / macOS Keychain; on Linux the kernel keyring, which does not outlive a reboot), one entry per server address, never in the data folder, and `key_allowed` sends it only over https or to this computer. Run: temperature 3 refused, 0.4 reached a stand-in server in the request body; a made-up key reached the stand-in as `Authorization: Bearer` on both /models and /chat/completions, was in 0 files of the data folder, and Remove key left 0 PromptWaffle entries in `cmdkey /list`; a LAN http address showed "No API key is sent". Not tried: a real hosted API, macOS, Linux. Open: on switching to an address not yet remembered the Model field keeps the old server's model until Test connection. ITEM 6 (committed after his "Commit", with the untested parts as listed). UNLOAD: setting `unload` ("Unload the model when I press Generate", off by default) and an "Unload now" button. LM Studio: `GET /api/v1/models` gives `loaded_instances`, `POST /api/v1/models/unload {"instance_id"}` unloads (found by probing with a name that matches nothing: 404 "is not loaded"). Ollama: `POST /api/generate {"model", "keep_alive": 0}` (from memory of its API; Ollama is not running here, UNTESTED). Other servers: said to have no way. Real run on LM Studio: Unload now took Qwen3.5 4B from loaded to not-loaded; the next chat request loaded it again in 6 s at the same 32768 context. The hook in `queue_prompt` (generate.rs, inside the blocking send, failure ignored so the picture is still made) was NOT run: pressing Generate would have queued a job on Ronan's own ComfyUI. VISION: Comic view task "Check the page's render (vision model)": sends the open page's chosen render (else newest) as a base64 `image_url` part with the page's script, asks for one line per mismatch, shows the list with Copy only; nothing changes. A page with no render is refused. Run against a stand-in server only: it received the text part and a 223542-character image part with the checking instructions. NO REAL VISION MODEL WAS RUN: the loaded Qwen3.5 4B has `vision: false`, and the vision models on disk (17 to 39 GB) were not loaded. The whole picture is sent at full size. REAL VISION RUN (2026-12-10, after his "Test the render check with a real vision model"; the change below was committed after his "Commit"): Dolphin Mistral 24B (the smallest vision model on disk, 17.6 GB) in LM Studio, on a copy of the real comic "Purrfect Appetite" page 1 in the test library (3 panels, art render 1152 px wide, 1.6 MB). The picture is read: asked to read every word it answered "Panel 2: YOK SGEED" in 10 s. But with the committed instructions the check answered "No problems found." in 9 s, although the art has that stray lettering and panel 3 shows the meatloaf in the microwave where the shot says TV. Changed `render_check_instructions`: one line per panel (shows / words / matches or problem) before any verdict, and it is told whether the render is lettered (`Output::Art` and `CleanArt` are not). Two runs after the change (27 s, 18 s): both reported the words YOK SGEED in panel 2 and that the panel count matches. Still wrong in both: "words: none" for panel 1 (the screen says EPIC MEAL TIME); the microwave-for-TV difference is described but not called a problem; missing lettering is called a problem though the instructions said (checked with a stand-in) that this is art before lettering. So: useful as a second pair of eyes for stray text and panel count, not reliable for more, at least with this model. Afterwards Qwen3.5 4B was loaded again at 32768 context. UNLOAD FROM GENERATE, REAL RUN (2026-12-10, after his "Test the unload when Generate is pressed"): setting ticked, Qwen3.5 4B loaded in LM Studio, ComfyUI's last workflow (15 nodes) loaded in the Generate panel of the test library, Generate pressed. One second later the model was not-loaded and the ComfyUI job was running; graphics memory went from 21026 MiB to 16936 MiB (about 4.1 GB freed) before ComfyUI took some back. The picture finished in 11 s ("Done in 11 s: 1 picture."), and the model stayed unloaded until asked for. One picture was added to ComfyUI's output by this test. Not measured: whether the unload made that job faster; the Ollama path. RENDER CHECK WITH THE BIGGER MODEL (2026-12-10, after his "Test the render check with the bigger vision model"; no code change): Qwen4 35B A3B (38 GB, needs 36.8 GB) in LM Studio at 8192 context, same page (Purrfect Appetite page 1, art render). Room was made, on his choice, by asking the idle ComfyUI to drop its cached models (`POST /free`), which took graphics memory from about 21 GB to 2.8 GB; the model then loaded in 19 s. Three runs with the committed instructions: 10 s and 4 s with thinking off, 15 s with it on. All three read EPIC MEAL TIME in panel 1 and called it a match, reported the garbled words in panel 2 as the problem (read as YOK SGEEED, one E too many), did not complain about missing lettering (the thinking run said WHIRRR "is meant to be added later as lettering"), and reported the panel count. All three passed panel 3, calling the microwave a "screen" where the shot says TV. So the instructions work as meant with this model; what Dolphin Mistral 24B got wrong was the model. Afterwards Qwen3.5 4B was loaded again; ComfyUI reloads its own models on its next job. OLLAMA UNLOAD, REAL RUN (2026-12-10, after his "Test the Ollama unload path"; no code change): Ollama 0.40.16 was installed but not running and had no models (its OLLAMA_MODELS points at a folder that does not exist). On his choice smollm2:135m (270 MB) was pulled into the scratch folder and `ollama serve` started against it. Through the app: Test connection listed the model; a prompt task answered (so Ollama accepts the request with `reasoning_effort: none`); `ollama ps` then showed the model loaded; Unload now said "Model unloaded." and `ollama ps` was empty. Two small flaws seen, not fixed: pressing Unload now again says "Model unloaded." where LM Studio's path says it was not loaded (Ollama's answer is the same either way); and by reading the code, a model name Ollama does not have would get the "no way to unload" message, which is the wrong reason. Not run with Ollama: the unload from Generate (same call as the LM Studio run). Ollama was stopped afterwards. UNLOAD FLAWS FIXED (2026-12-10, after his "Fix the two small unload flaws"; committed after his "Commit, push, merge"): the Ollama path now asks `GET /api/ps` first. A model not in that list gets "The model was not loaded." (this also covers a name Ollama does not have), an `error` in Ollama's answer is shown as it is, and only a server with neither LM Studio's nor Ollama's list gets the "no way to unload" message. FOUND WHILE TESTING: Ollama keeps a model loaded while it is answering, so Unload now pressed during an answer reported "Model unloaded." with the model still loaded; the tiny test model writes for over a minute, which is what made the first test run look wrong. Unload now therefore stops a running answer first. Run against Ollama 0.40.16 with smollm2:135m: nothing loaded -> "The model was not loaded."; pressed during an answer -> the answer stopped and `ollama ps` was empty within 1 s; pressed again -> "The model was not loaded." The build for this run was the committed tree plus these two files in a scratch copy, because another session's unfinished edit in comic.rs did not compile. Unchanged and not re-run: the LM Studio path; the unload from Generate, which is still skipped while an answer is being written.

NEXT (default lettering fonts: committed on redesign 2026-12-10 after Ronan's "Commit it"; not on main): after his "Yes, make default". A piece left on Auto is now lettered in Comic Neue, or Bangers for a sound effect (`comicAutoFont` in comic_lettering.js); Inter stays the last fallback. Bangers is always asked for at weight 400, its only weight, so the browser does not fake a bold. Every existing page on Auto changes face. Seen on the witches test page with all fonts cleared: balloons, a new narration box and the SFX. ALSO FIXED, and it was already broken on main since 61af63a: `comicLabels` gained a `page` argument that rust/app/tests/comic-lettering.cjs does not pass, so that node test file threw; `page` now defaults to the panel's far corner. I had not run that file after the first slice. 5 of 5 pass now (`node --test tests/comic-lettering.cjs` in rust/app).

NEXT (bundled comic fonts: committed on redesign 2026-12-10 after Ronan's "Commit it"; not on main): after his "Bundled comic fonts" and his yes to the download. Comic Neue (Regular, Bold, Italic, BoldItalic) and Bangers Regular, both SIL OFL 1.1 (headers read in google/fonts ofl/comicneue and ofl/bangers), downloaded from raw.githubusercontent.com/google/fonts into rust/app/assets with ComicNeue.LICENSE.txt and Bangers.LICENSE.txt; about 316 KB of .ttf compiled into the exe (`COMIC_FONTS` in main.rs, @font-face data URLs beside Inter). Both lead the Font list in Appearance. The canvas would draw a fallback face until a font loads, so `comicFonts(plan)` now loads every face a page uses before drawing (proof and Draw as placed). Run on the witches test page: balloons in Comic Neue, SFX in Bangers, in the proof and in the saved 1776x2368 Lettered render. The fonts were set by editing the test page file, not by clicking the Font list, so the two new list entries themselves are untried. Not done: default lettering still uses Inter (Auto); making Comic Neue the default is Ronan's call.

NEXT (one name, 2026-12-10, committed on redesign after Ronan's "Commit it"; not on main): the top-bar "Proof" button and the step 2 "Place" button opened the same mode under two names; both now read "Place lettering" (my pick, shown to Ronan first; he accepted it). Ids unchanged (#comicLetteringPreviewBtn, #comicPlaceLettering). Older notes below still say Proof/Place. Left from the lettering proposal: bundled OFL comic fonts (licence check first), the model finish that leaves art outside the lettering untouched.

NEXT (lettering "On this page" list: committed on redesign 2026-12-10 after Ronan's "Commit it"; not on main): While Proof/Place is on, the Panel tab of the inspector opens with a list of every piece the open render can still take (the plan's rows, so pieces drawn into the art are left out): icon, words, kind and panel number. A row chooses the piece on the page (JS `layer.pickLetter(panel,row)`), switches the Panel tab to its panel and is outlined; choosing on the page outlines its row (same `proof_row`). The bin on a row deletes the piece. Run on the five-panel mock page: three pieces listed, WHAM chosen from the list got its box on the page, the third deleted from the list. NOT built, though I said the list would reorder: order only matters for which piece overlaps which, and pieces are stored per panel, so moving one up the list across panels would mean moving it to another panel. Left out until overlap order is a real problem. The list is only in the Panel tab; on the Page or Output tab it is not visible. Not tried: a long list, narrow window.

NEXT (lettering tools, untried cases RUN 2026-12-10; two fixes committed on redesign after Ronan's "Commit it", not on main): after his "Test what's untried", in the ux-new test library. PASS: Thought and Narration tools (click then click, typed, added); Ctrl+Z takes back one added piece per press; a five-panel page: Speech clicked into panel 4, dragged to straddle the gutter between panels 4 and 5, and an auto-placed balloon dragged from panel 1 down across panels 1-3, both drawn unclipped; a render made with text in the art: Speech, Shout, Thought and Narration greyed with the reason, SFX still adds. The five-panel renders were MOCK plates I wrote into the test folder (coloured rectangles plus render.json with an art_pass), not model output, because the test library has no generate workflow chosen; the lettering code path does not look at the picture. FOUND AND FIXED: (1) at about 1100 px wide the tool strip covered the picture's top-left corner; `.comic-stage-fit:has(.comic-letter-tools)` now pads the left by 92 px so the strip has its own column; (2) pressing Proof or Place while Compare was on showed the comparison with Proof lit and no tools; turning lettering on now closes the comparison. Still not tried: undo of move, resize, rotate, delete; a real generated multi-panel render. The Splash layout change was not seen again in six more launches.

NEXT (hand layout as the model's template, CHECKED 2026-12-10, log only): on the witches test page with a speech balloon (aimed tail), an SFX in Impact turned 18 degrees and a Shout burst, Draw as placed saved the take at 1776x2368 with font and angle as shown in the proof, and Letter with model (bundled Ideogram 4.6 edit, one run, first try) redrew all three in a hand-lettered style with the exact words, the same places, the SFX angle kept, the burst kept and the tail still on the witch; art outside the lettering looks unchanged. The font and angle reach the model through the picture, not the prompt. CORRECTION: the bundled Ideogram 4.6 edit graph is LOCAL (UNETLoader ideogram_4.6_int8_convrot, qwen3vl clip, flux2 vae), not a paid partner node; I wrongly asked Ronan to approve a paid submit. Only API/partner nodes charge. Ronan: use Ideogram 4.6 for lettering, not MiniMax H3.

NEXT (lettering fonts, rotation, Shout: committed on redesign 2026-12-10 after Ronan's "Commit it"; not on main): `LetteringStyle.font` (a family installed on the computer, empty = the app's Inter; Appearance has a Font list of faces that ship with Windows: Comic Sans MS, Ink Free, Segoe Print, Segoe Script, Impact, Arial Black, Georgia, Courier New; no font files bundled, so no licence question yet; bundling OFL comic faces is still open). `Lettering.rotation` in degrees, drawn only for a piece with no tail (a tail must keep pointing at its speaker); a round grip under the selection box turns it, settling level within 4 degrees. A Shout tool drops a speech balloon with the burst shape (no new kind: Narration is the caption kind, Shout is balloon + burst). Real run on the witches test page: turned KRAKOOM about 17 degrees, set it to Impact from Appearance, clicked a Shout "NOW!" on. Not tried: Draw as placed / Letter with model with a rotated or re-fonted piece (the placement text sent to the model does not mention font or angle), rotating a caption box, saved styles carrying a font. UNEXPLAINED, seen once: on one launch the witches page had lost its Proof button because its layout had become "Splash" 1024x1536 in place of "Imported image" 1024x1360 (file written during that launch; only clicks on Comic, the page, the top bar and the picture were made). Restored the test file by hand from the render's art_pass and could not make it happen again in three more launches. Watch for it: an imported page whose layout changes can no longer be lettered.

NEXT (lettering mode, first slice, committed on redesign 2026-12-10 after Ronan's "Commit it"; not on main): In Place/Proof the page now has a tool strip (Speech, Thought, Narration, SFX): drag a tool onto the art, or click it then click the page; a text box opens where it lands, Enter keeps the words and the piece is added to the panel under that point (nearest panel from a gutter) at that position. A chosen piece shows a dashed box: side grips set width (text rewraps), corner grips scale type size (and width if set), a small bar has Edit words and Delete; double-click or Enter/F2 edits words in place, Delete/Backspace removes. Placed lettering (rows with a position) is no longer clamped or clipped to its panel: positions stay panel-relative fractions but may fall outside 0..1, so no stored data needed converting; width may now be up to 400% of the panel. Place works on a letterable render with no lettering yet (`lettering_stage` in comic.rs; LetteringPlan gained `frames`, `text_in_art`, `sfx_in_art`; tools for a kind drawn into the art are greyed with the reason). Events from the overlay: add, text, delete, width, size(+width). Found and fixed on the way: dragging the small tail-tip handle was cancelled part-way (pointercancel: the browser took the drag for its own, the picture underneath being draggable); pointerdown now prevents the default and the picture is marked not draggable. Whether that was already broken before today is not known. Real run in the ux-new test library on the witches page: dragged Speech on, typed, scaled by a corner, narrowed by a side grip (rewrapped to three lines, crossing two panels), dragged the tail tip, armed SFX and clicked it on, edited words by double-click, deleted the old caption with the Delete key. Not tried: Thought and Narration tools, Draw as placed / Letter with model on a page lettered this way, a multi-panel generated page, a render with text drawn into the art, undo of these edits, narrow windows. Known rough edges: a new balloon's tail is very short until dragged; the top-bar button still says Proof while step 2 says Place; a size that cannot fit still replaces the proof with an error line (Ctrl+Z gets out). Next slices as proposed below: fonts, rotation, narration/shout kinds, the on-page list, the model finish with untouched art.

NEXT (lettering redesign, PROPOSED 2026-12-10, nothing built, awaiting Ronan's ruling): Ronan: the whole lettering part (UI, tools, placement, adding, removing) needs more work; he wants a visible tool for dragging text onto the image and arranging it as a balloon, with thought, narrator and SFX as first-class kinds; editable font, colour, placement, shape, size; hand placement must also serve as the template for an edit-model render; it must be plain when a model is redrawing, and the original work must be kept. Layers "at some point", not now. Looked at: Krita (vector library docker, drag a balloon shape onto the canvas, text flowed into a shape), Clip Studio Paint (balloon tool, tail added by dragging outward from the balloon, tail control point), Comic Life (drag a balloon from a well onto a panel, tail-tip handle, lettering with rotate/warp). Gaps found in our code: lettering is added in the Panel tab, not on the page; positions are clamped inside one panel; one fixed font (Inter/Segoe UI); no rotation; size only by wheel or number; kinds are Balloon/Thought/Caption/Sfx with radio/shout only as shapes. Proposal shown as a mockup: (1) a Lettering mode on the page with a tool strip (Speech, Thought, Narration, SFX, Title) to drag or click onto the art, typing in place, a selection box with resize handles, tail handle, rotate for SFX, Delete/duplicate; (2) an "On this page" list in reading order with hide and delete, which doubles as the layer list for now; (3) bundled OFL fonts (Comic Neue for dialogue, Bangers for SFX) plus system fonts; (4) Finish with two outputs from the same objects: Draw exactly as placed, or Redraw with a model using the placed layout as guide, with "keep art outside lettering untouched" (paste only the lettering regions of the model's picture over the original art). Suggested order: mode + tools + selection box first, then fonts/rotation, then the art guard. Untested ideas flagged as such: art guard compositing, numbered guide boxes as a template.

NEXT (lettering, 2026-12-10, after de59e50): Ronan asked whether placed lettering can be moved and resized with the mouse (drag to move already existed in Place) and to recreate a friend's request on a second imported page (witches, Downloads/content.png): text "slightly tucked behind the top witch" about reaching through time. Committed with the note hint after his "Commit it, add the hint": mouse wheel over a piece of lettering in Place sets its type size (`comic_lettering.js` sends kind "size", `comic_lettering.rs` Handle::Size writes style.font_size); in the app one scroll took 27 to 29 px and a drag moved the caption. Measured with More > "Model places it too" + Ideogram 4.6, placement note carried in the prompt, three runs from the app on the witches page: note "slightly tucked behind the top witch so her hat and outstretched arm overlap parts of the letters; no box or balloon" gave once white outlined text over the hat (not behind) and once black text partly hidden by the hat (the wanted look, exact words); a stronger note ("placed BEHIND ... hide parts of the letters") hid the words too much to read. So the route works by wording, varies by seed. Ronan's correction: it is an edit model, so name exactly which witch. Fourth run (same prompt shape the app sends, run straight on the bundled graph, not through the app): note naming "the largest witch, the one in the top-left panel wearing the wide-brimmed hat and reaching her arm toward the lightning", the white gap between the two top panels, and "overlap only the first letters of each line ... every word stays readable" gave readable black hand lettering in the gap with the hat brim over the first letters, exact words, first try (rust/target/comic-witch-named.jpg). Lesson for the note field's hint: name the figure by panel and look, name the empty area, say how much may be hidden. Seen: the More row opens with its buttons stacked beside the summary; could be tidier.

NEXT (lettering rework, committed on redesign 2026-12-10 after Ronan's "Commit it"; not on main): step 2 of the Comic footer is now two rows. "By hand": Place (toggles the proof overlay to drag pieces) and Draw as placed (the old Apply lettering). "With a model": Letter with model (draws as placed if the open take is not already a Lettered one, then sends that take with `generate::polish_prompt` to the lettering workflow, and turns on compare so placed is left, model right), plus More > "Model places it too" (the old Run image edit) and Clean art. "Use Ideogram 4.6 edit" link sets the bundled graph `rust/app/assets/ideogram46_lettering.json` (ComfyUI's Ideogram 4.6 Dev image-edit template plus a scale back to the page's size; prompt node 5, page node 55) as the lettering workflow via `generate::use_ideogram_lettering`. `comic_lettering::apply` now returns the new render id. Real run in the ux-new test library on Ronan's ComfyUI: one click made "Lettered 3" then "Image edit 4", exact words, balloon kept in place, 1776x2368 in and out. Correction to the note below: the test page was 1776x2368 all along, not 1500x2000, so the size never changed. Untried: several balloons, SFX, captions; a ComfyUI without the Ideogram models; narrow windows.

NEXT (lettering rework, 2026-12-10): Ronan is not happy with the lettering step: it must be obvious whether he places lettering by hand or has an edit model do it, and he wants Ideogram 4.6 edit tried as a pass that replaces hand-placed lettering with proper comic lettering. Measured on his ComfyUI: bundled template `image_ideogram_4_6_image_edit` (local open weights, `ideogram_4.6_int8_convrot.safetensors`, no API cost), input = the app's own "Lettered" take of his imported test page (one plain balloon, 1500x2000), prompt = "Redraw the plain white speech balloon ... Keep the exact words ... Change nothing else", magic prompt on. Result in 86 s: an inked comic balloon, upper-case hand-lettered text with the exact words, tail aimed at the speaker, art visibly unchanged; output came back 1776x2368 (same 3:4, not the input size); the balloon was moved and resized a little toward the speaker. Saved as `rust/target/comic-ideogram-polish.png`. One balloon only; several balloons, SFX and captions untried. Proposed and awaiting his word: step 2 becomes two labelled paths, "By hand" (Proof, drag, Draw as placed) and "With a model" (send the placed page to the edit workflow to redraw the lettering), with a one-click Ideogram 4.6 setup instead of the Workflow > Use for Lettering ritual.

NEXT (comic layout rework, 2026-12-10): Everything through step 7 (page reorder, undo, Import images) is on `main` (PR #13, 2378d93). Uncommitted, waiting for Ronan's word: two fixes found when he asked to letter an imported page. (1) An imported render carried no art pass, so the page had no lettering plan and Proof / Apply lettering stayed off; `import_images` now sets the page's Text and SFX switches off and stores the page's art pass on the render. Pages imported before this fix stay unletterable; re-import them. (2) Apply lettering failed with 'EvalError::Finished - eval has already ran' on his 1500x2000 image: the drawing script returned right after sending its last chunk and Dioxus dropped what had not been read; the script now waits for an acknowledgement from `comic_lettering::apply` before returning. Tried in the test library: Proof and Apply lettering on his imported image made 'Lettered 2'. Still open from the review: keyboard shortcuts, page duplicate, generate-all queue; narrow-window layouts unchecked.

NEXT (review fixes, 2026-12-10): Claude reviewed the uncommitted comic tree and fixed two things on Ronan's word. CBZ export now replaces an existing file (written to `<name>.part`, then renamed) because the save dialog has already asked; before it failed with "file exists". Backups leave out `comics/renders` (also inside projects) and are streamed to `<name>.part` instead of built in memory, because renders are megabytes each. Core tests for backup, comic_projects and comic_production pass. Five minor findings are open: approval ignores the comic style and character looks, draft export has no fallback for a missing preferred render, lettering and clean runs use up the next seed, the project list and page rail re-read the disk on redraw, old pages have no id until first Generate.

NEXT (comic cast creation): Review the updated window on Fablestar page 3 before committing. The desktop started with an empty character library, canceled a draft without saving, then saved the Rusted Halo Bartender to the library and directly to the page. The character’s appearance entered the prompt, the previous page approval cleared, and page 1 stayed unchanged. The standalone character save and the existing-character picker also passed. Evidence is under `rust/target/fablestar/character-handoff/`.

NEXT (page art direction): Review the new page 1 splash and Page inspector in the running review copy before committing. Scene direction, optional visual style and the selected cast are now saved per page. The desktop verified inherited style on page 2, scoped cast selection and notes, and the prior approval on page 3. Moss rendered the stored page 1 direction in 41.9 seconds at seed 91567101. It kept one uninterrupted station exterior with no inset portraits. The shared style remained identical and PromptWaffle reapplied the original title and narration. Evidence is under `rust/target/fablestar/page-direction/`.

NEXT (comic controls and comparisons): Review the desktop and side-by-side Fablestar pages 1, 2 and 4 before committing. The scene-only splash rendered as one continuous image. Both page 2 art versions were relettered with direct tail targets. Page 4’s fresh Moss art removed stray balloons. FIBO2 cleanup at seed 91567204 reduced the remaining screen writing to smaller glyph-like marks, then PromptWaffle reapplied the script lettering. The desktop verified panel selection, clipboard copy, clearing, and confirmed deletion. The original images remain available in the comparison library. Evidence is in `rust/target/fablestar/comparison/`.

NEXT (four-page production test): The separate Fablestar Opening Pages Review project is open on page 1. Four pages were imported, rendered with Moss, lettered and exported. All four approved CBZ images matched the preferred renders. Page 3 recovered its completed ComfyUI result after a runner timeout. Visual review reproduced the unwanted splash insets on page 1, reversed speaker positions on page 2, and baked lettering on page 4. Evidence is under `rust/target/fablestar/four-page-test/`.

NEXT (comic production): Review the updated desktop open on Fablestar Script Import Review page 3 before committing. The desktop imported 24 pages, 88 panels and 134 lettering rows, reused a saved style across matching speech rows on a different page, rendered and lettered page 3 with Moss at seed 91567003, and verified that editing its dialogue reopens approval. The approved export from a separate copy of the previously rendered issue matched all 24 preferred images in order. Evidence and the full walkthrough are under `rust/target/fablestar/production/`.

NEXT (Fablestar publishing exercise): Review the running PromptWaffle window and the 24-page Fablestar CBZ before committing the comic-project, preferred-render, export and proof controls. The separate EnragedAntelope desktop smoke passed selection, pinning, outline and preferred-export checks. PromptWaffle rendered all 24 Fablestar pages through Moss, lettered them and exported the preferred images in order. A real FIBO2 edit on page 19 returned a separate take and left the chosen lettering intact. The archive and all four contact sheets are in `rust/target/fablestar/`. Review findings in `rust/target/fablestar/REVIEW.md` cover model-generated balloons, failed splash composition and cast drift, plus opportunities for lettering presets and issue-level review.

NEXT (Mire lettering controls): The new per-row Appearance controls and independent tail origin/tip handles are ready for visual review. The desktop app exported a curved-tail oval on Mire page 9 and plain display lettering on the cover. Custom geometry and typography survived reopening. All 122 Rust tests and five compositor tests passed. The updated build is open on Mire 9. Evidence is in `rust/target/mire-recreation/appearance-mire-09-final.png` and the two appearance PNGs under `renders/`. Existing pages retain automatic defaults.

NEXT (Mire professional lettering): The first approved step is ready for visual review. The desktop app saved new PNGs for Mire 4, 8 and 9 using the original clean renders. Page 4 keeps SHUKK on one line, page 8 uses the opposite side for Ash's interruption and page 9 fits the three original dialogue rows. Mouse drags move the box and tail independently, keep the line wrap and survive reopening. The proof is open on page 9 in the isolated review library. Evidence is under `rust/target/mire-recreation/`. After visual review, continue with comic projects, approved takes and episode export. Continuity and special pages follow.

NEXT (2026-12-08, repeatable lettering): The release app is open with the Last Ferry review library and **Lettered 5** selected. Two automatic passes on the same 1024 × 1536 Moss image produced byte-identical PNGs (SHA-256 `c26771d20862ba91a8e0a25befc15d79cde3a8b23b11ca56e6678aef10edaf48`). Visually verified two separate speech balloons in panel 2, a thought bubble in panel 3, plus the caption and SFX. The automatic overlay follows panel geometry and can cover a character's face. The crowded-text test named panel 2, kept the original selected and wrote no new render. Gutters stayed pixel-identical. All 122 workspace tests passed. Review the layout before committing. Page, screenshot and both FIBO2 outputs are in `rust/target/comic-lettering-live/`.

2026-12-08, Comic lettering edit: Ronan requested `image_fibo2_edit_dev_pe`. The release app loaded it from the embedded editor with Load Image node 10 and User Prompt node 13 and sent an unlettered three-panel Moss page to it. Run `cbddbf31-2754-4f32-9176-b92488a02867` returned a separate 1024 × 1536 image. FIBO2 drew the caption, combined the two speech lines in one balloon, and skipped CLANK, even though the prompt enhancer kept all four entries and panel locations. Retrying from the same clean render at seed 87432603 produced all four original items in their intended panels. The loopback test verified the uploaded PNG bytes, input selection, unchanged secondary references, separate graphs and retry after failure. Evidence: `rust/target/comic-lettering-live/`.

NEXT (2026-12-08, Comic controls): The updated release is open in a separate review window using a copy of the prior review library. Page comes first, Page Layout stays visible beside Panel or Output at wide window sizes, and the canvas takes less width. The header shows the loaded workflow, next seed, and Random/Incremental/Fixed modes. Each render shows its actual seed and can supply a fixed seed for the next run. The fixture verified each mode and reopening; the live embedded workflow test verified the name `Last Ferry Moss` and generated a render with the same fixed seed displayed in Comic (`87432602`). All 119 workspace tests passed. Next, review the updated screen before committing. Ronan also asked for future multi-comic support: a comic picker and New Comic, independent page and render collections, and export of the selected comic. Plan to open existing pages as the first comic.

NEXT (2026-12-08, Comic review layout): The approved Last Ferry design is implemented and ready for visual review on `redesign`. The release app ran an original and edited page through Moss at 1024 × 1536. The first render stayed visible while the second ran, the result followed its page through a rename and switch, and both versions survived an app restart. Releasing the old page read before opening a new page fixed the Dioxus borrow found by that test. All 119 workspace tests passed. Checked the final compact picker, workflow settings, and delete confirmation against a disposable library. Review image: `rust/target/comic-review-live/comic-review-live.png`. Next, commit after Ronan approves the running screen.

NEXT (2026-12-08, comic tool): Ronan approved step 5 and asked for a real render and workflow selection inside PromptWaffle. The approved Moss output and comic Generate flow passed all 118 workspace tests, the release fixture smoke test, and a real Moss SFT INT8 render. The follow-up adds **Use for Generate** in the embedded Workflow view. With no workflow preloaded in PromptWaffle, the release build selected an open graph there, then sent `Last Ferry` from Comic. Run `e0d1c404-acf3-4d5c-9f76-b32c5b60aab3` returned a 1024 × 1536 page in 15.7 seconds with three panels, the caption, and both speech balloons. Image: `rust/target/comic-live-embedded/last-ferry.png`. The Workflow button and its guide are ready for review before their own commit.

NEXT (2026-12-08, comic step 5): Moss layout and Generate are ready for review in the `redesign` working tree. Lettering is committed locally as `50c0788`. The workspace passed 118 tests, including 15 comic tests. The desktop debug app exported the same JSON as the OpenMOSS compiler for the sample, and a local ComfyUI fixture received the exact selected Moss and lettering prompts, returned an image, and confirmed a rejected request can be retried. Double-clicking generated one request; the board still sent the board prompt. No checkpoint was run for this check. Review screenshot: `rust/target/comic-step5-moss.png`. After Ronan approves, commit step 5.

NEXT (2026-12-08, comic step 4): Lettering is ready for review in the `redesign` working tree. Step 3 is committed locally as `b3d2006`. The workspace passed 116 tests, including 13 comic tests. In the desktop debug app, a disposable page saved a balloon, caption, and SFX. With Text on and SFX off, Lettering edit contained just the SFX. With both on, the edit was empty and Copy was disabled. Removing a row updated the prompt and saved page. Review screenshots: `rust/target/comic-step4-editor.png` and `rust/target/comic-step4-output.png`. After Ronan approves, commit step 4. Step 5 is Moss layout and Generate.

NEXT (2026-12-08, comic step 3): Library characters are ready for review in the `redesign` working tree. The workspace tests passed. The debug app, run with a copy of the starter library, showed portraits and built the page prompt from the library appearances, page notes, and relationship line. It refused to offer a character already on the page. New page carried over the cast, notes, and relationship line with empty panel text. Removing a character updated the prompt and that page's saved file. Review screenshot: `rust/target/comic-step3.png`. After Ronan approves, commit step 3. Step 4 is lettering.

OVERNIGHT DONE (2026-12-04): both passes are pushed to `redesign` (last commit 3b49591).
Critique 26/40, audit 16/20, detector 0. rust-port and PR #9 are untouched,
and the 2.0.0 installer is still stale.
OVERNIGHT (2026-12-04): Ronan asked for the full /impeccable suite on branch
`redesign`, autonomously and in two passes ("make the best choice", "try not to
break anything").
- Order: critique, audit, fixes grouped by command, DESIGN.md, then critique and
  audit again.
- Each step is committed and pushed to `redesign` only. rust-port is never touched.
- Skipped on purpose: overdrive and delight (Operate mode), live and generate
  (interactive), init and shape (PRODUCT.md exists), and foundations (changes
  outside the UI).

NEXT (2026-12-08, comic step 2): on `redesign` only: pages (`comics/pages`, picker, New page, rename, delete), the comic's style and last-open page in `comics/comic.json`, a text per panel (`Page::texts`, beside `layout.panels` index for index), and `Page::full_prompt` (style, layout sentence, "Panel N, place: text" for panels with text) with Copy. Empty panels are left out of the prompt. One style for all pages: two comics with different looks need comics as groups, not built. Next is step 3 (characters from the library with a per-page note), not to start without Ronan's word.

NEXT (2026-12-08, comic step 1): `main` = a40df83 (icon). On `redesign` only: the Comic view's layout editor (core `comic.rs` + tests, app `comic.rs`, `Ui::comic_view`). Plan and Ronan's picks are in the memory file `promptwaffle-comic-view`: five steps, each shown before commit; next is step 2 (page style, per-panel text, full prompt, Copy), not to start without his word. His passes note: art pass in Moss with no text and no SFX, lettering added in FIBO2 with an edit prompt, so step 4 needs Text and SFX switches. Known gaps: page size fixed at 1024x1536, one page only (first file in `comics/pages`), panels may overlap.

NEXT (2026-12-05, icon): `main` = b825045 (Add example library, Ko-fi item removed). On `redesign` only: the app icon. `rust/app/assets/icon.ico` and `icon.png` are drawn from the logo by `scripts/make-icon.py` (icon.png was the old yellow waffle with the wordmark); `rust/app/build.rs` embeds the ico with `winresource` and both windows take resource 1. Ronan's desktop shortcut opens the installed copy in `AppData\Local\Programs\promptwaffle` (installer of Dec 3), which keeps the old icon until a new installer is built or the shortcut is repointed; not touched, his call.

NEXT (2026-12-05, night): committed on `redesign` only, in Ronan's running copy: app menu **Add example library** (core `paths::add_examples`, skips files that exist, renames/re-ids example boards that clash; tried on a copy of his library: 40 files + 4 boards, his Default Board untouched) and the Saved mark shrinking to its tick under 1549 px (the word pushed View to a second row in his window).

NEXT (2026-12-05, evening): `main` = `redesign` = 0362ec8 (merge button, portraits, save a copy, free-spot fix), pushed at Ronan's word. Ronan's running copy is still the build of 4a3a0f8. Open: "Add example library" menu item; Ko-fi item in the app menu.

NEXT (2026-12-05, save a copy): committed on `redesign` only (4baa4f4). Ronan asked for a way to save
a board; agreed on Save a copy + a Saved mark, no export (a board file is no use without its
snippets). At his word the Active character panel is removed, since character cards carry the
picture. Next: video scenes for new snippet, new folder, save a copy.

NEXT (2026-12-05, later): character portraits, on `redesign` only (approved from a screenshot; not on `main`)
(visual). Four starter portraits generated on his ComfyUI (Moss workflow) and kept as
`snippets/characters/images/<id>_1.jpg` (512x768); `make-starter-library.py` writes `imagePath1` when
the file exists. A character's board card shows `imagePath1` at its left (`images::portrait_url`,
`.card-portrait`). Still asked for, not started: a way to save a board (meaning not yet clear), and
video scenes for new snippet and folders.

NEXT (2026-12-05): merge button committed on `redesign` (dab6751), not on `main` (waits on Ronan's
word). Demo video rig lives in the session scratchpad (`vid/build.sh`, `vid/cards.py` for the logo
intro/outro); output `promptwaffle-demo.mp4` (untracked). The Workflow scene's ComfyUI graph with the
PromptWaffle node exists only in the test copy's webview, not in Ronan's own ComfyUI.

NEXT: 2.0.0 prepared on `rust-port` (Electron removed, tag
`v1-electron-final` = last commit with it, version 2.0.0, installer built
in dist-rust/). A PR rust-port -> main is open for Ronan to review and
merge; Ronan publishes the GitHub release himself (attach
PromptWaffle-Setup-2.0.0.exe, .blockmap and latest.yml). The dist-rust
installer is STALE: it predates the critique fixes (2f10a88). Rebuild it
before release with `npm run build`; Ronan said not now. Not done: macOS/
Linux builds; a real update from a GitHub release.

## How to run

```
cargo run --manifest-path rust/Cargo.toml                      # your real data folder
cargo run --manifest-path rust/Cargo.toml -- --user-data-dir=X # X/data/prompt-waffle
PW_TEST_DATA=<data folder> cargo test --manifest-path rust/Cargo.toml
node scripts/build-rust-installer.js   # dist-rust\PromptWaffle-Setup-<version>.exe + latest.yml
```

The Electron-vs-Rust compare scripts (scripts/compare-*.js, scripts/lib/
pw-cdp.js) and the index.html -> rsx generator were removed with Electron
in 2.0.0; check out tag `v1-electron-final` to run them.

## M0 (2026-12-03): skeleton + read-only sidebar

- `rust/core`: data folder (same path as Electron), first-run seeding (never
  overwrites), snippet/board models keeping unknown fields, `.txt` snippet
  parser, sidebar tree + sort order, startup state from app-state.json.
- `rust/app`: Dioxus 0.7 desktop window, Electron's `style.css` and logo
  compiled in, feather icons from the vendored icons.json, sidebar shell and
  tree; folders open/close.
- Proof:
  - `cargo test`: 7 pass; 17 real files (bundled defaults + the user's data)
    round-trip to identical JSON.
  - `scripts/compare-sidebar.js` on a copy of the user's data: Electron and
    Rust sidebars identical, 224 nodes (tags, classes, ids, data-paths,
    browser-normalised inline styles, text). A deliberate 80→79 truncation
    change was caught, so the check can fail.
  - Screenshot: docs/screenshots/rust-m0-sidebar.png.

## M1b (2026-12-03): snippet and folder actions in the UI

- `rust/app`: `Ui` (all signals, one context), modals with Electron's ids
  (snippetModal, editSnippetModal, folderModal, confirmationModal), sidebar
  "New Folder Name" row, right-click and left-click snippet menus, tooltip,
  Notyf toasts (vendored CSS), folder action buttons. Every write re-reads
  the tree from disk, so the sidebar is what is on disk.
- `scripts/compare-actions.js` (shares `scripts/lib/pw-cdp.js` with
  compare-sidebar): 24 steps by element id in both apps on data copies -
  create folder, root snippet, folder snippet, subfolder; restart; edit,
  delete; restart. Compares every non-board file under snippets/ (new
  files' names and times masked), the toasts, and the final sidebar.
- Proof (copy of the user's data): `ACTIONS IDENTICAL`, 19 files;
  `SIDEBAR IDENTICAL` 224 nodes. Rust-only fixes run by hand on a copy:
  Duplicate 5 -> 6 files, folder delete removes the folder, quick menu opens.
- Found while building it: Rust toggled a folder from its whole header;
  Electron only from `.folder-header-left` (fixed to match).

## M1c (2026-12-03): search, sort, toggle all, sidebar state

- `rust/core`: `filter_tree` (search.js `filterTreeBySearch`),
  `save_sidebar_state` (writes only `uiState.expandedFolders`,
  `uiState.searchTerm`, `settings.sortConfig`; every other field and the
  key order kept; refuses a file whose `uiState`/`settings` is not an
  object). 3 new tests, 21 in all.
- `rust/app`: search box + clear button, board tag click fills the search,
  `#sortMenu` with Electron's six links, toggle-all; the sidebar fields are
  written whenever they change.
- compare-actions.js: session 3 searches (match, no match, clear), sorts
  Z to A and back, toggles twice; 7 mid-session snapshots of sidebar and
  header. Proof: `ACTIONS IDENTICAL` (41 steps), `SIDEBAR IDENTICAL`.
  By hand on a copy: open folder, search "a", sort Z to A, restart: all
  three restored, other app-state.json fields unchanged.
- Kept for parity: the Sort menu's time choices sort by name (only the
  direction applies), as in Electron. Fix later with real dates.

## M1d (2026-12-03): sidebar drag-and-drop

- `rust/core`: `move_snippet`, `move_board`, `move_folder`. Moving a snippet
  or folder also rewrites board card `snippetPath`s in board files,
  app-state.json `boards` and boards.json, in place (only changed files are
  written), as Electron did through its board autosave. Moves refuse to
  overwrite an existing file or folder (Electron's rename replaced a file
  silently) and refuse a folder into itself. 5 tests, 26 in all.
- `rust/app`: folder headers, `#rootDropZone` and the Trash tool are drop
  targets with Electron's `drag-over` highlight; snippets, boards and
  folder headers drag. Board onto Trash: default board refused as in
  Electron, others wait for M2. Needs `with_disable_drag_drop_handler`:
  wry's file-drop handler swallows HTML drag events on Windows.
- compare-actions.js session 4: snippet to root, folder into itself
  (refused), snippet into a subfolder and onto its own folder (no-op),
  board out and back, snippet to Trash; 6 more snapshots. Proof:
  `ACTIONS IDENTICAL` (54 steps, 13 snapshots, 18 files),
  `SIDEBAR IDENTICAL`. One real mouse drag (snippet onto a folder) in the
  Rust window on a data copy: moved, toast shown.

## M2a (2026-12-03): boards load and render

- `rust/core` `board.rs`: `Boards::load` does Electron's startup in memory:
  app-state.json (or boards.json) boards, then each board file in the tree
  replaces cards/groups/tags/images of the board with the same name (or is
  added), the default board is ensured, card paths migrate as
  migrateBoardCardSnippetPaths does. Reads only; nothing is written at
  load. Compiled prompt: rows within 30 px, then x. 4 tests, 30 in all.
- `rust/app`: `board_markup.rs` is generated from index.html's
  main-content by `scripts/html-to-rsx.js` (slots for the dynamic parts,
  every `button[id]` routed to `board::click`); `board.rs` draws the slots:
  board select, card colours button, board tags, #promptBoard with board
  name, placeholder and cards, the compiled prompt.
- compare-board.js: a fixture board (tags, no tags, string tags, empty
  text, customText, locked, narrow, no colour, backslash path, missing
  snippet) put first in a data copy. Proof: `BOARD IDENTICAL` (372 nodes),
  screenshots at 1400x900 match in the main content; the sidebar header
  differs only by Electron's update/export/Ko-fi buttons (later milestone).
  ACTIONS IDENTICAL and SIDEBAR IDENTICAL still hold.
- Static startup styles Electron's scripts add (metadata panel unlocked)
  are set in the generator; `#currentBoardInfo` stays empty because
  Electron never calls updateCurrentBoardInfo.

## M2b (2026-12-03): card actions

- `rust/core`: `Boards::card_mut`, `remove_card`, `save` (boards.json =
  the board list; app-state.json edited in place: timestamp, boards, card
  colour/compiled colour/background settings, currentBoardId,
  compiledPromptExpanded; each board with a `filePath` written with
  Electron's eight keys, undefined ones left out). `js_num` keeps whole
  numbers as JSON integers. `color.rs`: the picker's maths, checked
  against values node printed from color.js. 34 tests.
- `rust/app`: card header drag and resize handle through a full-window
  layer while the mouse is down (Electron listens on document); same
  clamps, rounding (move: Math.round; resize: parseInt, min 220x140),
  `dragging`/`resizing` classes. Lock/remove/colour buttons, the card
  right-click menu, the colour picker modal, card colours toggle; same
  toasts.
- compare-cards.js: 14 steps with CDP mouse events in both apps at
  1800x1000 (at 1400 the metadata panel covers cards), DOM and toasts
  after each, then the five board files. Every step must change the board
  except the three refused ones, so a step both apps skip cannot pass.
  Proof: `CARDS IDENTICAL` three runs in a row; BOARD, SIDEBAR, ACTIONS
  IDENTICAL still.
- Harness note: Electron applies drag moves in requestAnimationFrame and
  cancels the pending frame on mouseup, so a release right after the last
  move loses it (1 run in 5 before the script waited 300 ms). Rust applies
  every move.
- Known gap: a move/resize starts once the webview returns the card and
  board rects (async); a press-and-release faster than that starts the
  gesture after the release, and the next click ends it.

## M2c1 (2026-12-03): compiled prompt and board actions

- `rust/core` (board.rs): `optimal_card_size` (calculateOptimalCardSize,
  checked against Electron's own function run in node), `PALETTE`,
  `Boards::add_card` (first unused palette colour, else by card count),
  `refresh_snippets`, `create_board_file` (Electron's name/tag checks and
  file name), `compiled_text`, `plain_prompt`, `export_file_name`,
  `export_markdown` (formatForObsidian's text). tests/board_actions.rs:
  4 tests; 38 in all.
- `rust/app`: the five compiled prompt buttons; #boardModal; sidebar board
  click switches (to the loaded board of that name, as Electron's
  fullBoardData); clear board with its locked-card refusal and confirm
  modal (the confirm button text is now per modal); the colour picker
  serves the board background (title, reset #2F3136, current colour or
  --bg-app). Every snippet create adds a card at 100,100 and saves; the
  toast order is Electron's ("Card added..." before "Created snippet").
  Export uses a native save dialog (rfd) and the webview's
  toLocaleString.
- Sidebar fixes the new fixture exposed (compare-sidebar never saw a
  board with tags or a snippet with string tags): board tags container
  style, string tags hidden for non-character snippets, board counts from
  the loaded board, board hover background, folder dropdown "(in parent)"
  only for "/" paths (so never on Windows, as Electron), the snippet
  modal's hidden inline-folder row always in the page.
- compare-m2c.js: 17 steps with real mouse and key input: compiled
  colours off/on, copy, ComfyUI, save as snippet, background preset, new
  board, switch both ways, clear refused, unlock, clear. Compares main
  content, sidebar, open modals and toasts after each step and every file
  under boards/, snippets/ and comfyui/ at the end (Date.now() masked).
  Proof: `M2C IDENTICAL` four runs in a row; BOARD, ACTIONS, SIDEBAR
  IDENTICAL; CARDS IDENTICAL 3 of 4 (the miss was a card x after a drag,
  the Electron requestAnimationFrame race noted under M2b).
- Harness: compare-cards' `at()` scrolls the target into view first (the
  compiled prompt buttons sit below a 1000 px viewport); compare-cards
  exports its helpers and `run` takes steps, a file reader and extra
  snapshots.
- Not checked in the app: Export to Markdown (native dialog; the text is
  unit-tested) and the clipboard contents after Copy (only the toast is
  compared).

## M2c2 (2026-12-03): split, drops on the board, board Trash-drop

- `rust/core`: `Boards::split_card` (UTF-16 offsets as JS; snippet file
  in `Cut Snippets/` with Electron's keys and order, a string of tags
  spread into characters as `[...tags]` does; the card keeps the rest or
  goes; new card 20 px down/right), `remove_board` (never the default).
  2 more tests, 40 in all.
- `rust/app`: #promptBoard takes drops (`drag-over-board` while over):
  a snippet becomes a card at the drop point, a board becomes active
  ("Switched to board: ..."). The drop point is measured in the page
  after the highlight class is removed, as onBoardDrop does. Electron's
  injected drag styles (`.drag-over-board` scale 1.02 etc.) are now in the
  Rust head too. A board dropped on Trash deletes its file, leaves the
  list, switches to the first board if it was active, saves. Text
  selection: a document listener in the page (`SELECTION_JS`, Electron's
  handleTextSelection/showSelectionToolbar) posts the card, start and end
  to Rust; #textSelectionToolbar / #splitTextBtn split it.
- compare-m2c.js: 7 more steps (24): snippet dropped on the board, board
  dropped on the board both ways, a real mouse text selection in card-a,
  split, Trash-drop of the default board (refused) and of Parity Board.
  The toolbar is in every snapshot. Proof: `M2C IDENTICAL` four runs in a
  row; CARDS, BOARD, ACTIONS, SIDEBAR IDENTICAL; 40 tests; clippy clean.
- Harness notes: each step waits 500 ms more (Electron's sidebar redraw
  is debounced); drops turn CSS transitions off in both apps (mid-
  transition the board's rect depends on whether a frame was painted);
  Math.random is pinned to 0 for split (see below); the text selection
  scrolls the page to the top first.
- Known gap: after the compiled prompt buttons are scrolled into view the
  page is scrolled 113 px in Electron and 114 px in Rust, so somewhere
  the page is 1 px taller. Not found yet.

## M3a (2026-12-03): board reference images

- `rust/core/src/images.rs`: `image_file` (relative paths stay inside the
  data folder; absolute ones as given), `drop_missing`
  (validateAndCleanupImages: an image whose `path` is not a file leaves
  the board, legacy `imagePath`-only entries too), `add_image` (copies to
  `snippets/boards/images/<board>/<image id>.<ext>`, Electron's entry
  keys; refuses board ids with a slash, a backslash or a leading dot, and
  copies nothing when the board does not exist), `remove_image` (deletes
  the file and the folder once empty; never the picked source).
  `core/tests/images.rs`: 5 tests, 45 in all.
- `rust/app/src/images.rs`: #referenceImagesContainer (up to six 120 px
  thumbnails as data: URLs, Expand and Remove buttons on hover), cleanup
  on start and on every board switch ("Removed N missing image(s)"),
  Images button upload (native dialog, then the 6-image limit with
  Electron's centered "Image Limit Reached" warning and texts, then per
  file "Processing/Saving/Added reference image" toasts), sidebar
  `.board-image-indicator` and the hover preview (#imagePreviewTooltip,
  right of the board item). Expand and a preview click toast "The image
  viewer is not in the Rust app yet" until M3b.
- compare-m3.js: the fixture board gets six coloured PNGs, one entry whose
  file is missing and one legacy entry. Checks start-up render, sidebar
  hover, leaving it, removing an image; board/snippet files and which
  image files remain. Proof: `M3A IDENTICAL` five runs; M2C, CARDS, BOARD,
  ACTIONS, SIDEBAR IDENTICAL; 45 tests; clippy clean.
- Not driven by the script: upload and the limit warning (both apps open
  the native file dialog first; CDP cannot answer it). Covered by the
  core tests and the warning markup copied from showCenteredWarning.

## M3b (2026-12-03): reference image viewer

- `rust/app/src/images.rs`: `ImageViewer` (viewFullImage): overlay with
  the file name, a close X, the picture (data: URL, at most 70vh, never
  scaled up) and "Path: ...". Closes on X or a click outside the box.
  Opened by a thumbnail's Expand button and by a click in the sidebar
  hover preview (`Ui::viewer`).
- The floating image viewer window (electron/image-viewer.js) is opened
  only by the live preview thumbnail, so it moves to M3c with its caller.
- compare-m3b.js (fixture of compare-m3): open picture 2, close with X,
  open picture 5, close by clicking outside. Main content, viewer markup
  and toasts compared; what fills the picture slot is checked per app
  (Electron "Image not found", Rust a decoded picture). Proof: `M3B
  IDENTICAL` three runs; M3A, M2C IDENTICAL; 45 tests; clippy clean.
- Electron's thumbnails never load, so its Expand button is never shown;
  the script calls viewFullImage directly there. The sidebar preview
  click cannot be compared: Electron never shows the preview, and the
  tooltip's CSS has `pointer-events: none`, so in both apps the mouse
  leaves the board item (hiding it) before it reaches a picture. Kept
  as Electron's CSS; the handler is there for when that is fixed.

## M3c (2026-12-03): live preview and the floating image viewer

- `rust/core`: `images::newest_image` (updateLivePreview's scan: plain
  files with an image extension, any case, newest mtime first, ties in
  directory order; path `<folder>/<name>` with `/`), `LiveImage::key`
  (name + mtime, the change test), `folder_name`. `BoardSettings` keeps
  `monitoredFolder` and saves it. 1 more test, 46 in all.
- `rust/app/src/live.rs`: #setFolderBtn (pick a folder, or stop:
  "Started monitoring folder: X" / "Stopped monitoring folder"; button
  text, title and `monitoring` class as Electron rewrites them, "Set
  Folder" after a stop), #livePreviewContainer (the LIVE thumbnail, red
  "NO IMAGES" / "ERROR" boxes, hover controls with "View full size"),
  a 3 s check, the saved folder watched again at start when it still
  exists. "View full size" opens the in-page viewer titled
  "<name> (Live Preview)" (`images::Viewer` now carries title, alt, path
  and picture for both callers). A click elsewhere on the thumbnail
  opens the floating viewer window: frameless 600x500 (min 300x200),
  src/image-viewer.html's styles, drag by the header, minimise /
  maximise / close, the picture and "Size | Modified | Path"; one window,
  reused for the next picture, closed when monitoring stops.
- compare-m3c.js: the fixture's app-state names a folder with one picture
  (and a .txt), so both apps start watching it; a newer picture lands,
  hover, view full size, close, click the thumbnail, stop. Live
  thumbnail, button, viewer and toasts per step; board files at the end.
  Inline styles are compared by meaning (each element's own longhands,
  sorted, computed values): Electron sets them property by property and
  Dioxus in another order, and `border: none` reads back differently
  depending on how it was set. The Rust floating window is checked
  through its own DevTools target. Proof: `M3C IDENTICAL` three runs;
  M3B, M3A, M2C, CARDS, BOARD IDENTICAL; 46 tests; clippy clean.
- Not driven by the script: the folder dialog (native), an empty or
  unreadable folder (unit-tested scan; the boxes follow Electron's
  markup).
- Harness: `boot()` now also returns the DevTools `port`.

## M3d (2026-12-03): image metadata panel

- Storage (Ronan's choice): Electron keeps the panel in browser
  localStorage (`promptWaffle_metadata_board_<id>`,
  `promptWaffle_metadata_locked_board_<id>`), outside the data folder. The
  Rust app keeps it in `boards/metadata.json` (`{"boards": {"<id>":
  {"metadata": {...}, "locked": bool}}}`), so it travels with the data
  folder and its backups. While that file does not exist, startup copies
  Electron's values out of `<userData>/Local Storage/leveldb`, from a
  temporary copy (the original is never opened, never written). Nothing
  found: nothing written, so a later start can still import.
- `rusty-leveldb` (pure Rust) reads that database: Chromium compacts
  localStorage into snappy-compressed .ldb tables, which a parser of the
  .log file alone would miss. Keys are `_file://\0` + a 0x01 (Latin-1) or
  0x00 (UTF-16LE) prefixed string; values likewise.
- `rust/core/src/metadata.rs`: the nine fields, copy text ("Label: value"
  lines), paste parsing (Electron's label regexes; a later line wins),
  `Saved` load/save, `read_electron`, `import_once`. 5 tests (one makes a
  real leveldb with Latin-1 and UTF-16 values) plus an ignored test that
  reads a real profile through `PW_ELECTRON_USER_DATA`. Ronan's profile:
  4 boards, all fields empty, unlocked.
- `rust/app/src/metadata.rs`: the panel (.metadata-panel slot in
  html-to-rsx): collapse, lock (inputs, Paste and Clear disabled with
  updateInputFieldsState's opacity/cursor), the nine inputs saved on each
  input, Paste / Clear / Copy with Electron's toasts, values per board.
  Number inputs and selects show only what they can hold, as the HTML
  controls do.
- Clipboard: copy and paste now use the system clipboard (`arboard`,
  no image support). The webview's `navigator.clipboard` fails when the
  page is not focused (seen under the parity harness: nothing written,
  reads refused). Also used by the compiled prompt's Copy and Copy as
  Markdown.
- compare-m3d.js: type fields, choose sampler and scheduler, lock, Clear
  while locked, unlock, Copy (system clipboard read back), Clear, Paste
  (good text, then junk), collapse, expand, switch board, type there,
  switch back. Panel DOM (inline styles by computed meaning, `disabled`
  by presence), input values and toasts per step; the copied text; what
  each app saved (Electron's localStorage vs metadata.json, one shape);
  then Rust started on Electron's own profile must import and show
  Electron's values. Rust's board files must be untouched. Electron is
  closed through its window so Chromium writes localStorage to disk (a
  killed Electron loses the last writes). The user's clipboard is saved
  and put back. Proof: `M3D IDENTICAL`; every earlier script IDENTICAL;
  tests pass; clippy clean.
- Harness: compare-cards `run()` also returns `eval`.

## M4a (2026-12-03): Wildcard Studio

- M4 is split: M4a the studio itself (reads, rolls, assembles); M4b what
  it writes (Save Snippet, Create Profile, the snippet menus' "Create
  Wildcard Studio Profile" and "Edit with PromptKit").
- `rust/core/src/wildcards.rs`: categories (folders of `wildcards/`,
  directory order, kept when empty) and their lists (`.txt`, one item per
  line, blanks and `#` lines dropped, a leading `-`/`*` removed, empty
  lists skipped), display names ("hair_color" -> "Hair Color"), the
  default lists written only when `wildcards/` is missing, profiles
  (`profiles/*.json` and the name/description/`positive:`/`negative:`
  `.txt` form; a file that does not parse is skipped and logged), and
  assemblePrompts (profile terms + top items, middle, bottom; joined and
  de-duplicated case-insensitively; the negative from the profile). 5
  tests.
- `rust/app/src/wildcards.rs`: #promptKitModal as Electron builds it
  (feather `<i>` wrappers kept round each icon `<svg>`): profile select,
  categories (first unfolded, header folds), per list lock / section /
  dice with Electron's titles, toasts and the 200 ms scale "pulse" left
  as `transform: scale(1)`, category shuffle (locks respected, its three
  messages, "No wildcards to randomize in this category"), the four
  read-only prompt boxes, the profile form with Clear Form, the save
  options (name, tags, folder select from the sidebar tree with native
  paths), Clear All, Cancel. Opened from #promptKitBtn and
  #openWildcardStudioBtn. Each open reloads lists and profiles, toasts
  categories that came or went since the last open, clears the rolls,
  the profile, the sections and the folder; locks and typed form text
  stay, as in Electron. Create Profile and Save Snippet toast "not in the
  Rust app yet" until M4b.
- Dice use a random pick from std's RandomState (no rand crate).
- compare-m4.js: a fixture holding exactly Electron's default lists (its
  rewrite then changes nothing), a `zz_fixed` category of one-item lists
  (so both apps roll the same), an empty category, one profile, a broken
  one and a README. Steps: open, fold, unfold, roll, re-roll, move lists
  to top/bottom, duplicate item (de-duplicated), lock, roll locked,
  shuffle, shuffle empty, unlock, fill and clear the forms, Clear All,
  lock, Cancel, then a category added and one removed on disk and the
  studio reopened from the controls button, roll the new list. Modal DOM
  (styles by computed meaning, `readonly` by presence, profile select
  masked to its placeholder), field values and toasts per step; wildcard
  files the same in both; Rust's board files untouched. Rust alone: the
  profile list and a profile's terms in the top section. Proof: `M4A
  IDENTICAL`.

## M4b (2026-12-03): what Wildcard Studio writes

- `rust/core`: `Store::save_studio_snippet` (file `<name>_<ms>.json`, `[^a-zA-Z0-9]`
  -> `_` per UTF-16 unit, in the chosen folder; keys and order as
  Electron: id, text, tags, created, modified, title, description
  "Generated with PromptKit", category, version), `wildcards::check_profile`
  / `create_profile` (`profiles/<lower name>.json`, id `profile_<ms>`,
  terms split on commas, empties dropped, negative `[]`, description
  "Custom profile" when empty), `profile_from_snippet` (name from the first
  three words, cut to 30 UTF-16 units; description quotes the first 100
  units and adds "..." past that). 4 new tests.
- `rust/app`: Save Snippet (refuses without a name, saves the positive
  prompt, redraws the sidebar, closes, toasts), Create Profile (its two
  refusals, then the file, the list reloaded, the form cleared), "Create
  Wildcard Studio Profile" from the right-click and click menus (empty
  snippet: "No snippet content to create profile from"; otherwise the
  form filled, scrolled to and the name selected), "Edit with PromptKit"
  opens the studio.
- compare-m4b.js: save without a name, roll two lists, save into
  `Fixture\Deep` with a non-ASCII name and loose tags, reopen, the two
  profile refusals and a profile, the profile form from a long snippet's
  right-click menu and from an empty snippet's click menu. Modal, fields,
  focus, sidebar and toasts per step; the written snippet and profile
  files byte-identical (times masked); Rust's board files untouched but
  for `uiState.expandedFolders` (saved on change since M1c). Proof:
  `M4B IDENTICAL` three runs in a row.
- Found in the screenshot, not by the scripts (they compare DOM, not
  `::after` text): the page head had no charset, so WebView2 read
  style.css's '▼' category arrow as Windows-1252 ("â–¼"). Every
  non-ASCII character in style.css was affected since M0. Fixed with
  `<meta charset="UTF-8">` first in the custom head.

## M5a (2026-12-03): Character Builder

- M5 is split: M5a the builder (library, editor, preview, Add / Update /
  Clear, Copy, Add to Board); M5b Delete, Duplicate, reference images,
  Export Markdown, header drag; M5c the board's character images panel.
- `rust/core/src/characters.rs`: load `snippets/characters/*.json` (made if
  missing; `characterData` of a `type: "character"` snippet, or an older
  file that is the character itself; unparseable files skipped and
  logged; `filePath` set to "snippets/characters/<file>" in place), the
  prompt (every field but the name, then the comma-split tags), the
  library description, new characters (`char_<ms>_<9 base-36>`, keys in
  createNewCharacter's order), the save refusals (no name; the name of
  another saved character) and the save itself (form fields assigned in
  getCharacterFromForm's order, so `genitals` lands after `modified` as in
  Electron's files; `<name stripped to [A-Za-z0-9 -]>_<id>.json` for a new
  one; snippet keys name, text, tags, type, created, modified,
  characterData). 5 tests.
- `rust/app/src/characters.rs`: #characterBuilderModal as Electron builds
  it; opened from #openCharacterBuilderBtn with a new empty character and
  the name focused; library click selects; inputs drive the preview; Add
  Character, Update Character ("added" then "updated", as Electron), Clear,
  Copy to Clipboard, Add to Board (random spot 100-300, modal closes);
  closes from x and the backdrop, leaving `transform: translate(0px, 0px)`
  on the content as Electron's closeModal does. Delete, Duplicate, images
  and Export Markdown toast "not in the Rust app yet" until M5b.
- The library is read from disk on each open (Electron reads it once at
  startup).
- compare-m5.js: fixture adds a new-format character, an old-format one
  and a broken file to the user's own. Steps: open, add without a name,
  type, add, clear, update without a name, copy with nothing, duplicate
  name, add to board with no content, add to board unsaved, select,
  edit and update, copy, select the old-format one, select and add to
  board, reopen, close by the backdrop. Modal DOM, field values, preview,
  focus, board card texts, sidebar and toasts per step; the character
  files byte-identical (times and ids masked); the cards on the board.
  Proof: `M5A IDENTICAL` three runs in a row.

## M5b (2026-12-03): Character Builder deletes, duplicates, images

- `rust/core/src/characters.rs`: `save` takes the picked images and writes
  them as `snippets/characters/images/<id>_<slot>.<ext>` (ext as the file
  name has it) before the JSON, setting `imagePathN` (after `filePath`
  for a new key, as Electron); `duplicate_name` (generateDuplicateName's
  regex: "Ann" -> "Ann_01", "Ann_07" -> "Ann_08", the first not taken);
  `duplicate` (new id and name, `<name>_copy_<ms>_<suffix>.json`, images
  copied byte for byte to the new id, `imagePath1/2` null when absent);
  `delete` (the JSON only; images stay, as in Electron); `delete_image`;
  `markdown` (generateMarkdown). 8 tests in all.
- `rust/app/src/characters.rs`: Duplicate and Delete in the library
  (Delete through the shared confirmation, "Delete Character"); the image
  slots (Choose / Change Image N, Remove through "Delete Image" with
  Confirm, Update), library thumbnails (hidden when the file is gone);
  Export Markdown through the save dialog; dragging the header moves the
  box (`transform: translate`, cursor grabbing/move).
- A picked file reaches Rust two ways: Dioxus's own file dialog (a real
  click) and a page listener that reads a file put on the input by other
  means (what CDP's DOM.setFileInputFiles does), so the parity script can
  pick images in both apps.
- The studio and builder now render before the dialogs, as in Electron's
  page order, so the confirmation box covers the builder.
- Harness: Electron's loading screen fades out over 0.5 s; in a covered
  window the fade stalled and it kept swallowing clicks (compare-m5 failed
  with "not shown"). compare-cards `run` now ends the fade once the screen
  is marked hidden.
- compare-m5b.js: fixture adds a character with an image on disk and one
  whose image is gone. Steps: open, select both, Update unsaved, pick an
  image into slot 2 and Update, remove image 1 (cancel, confirm),
  duplicate twice, delete a copy (cancel, confirm), delete the one in the
  editor, drag the header. Modal, fields, confirmation box, transform,
  cursor, toasts, sidebar per step; character JSON byte-identical (times,
  ids, copy names masked); image file names; Rust's copies equal the
  picked bytes. Proof: `M5B IDENTICAL` three runs in a row (Electron
  damaged both of its copies each time).
- Export Markdown's text is covered by `markdown_export`; the native save
  dialog cannot be driven by CDP.

## M5c (2026-12-03): the board's Active Character panel

- `rust/app/src/character_panel.rs`: #characterImagesDisplay shows the
  reference images of the first character card on the active board
  (characterDisplay.js's updateCharacterDisplayForBoard): one thumb per
  `imagePathN` whose file exists, "No reference images for this
  character" when the character names none, nothing when no card is a
  character. A thumb opens the full-size viewer (`.image-viewer-modal`,
  title, picture, red close button); the backdrop, the close button and
  Escape close it, clicks on the title or picture do not. The panel's
  close button hides it until the board or its first character changes
  (Electron would have re-shown it on the next board update; it never
  ran, so there is no Electron behaviour to match here).
- Thumbs are data: URLs read once per board change (a memo over the
  boards and the active board id), not on every builder keystroke.
- compare-m5c.js: with a character card on the fixture board, both apps
  render the same board once the panel is set aside, and Electron's panel
  stays hidden (the bug below). Then the Rust panel step by step against
  characterDisplay.js: Ann (two images: thumbs, viewer for each, title and
  picture clicks, Escape, backdrop, close button, panel close), Ghost (its
  image file is gone: empty panel), Plain (no images: the note), no
  character card (hidden). Test pictures are 64x64 so a click on the
  picture lands on it. Proof: `M5C IDENTICAL`.

## M6a (2026-12-03): backup export, import, verify

M6 is split: M6a backup ZIPs, M6b update check and self-update, M6c the
Windows installer and smoke test.

- `rust/core/src/backup.rs` (new dependency: `zip`, deflate only):
  `export` writes `snippets`, `boards`, `profiles`, `wildcards` (folders as
  "name/" entries, parents first, as adm-zip's addLocalFolder walks) and
  `export_manifest.json` (version, exportDate, appVersion, folders);
  `file_name` is `PromptWaffle_Backup_<utc yyyymmdd>.zip`; `import` copies
  the four folders to `backup_before_import_<ms>` then writes every entry
  over the data folder (files not in the backup stay, as extractAllTo);
  `verify` counts snippets, boards, characters, character and board
  images, profiles, wildcards, and reports invalid JSON, a missing
  `snippets`/`boards` folder, and a missing manifest. 5 tests.
- Import writes only entries under the four folders, each part a plain
  name: `..`, absolute paths, drive letters and other top-level entries
  are left out (and logged). adm-zip's extractAllTo writes whatever the
  ZIP names.
- `rust/app/src/backup.rs`: the three sidebar buttons and the Ko-fi link
  (opens the page in the default browser; not driven by the script, which
  would open a real browser). Confirm and alert are the page's own, as in
  Electron. After an import the restart question rebuilds the whole UI
  from the data folder: `App` renders `Main` as a one-item keyed list and
  bumps the key (a key on a lone child only updates it, so hooks kept the
  old data; found by the script's imported-folder check).
- The sidebar logo block now has Check for Updates (wired in M6b), the
  three data buttons and the Ko-fi link, so it matches Electron's.
  Their labels start with a space, as Electron's HTML whitespace draws
  one between icon and text; the DOM compare trims text, so screenshots
  of both apps caught it.
- Test seam: with `PW_TEST_DIALOG_FILE` set, the backup file dialogs
  answer with that file's text (empty: cancelled). Harness: `boot` takes
  `opts.env` and `opts.inspectMain` (Electron's `--inspect=0`, `main(expr)`
  evaluates in its main process, where the script replaces
  dialog.showSaveDialog/showOpenDialog); compare-cards `run` takes `boot`
  options and a `setup` hook, and exports `ready` (tutorial and loading
  screen, also needed after Electron's reload).
- compare-m6a.js: export cancelled and saved, verify cancelled / the
  export / bad JSON without boards / not a ZIP, import declined, import
  over changed data (a snippet edited, one deleted, a folder only the
  backup has) and restart. Toasts, confirm/alert text and the toasts
  showing when each opened, board, sidebar and logo block per step; the
  two ZIPs entry by entry; the data folder after import, the pre-import
  copy, and the imported folder in the restarted Rust sidebar. Masked:
  ZIP entry order (adm-zip sorts by localeCompare when writing; Rust
  writes parents before children), the manifest's time and app version,
  the not-a-ZIP error text, app-state.json and the board files Electron
  rewrites at startup (M2a: Rust writes nothing at load). Proof:
  `M6A IDENTICAL`.

## M6b (2026-12-03): update check and self-update

Ronan's call: the Rust app reads the same release files as Electron 1.x,
so 1.x installs update straight into 2.0 once a Rust release with an NSIS
installer and latest.yml is published (M6c).

- `rust/core/src/update.rs` (new dependencies: `sha2`, `base64`):
  electron-updater's GitHub protocol: `<repo>/releases/latest` asked for
  as JSON gives `tag_name`, `<repo>/releases/download/<tag>/latest.yml`
  names the installer (first `files` entry, else `path`) and its base64
  sha512; semver compare with pre-releases (2.0.0 > 2.0.0-alpha.0);
  refuses latest.yml naming an installer outside the release folder, and
  tags with slashes. 5 tests.
- `rust/app/src/update.rs` (new dependency: `ureq`): the button (class
  `loading`, disabled while checking); "Update Available", "Downloading
  Update" (percent) and "Update Ready", markup as auto-updater-ui.js
  builds them; the installer is saved to
  %LOCALAPPDATA%\promptwaffle-updater\pending after its sha512 matches;
  Install & Restart runs it with `--updated --force-run` and quits; Install
  Later runs it with `--updated /S` when the window closes
  (electron-updater's autoInstallOnAppQuit). Outcomes: newer release ->
  Update Available; same or older, or no latest.yml -> "You are running the
  latest version!"; failure -> "Update check failed: <error>"; bad
  download -> "Download failed: <error>".
- Startup check 3 s after launch, once per launch, showing only an
  available update. Debug builds skip it unless `PW_UPDATE_BASE` is set
  (Electron skips it when not packaged). `PW_UPDATE_BASE` replaces the
  repository URL (the parity script's server).
- Not ported: Electron's fallback when the updater fails, which asks the
  GitHub API and, for a newer release, toasts "New version available" and
  opens `#updateModal` (changelog, Download opens the release page, Remind
  Me Later). It only matters for a newer release without latest.yml
  (portable-only); Rust says "latest version" then. Candidate for M7.
- compare-m6b.js: a local server plays GitHub; Electron's updater is
  pointed at it over the main-process inspector (forceDevUpdateConfig,
  generic provider) and its GitHub API fallback answers from the same
  server; the installer is `fake_installer` (rust/app/examples), which logs
  its arguments; LOCALAPPDATA is a temp folder; the window is closed with
  WM_CLOSE (taskkill without /F) so both apps see a real quit. Steps:
  older release, no latest.yml, server failing, newer release, Skip, wrong
  sha512, download to Update Ready, Install Later + close, and a second
  run with Install & Restart; Rust only, the startup check. Toasts, the
  visible update boxes (icons reduced to a marker), the button, and the
  installer's arguments. Masked: Electron's extra toasts (below) and the
  error texts after "Update check failed:" / "Download failed:". Proof:
  `M6B IDENTICAL`.
- Flake seen: in the M6b sweep compare-cards once differed by a card's x
  after a drag (Rust 182); it passed alone twice right after. A drag under
  load; watch for it.

## M6c (2026-12-04): Windows installer

Ronan dropped the smoke test from M6 ("focus on the function you are
moving/fixing"); steps now run only their own checks.

- `scripts/build-rust-installer.js`: `cargo build --release`, stages
  `dist-rust/win-unpacked/PromptWaffle.exe` (the NSIS script starts and
  closes `<productName>.exe`) and `resources/{boards,snippets,profiles,
  wildcards}` (the first-run seed `bundled_dir` looks for beside the exe),
  then runs electron-builder `--win nsis --prepackaged` with package.json's
  build config: appId com.promptwaffle.app, one-click per-user install to
  %LOCALAPPDATA%\Programs\promptwaffle, artifact
  `PromptWaffle-Setup-<version>.exe`, version from rust/Cargo.toml. Same
  installer family as 1.x, so installing over 1.x replaces it in place and
  %APPDATA%\promptwaffle stays.
- electron-builder writes latest.yml even for 2.0.0-alpha.0 (not
  alpha.yml). Both updaters find releases through GitHub's
  /releases/latest, which skips releases marked pre-release; an alpha or
  beta must be published as a GitHub pre-release or 1.x installs will
  update to it.
- Checked without installing: the installer's payload (7za from
  electron-builder's cache) holds an exe byte-identical to
  target/release/promptwaffle.exe and the four seed folders identical to
  the repo's; latest.yml's sha512 and size match the installer (3.7 MB);
  its layout is the one pw_core::update::parse_latest reads (files/url/
  sha512/size, path, releaseDate).
- Installed for real (Ronan: "Install it"), 2026-12-03: the installer
  exits 0; %LOCALAPPDATA%\Programs\promptwaffle holds PromptWaffle.exe,
  "Uninstall PromptWaffle.exe" and resources\{boards,profiles,snippets,
  wildcards}; HKCU uninstall entry "PromptWaffle 2.0.0-alpha.0" with
  UninstallString `... /currentuser`; desktop and Start Menu shortcuts;
  the installed app starts on the real data folder and shows its boards.
  Its startup update check reaches GitHub (1.5.1 has no latest.yml, so it
  stays silent).
- Not checked: an update from a real GitHub release.

## M7a (2026-12-04): README checklist, board menu, sidebar expand

Every bullet under README "Features", against the Rust app.

| README feature | Rust | Checked by |
|---|---|---|
| Create & edit snippets, tags | M1b | compare-actions |
| Nested folders, drag-and-drop | M1b, M1d | compare-actions, compare-sidebar |
| Tag search | M1c | compare-sidebar |
| Duplicate & split | M1b, M2c2 | compare-actions, compare-m2c |
| Import from clipboard (board menu "Create from Clipboard") | **M7a** | compare-m7a |
| Drag snippets onto boards, multiple boards | M2a, M2c2 | compare-board, compare-m2c |
| Card colours, resize, lock | M2b | compare-cards |
| Compiled prompt, colour toggle, live update, save as snippet | M2c1 | compare-m2c |
| Text selection → new snippet | M2c2 | compare-m2c |
| Wildcard Studio: profiles, dice, sections, dedup, profile creation, auto-refresh | M4a, M4b | compare-m4, compare-m4b |
| Character Builder: create, images, library, prompt, duplicate, copy, Markdown, sidebar, drag to board | M5a-c | compare-m5, compare-m5b, compare-m5c |
| Board reference images, thumbnails, viewer, expand/remove | M3a, M3b | compare-m3, compare-m3b |
| Live image preview folder | M3c | compare-m3c |
| Image metadata panel | M3d | compare-m3d |
| Move snippets/boards between folders | M1d | compare-sidebar |
| Sorting | M1c | compare-sidebar |
| Collapse all, clear board | M1c, M2c1 | compare-sidebar, compare-m2c |
| Snippet/card context menus | M1b, M2b | compare-actions, compare-cards |
| Board context menu (new snippet/board, image) | **M7a** | compare-m7a |
| Dark theme, responsive layout | style.css reused as-is | every compare script |
| Expandable sidebar (#sidebarExpandBtn) | **M7a** | compare-m7a |
| Keyboard shortcuts | Escape/Enter in dialogs, viewers, menus; Ctrl+Shift+T / U (**M7b**) | compare-m7b |
| Toasts | everywhere | every compare script (toasts compared) |
| Local JSON files, saved on change | M0-M2 | compare-actions, compare-cards (files) |
| Cross-platform (macOS, Linux) | **not built or run yet** | M7 later |
| Backup export/import/verify (README Quick Start / 1.5 notes) | M6a | compare-m6a |
| Update check, self-update, installer | M6b, M6c | compare-m6b, real install |
| Welcome tutorial (README "First Launch") | **M7b** | compare-m7b |
| Loading screen (1.3.1 notes; fake progress) | dropped in M7b (Ronan, 2026-12-04) | n/a |

- Board menu (`menus::BoardMenu`, `MenuKind::Board`): right click on
  #promptBoard or its placeholder (cards stop it; the board name has
  pointer-events: none, so it opens there too, as in Electron). Items as
  Electron: Create New Snippet, Create from Clipboard (clipboard text in
  Create Snippet, all selected; "Clipboard is empty. Please copy some text
  first." for blank text), Create New Board, Add Reference Image.
- Found while testing: `images::upload` spawned its task in the caller's
  scope; from the menu, that scope unmounts as the menu closes and the
  task was dropped (no dialog, no image). It now uses `spawn_forever`.
- `images::upload` honours `PW_TEST_DIALOG_FILE` (one path per line, empty
  = cancel), as the backup dialogs do, so a script can add images.
- Harness: Rust boots get their own WebView2 profile
  (`WEBVIEW2_USER_DATA_FOLDER` under the run's temp folder). With the
  installed PromptWaffle running, a test instance joined its WebView2
  browser, which has no debugging port ("rust: no page target").
- `scripts/compare-m7a.js`: both apps on their own fixture copy; menu
  markup, close on click, each item (modal state incl. textarea selection,
  toasts, the added image), card and board-name right clicks, sidebar
  expand twice. M7A IDENTICAL. compare-m3 re-run (shares upload and the
  harness): M3A IDENTICAL.

## M7b (2026-12-04): first-run tour, Ctrl+Shift+T/U, no loading screen

- `tutorial::Tutorial` (src/tutorial.js): the nine steps (text and images
  copied into `assets/tutorial-steps.json`), shown 1 s after start when
  app-state.json's `tutorial.tutorialShown` is not true; starting it sets
  the flag (`pw_core::state::save_tutorial_shown`, other fields kept).
  Next/Previous, ArrowRight/Enter, ArrowLeft, Escape, Skip and a backdrop
  click as in Electron; Finish/Skip toast "Tutorial completed! Welcome to
  PromptWaffle!".
- Electron also kept the flag in localStorage and wrote app-state.json
  only with its next board autosave. A 1.x user has the flag in
  app-state.json once any board was saved after the tour, so upgrades do
  not see it again; the leveldb import is not used for it.
- One page keydown listener (replaced, not doubled, after an import
  restart) sends Ctrl+Shift+T, Ctrl+Shift+U and the tour keys to Rust.
  Ctrl+Shift+U runs the same check as Check for Updates (Electron's
  shortcut used its older GitHub version checker and modal).
- Ctrl+Shift+T clears the flag on disk and toasts "Tutorial reset!
  Restart the app to see it again." Electron says to refresh the page,
  which its window cannot do.
- Loading screen (src/utils/loading-screen.js) dropped, Ronan 2026-12-04:
  its bar is timed (seven 300 ms stages), not tied to loading, and hid the
  window for about 3 s. The Rust window draws at once.
- `scripts/compare-m7b.js`: own boot (compare-cards' ready() clicks Skip
  and would close Electron's tour). Runs A (steps and keys to Finish, then
  a restart: no tour), B (Escape, Ctrl+Shift+T, restart), C (backdrop),
  and Ctrl+Shift+U in Rust only against a closed port.

## Impeccable critique of the main window (2026-12-04): decisions

Score 17/40, 42 findings (P0 5, P1 11, P2 15, P3 11). The full report is in
`.impeccable/critique/2026-12-04T07-56-22Z__rust-app-src-main-rs.md`, which is not committed.

Ronan's rulings:
- **Defects now, design after 2.0.** These are fixed before the redesign because they
  are bugs, not parity choices:
  - F9: the snippet context menu and quick menu are not clamped to the viewport, so
    Duplicate and Delete can render off-screen.
  - F10: the Wildcard Studio footer sits on top of the content.
  - F5: the sidebar scrolls away and leaves a black void.
  - F11: Escape does not close the menus or Wildcard Studio.

  Layout and visual changes wait until 2.0 has shipped.
- **Post-2.0 direction: a quiet tool, prompt first.**
  - The chrome is neutral.
  - The board and a docked, always-visible compiled prompt dominate the window.
  - Send to ComfyUI is the only primary button.
- **First fix pass: P0 and P1.** The 16 issues are F1-F11, F15, F21, F22, F24 and F28.
- **Image Metadata: collapsed until used.**

## Post-2.0 redesign (branch `redesign`, off rust-port)

Ronan said to start the redesign before 2.0 ships. It lives on its own branch so
that 2.0 (`rust-port`, PR #9) keeps the 1.x look. The scope is the critique's
P0 and P1 issues, in a quiet tool, prompt-first direction. Each step stops to
show a run.

- **Step 1 (layout): F1, F2, F15.**
  - The compiled prompt is docked (sticky) at the bottom of the window, so it is
    always in view. Expanded mode still opens over the board as before.
  - The empty `#currentBoardInfo` band and the rainbow rule are removed.
  - Send to ComfyUI is the window's only primary button, on the right in
    indigo-600 (white text above 4.5:1).
  - The dock buttons share one height, with their icons aligned to the text.
- **Step 2 (slim header): F28, F6, F7, plus collapsing Image Metadata and the
  empty Reference Images section.**
  - The captions under the toolbar buttons are removed. They repeated the
    tooltips at 9.6px and 3.1:1 contrast.
  - The sidebar top is now one row: a 32px logo, the name and version, and a
    "..." app menu. The menu holds Check for Updates, Export, Import, Verify and
    Ko-fi, with the same ids as before. It is anchored to its button, so it also
    opens in the right place from the keyboard.
    - The snippet library went from 247px to 651px tall at 1400x900.
  - Hide Colors is now a neutral pressed toggle (aria-pressed), not solid green
    at 1.5:1.
  - Image Metadata opens only when the board has metadata. Collapsed, it is a
    small tab. Open, its hide button sits in the header, because at the panel's
    foot it was under the dock.
  - Reference Images is hidden while the board has no images and no active
    character, using CSS `:has()`. The Images button stays in the toolbar.
  - The dock's z-index was raised above the board panels (a collapsed panel
    used to cover Send).
  - The board went from about 290px to 436px visible.
- **Step 3: click-to-add and shortcuts (F3, F4).** Also: Send to ComfyUI is
  removed.
  - Click or Enter on a snippet adds it to the board. It goes at the first free
    spot, row by row from the top left, with a 12px gap
    (`pw_core::board::free_spot`, which has a test).
  - Snippets are focusable (`tabindex` 0, with a focus ring).
  - "Add to Board" is the first item in the snippet right-click menu.
  - The left-click quick menu is removed. Every item it had is also in the
    right-click menu.
  - Shortcuts on the main window are ignored while a dialog is open:
    - Ctrl+Shift+C copies the prompt.
    - Ctrl+F or `/` focuses search.
    - Ctrl+N opens a new snippet.

    Tooltips and placeholders name the keys. The empty board now reads "Click or
    drag a snippet to add it to the board".
  - **Ronan, 2026-12-04: "send to comfy can be removed we are going to rework
    that function later".** The button, `send_to_comfyui` and its shortcut are
    gone. Copy to Clipboard is now the dock's one primary button. The old code
    is in git (1a10099) for when Send is reworked.
- **Step 4: Wildcard Studio and Character Builder (F21, F22, F24, F8).**
  - **F21, Wildcard Studio's Clear All.** It now sits on the left, away from
    Cancel and Save, and is plain red text instead of a solid red button. When
    there are selections, sections or a profile to lose, the first click turns it
    into "Click again to clear" for 3 s.
  - **F22, Character card buttons.** Duplicate and Delete are 32px tall, and
    Delete has red text. Delete still asks for confirmation.
  - **F24, Character Builder sizes.**
    - Labels are 13px, inputs 14px at 32px tall, buttons 13px at 32px, and the
      image buttons 12px at 28px. The CSS is scoped to the Builder, because
      `.form-group` is shared.
    - The Add, Update, Clear and Add to Board row is pinned in view; only the
      editor scrolls.
    - Add Character is the one primary button. The rest are secondary, because
      white on amber, green and blue failed contrast.
  - **F8, metadata placeholders.** They now read "e.g., 7", "e.g., 20" and so
    on, so they look like examples rather than filled-in values.

  This completes the critique's P0 and P1 list on `redesign`.
- **Overnight pass 1.** Critique 2 scored 23/40, up from 17. Detector findings
  fell from 31 to 17. Audit 1 scored 10/20. The snapshots are in
  `.impeccable/`.
- **Harden.**
  - Toast timers use spawn_forever. A toast raised by a card that then unmounts
    used to stay forever and cover the toolbar.
  - Escape closes whatever is on top: a menu, the colour picker, an image
    viewer, a dialog, Character Builder, then Wildcard Studio.
  - Dialogs have role="dialog" and aria-modal. A dialog takes focus when it
    opens, and Tab stays inside it.
  - Removing a card can be undone with Ctrl+Z (Boards::take_card and
    restore_card, which have a test).
  - Folders are keyboard buttons (Enter or Space, aria-expanded).
  - A search with no results says so and offers "Clear search". The clear ×
    sits inside the search box: an old `!important` static rule had pushed it
    out.
  - Character Builder's Update and Add to Board are disabled until a saved
    character is selected.
- **Layout and typeset** (0106f99).
  - The toolbar is one row: 61px high at 1920 and 105px at 1280–1400, down
    from 225px. Group captions are kept for screen readers only.
  - The sidebar widen control moved into the brand row; it used to sit over
    the folder list.
  - Form controls use Inter instead of Arial. The studio's "Middle" picker is
    shown whole, and its labels went from 10px to 12px.
  - The colour toggles are named "Card colors" and "Highlight cards".
    "Images" became "Add image", now a secondary button, and "Monitor"
    became "Watch folder".
- **Clarify and quieter** (1a0d98a).
  - The open metadata panel scrolls inside itself. Its fixed 700px height had
    made the page scroll.
  - Wildcard Studio has one icon (shuffle).
  - Studio headings lost their stripes, the randomize buttons are ghost
    buttons, and Save is the only filled action.
- **Colorize, animate, distill, polish** (5fa7888).
  - Stored card colours are kept; a 38% dark overlay brings text contrast to
    at least 4.5:1, up from 1.9:1 for green.
  - Transitions animate paint properties only (--pw-tprops), and
    reduced-motion is respected.
  - The !important force-visibility block is gone. The sidebar layout was
    compared element by element and is unchanged.
  - Folder actions show on hover or focus. Delete is styled as danger after a
    separator.
- **Document** (5fddffa). DESIGN.md, "The Quiet Workbench", now records the
  system: tokens, one primary per surface, and do's and don'ts.
- **Overnight pass 2.**
  - Scores: critique 3 is 26/40 (it was 23, and 17 before that). Detector
    findings went 31, then 17, then 3, and are now 0. Audit 2 is 16/20, up
    from 10.
  - Residual fixes (7c56125, 3b49591):
    - "+ New" is now a toolbar button, and every primary fill uses #4f46e5.
    - Wildcard Studio has a close button and a sticky Save row.
    - The folder list fits the 320px sidebar; it used to measure 352px.
    - Dialog secondary buttons use chalk text, and dock buttons match the
      toolbar.
    - Focus rings are indigo.
    - Discord-palette hex values became tokens.
    - Snippet rows are named buttons, and card actions are 28px.
  - Left for Ronan, because they are product calls rather than defects:
    - Drop the sidebar's Wildcard Studio icon, or the trash icon that cannot
      be clicked.
    - Add Keyboard shortcuts and Restart tour to the app menu.
    - Fold "Create New Profile" in Wildcard Studio into a disclosure.
    - Show the root drop zone only while dragging.
    - Fix Character Builder's filled per-row Duplicate and Delete.
    - Fix the board name being shown twice.
- Product calls (2026-12-05, Ronan: "Yes, do those"):
  - The sidebar's Wildcard Studio button is gone; the toolbar one stays.
  - Trash and "Drop here to move to root" now appear only while something
    is being dragged. Trash shows only for snippets and boards, the two
    things it can delete. It was a button that did nothing when clicked.
  - The app menu has Keyboard Shortcuts (a dialog listing every key
    tutorial.rs handles) and Restart Tour. Ctrl+Shift+T now opens the tour
    at once. In 1.x it only cleared the flag and asked for a restart.
  - Wildcard Studio's Create New Profile is folded behind a toggle. It
    unfolds by itself when "Create Wildcard Studio Profile" fills it in
    from a snippet, and folds again after a profile is created.
  - Character Builder rows use ghost copy and trash icons, named
    "Duplicate <name>" and "Delete <name>", instead of filled buttons.
  - The board-name chip on the board is gone; the toolbar's board picker
    already names the board.
- Critique 4 (2026-12-05, dual-agent, 23/40; was 26): the drop comes
  from a deeper pass over the dialogs, not from regressions. P1s:
  - Cards go off-board at 1366, with the scrollbar under the dock.
  - Character Builder and Wildcard Studio throw away edits when closed.
  - Error toasts show raw OS text and vanish after 3 s.
  - Character Builder's x has no accessible name.
  Detector: main view 0; dialogs show #6b7280 used as text (3.1 and
  3.9:1). Snapshot: .impeccable/critique/2026-12-05T18-54-16Z.
- Compiled prompt dock, slim command bar (Ronan picked it from three
  layouts):
  - One row holds PROMPT, a card/word count, ghost Highlight / Save as
    snippet / Export, fold and expand icons, and the indigo Copy.
  - The prompt grows from 2 to 6 lines, with no resize grip and no input
    look (critique F31).
  - Fold shows one line; expand still covers the board.
  - On an empty board the prompt says what to do and Copy is disabled.
  - Below 1100px the ghost buttons show icons only.
  - Labels changed: "Copy to Clipboard" -> "Copy", "Highlight cards" ->
    "Highlight", "Export to Markdown" -> "Export".
- Critique 4 P1 fixes (Ronan: "The 4 major issues"):
  - F1: the main column is now exactly the window's height and the board
    takes what the toolbar and dock leave, so the dock no longer covers
    the board's bottom or its scrollbar. The board's padding made it 16px
    too tall until box-sizing became border-box. A "N cards out of view"
    pill (bottom left of the board) appears while cards are less than
    half visible; clicking it scrolls to the next one. It is polled every
    400 ms from JS (OFF_BOARD_JS). Also checked with the metadata panel
    open.
  - F2: closing Character Builder or Wildcard Studio keeps the draft
    instead of asking. The builder keeps a changed form or picked images;
    the studio keeps its picks when the wildcards are unchanged. Clear
    and Clear All start over; a successful Studio save clears the picks.
    No "still here" toast: it covered the builder's close button, and the
    kept fields show it anyway.
  - F3: error toasts stay until dismissed; warnings last 6 s and the rest
    3 s. Every toast has a dismiss X. Errors use role=alert, the rest
    role=status. "(os error N)" text becomes a plain sentence for codes
    2/3/5/32/33/39/112 and network failures (ui::plain_error, unit
    tested).
  - F4/F5: Character Builder's text "x" is now a named ghost X ("Close
    Character Builder"). Keyboard Shortcuts gained the same X in its
    header. Wildcard Studio already had one.
- Dialogs pass (Ronan: "Dialogs pass"), critique 4 findings F6-F17,
  F30, F32, F34-F36, D1, D2:
  - Every form dialog has Cancel on the left and an indigo primary on the
    right (Create Snippet, Create Board, Edit Snippet, Create Folder).
  - Folder pickers show paths ("snippets / characters") with no emoji and
    one root label, "Top level (no folder)". Studio uses the same
    FolderOptions.
  - Labels have no trailing colons. All dialogs share one backdrop: 70%
    black, no blur (No-Glass). The tour is role=dialog, so Tab stays
    inside it.
  - #6b7280 is no longer used for text that has to be read (wildcard
    counts, character descriptions). Text on the selected (indigo) library
    row is white.
  - Wildcard Studio:
    - The title is "Wildcard Studio" with a one-line explainer.
    - The final prompt comes first. Its start/middle/end parts sit in a
      folded details element, and the placement select reads Start /
      Middle / End.
    - One shuffle icon at both levels. An unlocked lock has no fill.
    - The category list no longer scrolls inside the dialog.
    - Categories with the same name show their folder.
    - Name, Tags and Folder are in the pinned footer. An empty name shows
      an inline error and focuses the field instead of a toast.
    - Save is disabled while the prompt is empty.
    - New "Save and add to board".
    - Section boxes are gone; the category accordions are the only frames.
  - Character Builder:
    - One footer: Clear on the left; Copy and Export as ghost buttons; Add
      to Board; then Save as the one primary. Save reads "Save character",
      or "Save changes" when a saved character is selected. Add and Update
      were the same upsert under two names, so update() is gone.
    - The per-slot "Update" buttons are removed (picked images are written
      on Save), and update_images() went with them.
    - Image slots are dashed drop areas. The detector still calls them
      nested cards; that is accepted, because they are deliberate frames.
- Critique 5 (e00ecc8, 2026-12-05): 21/40. The trend is 17 → 23 → 26 → 23
  → 21, but the runs are not like-for-like: each review went wider
  (keyboard use of the board, the context menu, toast copy, the tour).
  Critique 4's P1s were not raised again. Detector: 0 findings on the main
  view, Studio and Shortcuts; Builder has 1 (the image slots, accepted);
  Create Board has 1 advisory (placeholder at 3.9:1).
  - New P1s: board cards can't be used from the keyboard (F1); the order
    cards compile in is invisible (F2); "Edit in Wildcard Studio" toasts
    "not in the Rust app yet" (board.rs:1024), and the fallback at
    board.rs:44 shows internal ids (F3); the context menu has no roles or
    keys (F11). F4 (Send to ComfyUI) is Ronan's removal ruling, not acted on.
  - The snapshot is in .impeccable/critique/ (not committed).
- Ronan: "Fix all" (2026-12-05). Done: f10e81b (keyboard board, order
  badges, menus), 14fd794 (consistency sweep, View menu), d9b23a4
  (dialogs), 0ba142e (undo stack, card sizing, dock, cue, toasts).
  fb43dae finished the last batch (F10, F18, F20, F21, F26, F27, F34,
  F40, F43, Builder labels). Every critique 5 finding is addressed except
  F4 (Send to ComfyUI, out by ruling). "From image" metadata reads A1111
  PNG parameters only; ComfyUI PNGs carry a workflow JSON instead.
- Critique 6 (4b93a44, 2026-12-05): 29/40, the best score so far. The
  detector found 0 issues in 5 of 7 states; the other two have one minor
  finding each. New P1: F1, the card colour picker reuses the near-white
  background presets, which make white card text unreadable. P2s include
  the toolbar wrapping at 1366, the cue arrow's axis, no fit-to-view, the
  snippet draft lost on Escape, focus not returned after dialogs, 49 tab
  stops before the first card, and Inter not bundled.
- Ronan: "fix all" (critique 6, 2026-12-05). Done in f511f85 (card color
  presets, ComfyUI sampler/scheduler names, metadata panel), 90147e8
  (toolbar one row below 1500px, cue axis, Fit cards to view, toasts
  bottom centre, empty-board disables, page title), 504c7bd (focus back
  to the opener, New snippet draft kept, Character Builder library by
  keyboard, folder delete counts) and 5514050 (library tree with one tab
  stop, F6 regions, Studio layout and result, anchored tour, grouped
  shortcuts, sentence case).
  - Sampler and Scheduler hold ComfyUI KSampler names. Saved A1111 values
    ("DPM++ 2M Karras", "Euler a") map to the ComfyUI name; the old
    scheduler list also held LR schedulers (SGDR etc.) no sampler offers.
  - Fit cards to view moves unlocked cards just inside the visible board
    in one save, so one Ctrl+Z undoes it; it can stack cards that were
    side by side off screen.
  - Notyf CSS loads after style.css, so toast overrides need body-level
    specificity. document::Title did not replace Dioxus's "Dioxus app"
    title; an eval sets document.title.
  - F15: Ronan approved bundling Inter. Inter 4.1 InterVariable.woff2
    (rsms/inter release, SIL OFL 1.1, licence in
    rust/app/assets/Inter.LICENSE.txt) is compiled in and served as a
    data-URL @font-face. Inter is wider than Segoe UI, so the toolbar
    drops its long labels below 1600px instead of 1500px.
  - Open: F17 (two "Art Style" categories from folders "Art Style" and
    "art_style") already shows each one's folder; merging is a data call.
- Critique 7 (aaf84f7, 2026-12-05): 28/40, against 29 last time.
  Critique 6's findings did not come back. The drop comes from a deeper
  pass into areas earlier runs had not covered.
  - Detector: 0 findings in 7 of 8 states. The tour has two: the Skip
    button is 3.1:1 (it still uses --text-muted), and the description
    has a straggler.
  - P1s:
    - F1: the color wheel and its pick maths disagree. The gradient
      starts red at the top but the maths starts at the right, and the
      maths ignores the white and black overlays.
    - F2: the snippet "…" button renders blank, because the global
      `button` padding squeezes its icon to 0px.
    - F3: Keyboard shortcuts overflows a 768px-tall window.
  - P2s include:
    - The toolbar is icon-only below 1600px, now that Inter is wider.
    - Studio doesn't show each wildcard's pick.
    - Skipping the tour says "completed".
    - Sort is not a real menu.
    - Toasts are not announced by screen readers.
    - Metadata Clear has no undo.
  - The snapshot is in .impeccable/critique/ (not committed).
  - Ronan said "Fix all". Every finding (F1-F37, D1) was fixed in five
    commits:
    - f9e6d1d: P1s. F1: the wheel pick and its pointer now use one
      mapping (core/src/color.rs, tested). F2: the row "…" icon is
      visible. F3: Keyboard shortcuts scrolls inside a 768px window. F37:
      Skip tour in Text Fog. D1: the tour text wraps evenly.
    - 7b0b0a7: the toolbar and dock. F4: short labels below 1600px
      ("Characters", "Wildcards"). F5: separators have room. F11:
      "Remove from board" is a danger item. F18: View reports
      aria-expanded. F19/F20: Sort is a real menu (menuitemradio,
      keyboard) offering only Name A-Z / Z-A, which is all Electron
      ever applied. F26: the out-of-view cue moved into the dock row.
      F27, F29: clear-search offset, board chevron on focus. F28: tree
      stub. F30: "Back up..." / "Restore backup...". F31: Expand is
      labelled. F32: Card colors in View too. F35: loose snippets under
      "Not in a folder". F36: long folder names truncate before the
      hover buttons. This commit's message mislabels some numbers (it
      calls Sort F11 and the card menu F18); this list is right.
    - a5e5282: Studio, the tour and toasts. F6: duplicate categories
      named by folder in the randomize label. F7: each row shows its
      pick. F8: toasts go top right while Studio or Builder is open. F9:
      a tinted result panel, not a side stripe. F10: chevron disclosure.
      F15: only Finish toasts "completed"; a backdrop click no longer
      ends the tour. F16: step 4 split into two (five steps now). F17:
      the toast stack is a standing live region, and keyboard card moves
      that change prompt order are read out (#srAnnounce).
    - 250c4a3: metadata, dialogs, the picker. F12: Clear asks first.
      F13: subtitle; Paste names its source in its tooltip. F14: quiet
      text-row footer. F21-F23: dialog title gap, steady focus fill,
      the disabled reason shown beside Create. F24: Builder buttons stay
      right; Save changes is off with no edits. F25: empty-preview hint
      style. F33: the colour in use is ringed and aria-pressed. F34:
      partial hex shows an error and Apply waits.
  - Seen once and not reproduced: the app exited during a fast scripted
    run (close Studio, Ctrl+Shift+T, three ArrowRights inside ~2s). A
    replay of the same sequence with logging showed no panic.
  - Not re-scored. A critique 8 would measure these.
- Card snap (puzzle-piece joins, visual only) merged into redesign as
  5117a4e by its side session, with Ronan's OK given there. Not pushed.
- Critique 8 (5117a4e, 2026-12-05): 27/40. Detector: source 0; live 2
  low-contrast (tour Previous 3.9:1, picker Cancel 3.9:1).
  - P0 root cause: the card-snap merge resolved an end-of-file style.css
    conflict and lost the `}` closing `@media (prefers-reduced-motion:
    reduce)` at style.css:7822 (1107 `{` vs 1106 `}`). Every rule after
    it, most of critique 7's CSS, applies only under reduced motion. The
    critique 7 checks passed because they ran before the merge.
  - P1s: cue pills over the prompt (F2), Expand label spill (F3), a
    toast per Studio roll (F4), picker affordances inverted (F5), search
    hits hidden in folders (F6), drag clamp uses the visible width so
    cards jump and snapping is unreachable at <=1400 (F7).
  - 40 findings: 1 P0, 6 P1, 15 P2, 18 P3. Snapshot in .impeccable/critique/.
  - Nothing fixed yet.
  - Ronan's ruling on F8 (2026-12-05): "snap together cards are what make
    the prompt". Joining is the prompt model, not decoration; the
    visual-only link is to become how cards compose the prompt.
    Rules he picked: a joined chain is one phrase (space-joined, no comma)
    and drags as one; loose cards stay separate phrases.
  - Ronan: fix all 39 remaining findings and push to main. GitHub
    cleanup he chose: close PR #8 (Electron lint, obsolete) and delete
    fix/lint-errors; delete merged rust-port and the card-snap branch;
    merge cleanup/code-review into main, then delete it.
  - F1 fixed in f9523bc (closing brace, plus app/tests/stylesheet.rs, which
    fails on unbalanced braces).
  - The other 39 are fixed in 91797c5 (A: snap is the prompt, drag by
    delta with no visible-width clamp, chain moves as one, Ctrl+Y redo,
    Clear keeps locked cards, ~344px cards, stronger snap ghost, tour
    step 2 on the card), da249f9 (B: Studio, sidebar search, sort toggle,
    toolbar short labels, dock More menu, Copy labels, orphan divider)
    and 532eeef (C: picker Lightness slider, metadata Clear/Copy disabled
    when empty, menu focus follows hover, "…").
  - F23 is partly done: rows are grouped from each row's first card, so
    the order no longer depends on which pair is compared, and the tour
    explains rows. No row band is drawn while dragging.
  - F12, F13, F16-F20 were F1 symptoms; checked live after the fix.
  - Not re-scored.
  - Pushed: main fast-forwarded 45812c5..22bc4cf (includes the
    cleanup/code-review merge 92c6f23).
  - GitHub cleanup done: PR #8 closed with a comment (Electron lint is
    obsolete); remote and local fix/lint-errors, rust-port and
    cleanup/code-review deleted; claude/card-snap-867190 deleted (never
    pushed); both worktrees removed. Remote now has main and redesign
    only. Tags and releases kept. The empty card-snap-867190 folder
    under .claude/worktrees stayed locked (its idle session's cwd).
- 2026-12-05: Ronan said push all changes to main. main fast-forwarded
  719410c..f9523bc: the Rust 2.0 port with the redesign and card snap on
  top. PR #9 shows merged by that push. No release published; the
  installer in dist-rust predates all this, rebuild before releasing.

## 2.0.0 (2026-12-04): decisions

Ronan, asked before any change ("Go to 2.0.0"):
- Remove all Electron code, after tagging the last commit that has it
  (`v1-electron-final`, rust-port bc8a0f7: Electron app plus every
  compare script). The compare scripts go too; they need Electron.
- Reach main through a PR from rust-port that Ronan reviews and merges.
- Build the 2.0.0 installer and latest.yml only; Ronan publishes the
  GitHub release himself (a published release with latest.yml makes every
  1.x install offer the update).

Done:
- Removed main.js, preload.js, electron/, src/ (its style.css,
  image-viewer.html and logos moved to rust/app/assets/, which the app
  compiles in and the installer takes its icon from), eslint config, the
  compare/smoke/release/html-to-rsx scripts, and every npm dependency but
  electron-builder and prettier. `npm run build` builds the installer,
  `npm test` runs cargo test.
- Removed `.github/workflows/release.yml` (electron-builder on three
  OSes on any pushed `v*` tag) and the Electron-only docs (API_REFERENCE,
  ARCHITECTURE, AUTO_UPDATER, DEVELOPMENT, SECURITY: they describe main.js,
  preload.js and IPC). Found the hard way: pushing tag
  `v1-electron-final` matched `v*` and ran it; electron-builder created
  an unpublished draft release "1.5.2" (Electron 1.5.2 for Windows, macOS
  and Linux, no git tag v1.5.2). Users never see a draft; Ronan said
  delete it, and it was deleted 2026-12-04. No workflow runs on tags now.
- electron-builder still asks for an Electron version with
  --prepackaged; build-rust-installer.js passes `electronVersion` (nothing
  of Electron is packaged).
- Version 2.0.0 (rust/Cargo.toml, package.json); README (build from
  source with cargo, Windows only) and CHANGELOG 2.0.0.
- Checked: 81 Rust tests, clippy clean; installer 3,745,260 bytes, sha512
  equals latest.yml's, payload exe byte-identical to
  target/release/promptwaffle.exe, seed folders identical to the repo's.

## Electron bugs the Rust app does not copy

- **Menus ran off the window (critique F9).** Every menu opened at the click
  point with nothing to stop it at the edge, so on low snippets Duplicate and
  Delete were off-screen. Menus are now pulled back inside the window, 4px from
  the edge (`menus.rs` CLAMP). Near the edge a menu shrinks to the space that is
  left, so it is measured at the left edge before it is placed.
- **The sidebar scrolled away and left an empty strip (F5).**
  - `.main-content` was fixed at 100vh while its content ran past one screen.
  - It now uses `min-height`, and the sidebar is `position: sticky`.
- **The Wildcard Studio buttons sat on top of its content (F10).**
  - A `1fr` grid row was squeezed to fit `max-height`, and its columns spilled
    over the Clear All, Cancel and Save buttons.
  - The rows now size to their content, and the studio scrolls.
- **Escape did nothing outside the tour (F11).** It now closes the open menu,
  or Wildcard Studio if no menu is open. A header × is post-2.0 design work.

Found by compare-actions.js; Electron keeps shipping them until 2.0.0.

- Tutorial reset (Ctrl+Shift+T) does not survive a restart: app-state.json
  still says shown, and Electron restores that. Its Skip button is in the
  page while the tour is hidden, so a click there toasts "Tutorial
  completed!" with no tour open. Rust does neither (compare-m7b).
- A snippet created this session keeps a `snippets/` prefix on its in-memory
  path. Until a restart: Edit writes a new copy under
  `snippets/snippets/<folder>/` and leaves the original; Delete removes
  nothing but toasts "Snippet deleted successfully". Likely the source of
  the `snippets/snippets/characters/Remi` file below.
- Edit does not redraw the snippet's sidebar text until a restart.
- Its tutorial can finish on a timer mid-session and toast "Tutorial
  completed!"; compare-actions ignores that toast (tutorial not ported yet).
- Duplicate only toasts "coming soon"; Rust duplicates.
- Folder delete calls `deleteFolderRecursive`, which does not exist; Rust
  deletes the folder (never the snippets root).
- "Create new folder" inside the snippet modal opens the sidebar's row, not
  the modal's own; Rust opens the modal's.
- After a folder toggle, feather leaves both chevron classes on the icon.
- Search lowercases tags and text but not the term, so a capital in the
  search never matched; Rust ignores case both sides.
- A search that hides an open folder makes Electron forget it was open
  (it reads open folders from the page, which has none at that moment).
- Sidebar state (open folders, search, sort) is saved only as a side effect
  of a board autosave, so it was often lost; Rust saves it on change. A
  saved search is put back in the box but not applied until the next
  redraw; Rust applies it and shows the clear button.
- Toggle-all changes its title but its icon never flips; Rust flips both.
- Folder drag-and-drop always fails ("Error moving folder"): the rename
  IPC only accepts paths with a file extension. Rust moves folders.
- A drop on the Trash button runs the delete twice (button, then its
  parent) and toasts twice; compare-actions drops on the parent.
- Board onto Trash deletes under `boards/` and misses the file.
- Startup deletes every card whose snippet is not found, and saves. A
  `snippets/`-prefixed card path never matches (keys are relative to
  snippets/ and the migration only tries "ends with /<path>"), so Electron's
  own default board loses its three cards on first start. Rust keeps such
  cards in the board and only skips drawing them (`Boards::orphans`).
- `restoreUIState` is never called, so the saved board background colour
  and the expanded compiled prompt are saved but never put back at
  startup. Rust restores both; compare-board sets them to "nothing to
  restore" so the two renders compare like for like.
- The colour picker binds its Apply callback on first open only. Opened
  first from the card menu (no callback), Apply does nothing for the rest
  of the session; opened first for a card, a later board background Apply
  would call the card callback. Rust applies to what the picker was
  opened for.
- The card colours toggle is not saved until some later board save.
  Rust saves it at once.
- Export to Markdown always fails: the writeFile guard strips the drive
  colon and refuses .md outside exports/. Rust writes where the save dialog
  says and copies the text.
- createSnippet keeps the new snippet at "snippets/<folder>/<file>" in the
  tree and in the card it adds, so that card is dropped as an orphan at
  the next refresh ("Cleaned up 1 orphaned card") and after a restart.
  Rust uses the real path and keeps the card. compare-m2c removes the card
  right after checking it, and masks the tree path.
- The compiled colours toggle is never saved; Rust saves it.
- New board: app-state.json is only written by a later save; Rust saves
  at once. The modal's folder button opens the sidebar's inline row (kept,
  harmless).
- Split keeps the new snippet at "snippets/Cut Snippets/..." in memory
  and in the new card (an orphan at the next refresh), writes the board
  file to `<data>/<filePath>` (outside snippets/) and saves no app-state.
  Rust uses the real paths and saves. Its new card gets a random palette
  colour unlike the card's; Rust takes the first one (compare-m2c pins
  Math.random to 0 so Electron picks the same).
- Board Trash-drop removes `boards/<path>` (so the file stays and the board
  is back after a restart), saves nothing, and never refills #boardSelect
  (the deleted board stays listed). Rust deletes the file, saves, and
  drops it from the list; compare-m2c allows those two differences only.
- Toasts render their text as HTML: "Switched to board: Fixture & <Board>"
  shows "Fixture &". Rust shows the text; compare-m2c compares toasts
  without tags.
- Sidebar board hover shading is lost whenever the sidebar redraws under a
  still mouse; compare-m2c ignores the hover alpha.
- The board dropdown switches boards from its click handler and resets to
  "Select Board..." after 100 ms; Rust switches on change. (Not compared.)
- Reference images never show: `load-image` returns a Buffer, the
  renderer only accepts an Array, and its `file:///<relative path>`
  fallback fails, so every thumbnail turns into "Missing Image" without
  its Expand/Remove buttons, and no image can be removed from the UI.
  Rust shows them; compare-m3 compares the thumbnails' own markup only
  and calls Electron's removeReferenceImage directly.
- The reference images grid is rendered twice (overlapping
  renderBoardImages calls each clear, await, then append). Rust renders
  one; compare-m3 keeps Electron's first.
- The sidebar image hover preview never appears: Board.js is handed a
  no-op showImagePreview, and addImagePreviewToSidebar looks for
  `.board-element`, which nothing renders. Even if shown, it only knows
  the legacy imagePath/thumbnail fields, so new images would be "Image
  Not Found". Rust shows the preview with the pictures; compare-m3
  checks Rust's preview on its own.
- The Remove button toasts "Removed image: ..." twice (the button and
  removeReferenceImage both do). Rust toasts once.
- The image viewer always shows "Image not found" (same Buffer/Array
  mismatch as the thumbnails) and puts the file name in as HTML. Rust
  shows the picture and the name as text; compare-m3b checks each.
- The floating image viewer window never works: its inline script calls
  `require('electron')` with node integration off (and the page's CSP
  blocks inline scripts), so it stays on "Loading image...", and as a
  frameless window with dead buttons it cannot be closed from itself.
  It is also never opened from the UI: the live thumbnail's
  .controls-overlay covers the whole thumbnail and the click handler
  ignores clicks inside it. Rust opens it on a thumbnail click and it
  works; compare-m3c checks Rust's window on its own.
- Watching an empty folder shows nothing until a board switch (the first
  check only draws when the newest picture changes, and "none" is the
  starting value); Rust shows the "NO IMAGES" box at once.
- When the last picture leaves the folder the thumbnail's insides become
  "LIVE NO IMAGES" but it keeps its class, so the next picture only
  changes its title and the box stays "NO IMAGES" until a board switch.
  A click on the thumbnail also keeps the first picture it was drawn
  with. Rust redraws from the newest picture each time.
- startLivePreview looks for `.folder-monitor-description`, which does not
  exist, so the text under Monitor never changes. Kept (harmless).
- Metadata panel: the lock and collapse buttons never change their icon
  (updateLockButton and togglePanel look for the `<i>` that feather has
  already replaced with an `<svg>`; the collapsed rotation in style.css
  targets the same missing `<i>`). Rust shows lock/unlock and
  chevron-right/left; compare-m3d masks the two icons and checks Rust's.
- The late "Tutorial completed!" toast (from Skip Tutorial) sits over the
  metadata panel's lock button and swallows clicks for its lifetime.
  compare-m3d removes Electron's toasts before each click.
- Wildcard Studio (M4) never sees the `wildcards/` or `profiles/` folder:
  `exists()` runs the path through validateAndSanitizePath with the file
  extension allow-list, and a folder has no extension, so it is false.
  Results: the profile list is always empty (Create Profile writes the
  file and still shows nothing), and every time the studio opens
  createDefaultWildcardStructure rewrites `character/gender.txt`, `age.txt`,
  `hair_color.txt`, `hair_style.txt`, `eye_color.txt`, `clothing/style.txt`,
  `type.txt`, `scene/setting.txt`, `lighting.txt`, `art_style/style.txt`
  and `quality.txt` with its built-in lists, losing the user's edits
  (checked: a custom age.txt came back as "young/adult/elderly"). Rust
  creates the defaults only when `wildcards/` is missing and loads the
  profiles.
- Reopening Wildcard Studio resets the profile select and each list's
  section select on screen but keeps the old profile and sections in
  use, so the prompt follows choices the screen no longer shows. Rust
  clears them on open. (Not reachable in Electron today for the profile,
  which never loads.)
- The new/removed category toast says "categoryies" for more than one.
  Rust says "categories"; compare-m4 adds and removes one of each.
- Profiles load once per session; Rust reloads them on each open.
- "Edit with PromptKit" (both snippet menus) calls
  `promptKitUI.loadFromSnippet`, which does not exist, so it only toasts
  "Error opening PromptKit". Rust opens the studio.
- Character Builder keeps every character at "snippets/characters/<file>"
  (createSnippet's prefix bug): Add to Board makes a card with that path,
  an orphan at the next refresh; a saved character is drawn first in the
  sidebar, and updating one already listed adds a second entry until a
  restart. Rust uses the real path. compare-m5 strips the prefix, drops
  Electron's stale entry and sorts the characters folder.
- Add to Board for a character not yet saved fails with Electron's IPC
  error ("Error invoking remote method 'fs-readFile': Error: Invalid file
  path") and copies the prompt instead; Rust says "Save the character
  before adding it to the board".
- Update Character after a refusal (duplicate name) still toasts
  "updated successfully"; Rust stops at the refusal.
- The library writes names into innerHTML, so markup in a name renders;
  Rust shows the text.
- The library's placeholder user icon is never drawn (no feather.replace
  after the library is built); Rust draws it. compare-m5 ignores the
  placeholder's contents.
- The library is read once at startup, so characters written elsewhere
  (sidebar edit or delete) stay stale in it; Rust re-reads on open.
- Duplicate copies a character's images through the text file read/write,
  so every copy is damaged (compare-m5b checks: 2 of 2). Rust copies bytes.
- A duplicate never reaches the sidebar until a restart (Electron refreshes
  the character in the editor instead); deleting a character that was
  updated this session leaves its old sidebar entry. Rust's sidebar is the
  disk. compare-m5b compares only entries whose file exists.
- Images picked for one character stay pending when another is selected
  (only Clear drops them), so the next save writes them into the other
  character. Rust drops them on open, select and Clear.
- Selecting a character without image N after one with it leaves "Change
  Image N" and Remove showing over the placeholder; Rust shows "Choose".
  compare-m5b resets Electron's two controls before each snapshot.
- After a close, the next header drag jumps by the previous drag's offset
  (closeModal resets the transform, not the stored offset). Rust starts
  each drag from where the box is.
- Duplicate names its file from the raw character name; characters a
  Windows file name cannot hold make the write fail. Rust replaces them
  with "_".
- The board's Active Character panel never shows: app.js imports
  CharacterDisplay but nothing calls updateCharacterDisplayForBoard or
  showCharacterImages. Had it run, its thumbs would be broken too
  (`img.src` is set to the raw Buffer `load-image` returns). Rust shows
  the panel with working thumbs; compare-m5c sets the panel aside when
  comparing the board and checks Electron's is still hidden.
- Its full-size viewer's close button would show no "x": the global
  `button` padding (8px 16px) leaves the 24px icon 0px wide in the 32px
  button. Rust sets `padding: 0px` on it; compare-m5c checks the icon has
  a width.
- Cancelling Export Data's save dialog toasts "Export failed: Unknown
  error". Rust says nothing.
- The export manifest's `folders` lists all four folders whether they
  exist or not (an async filter callback, so every entry passes). Rust
  lists the ones it wrote.
- Verify Backup counts the `snippets/characters/images/` and
  `snippets/boards/images/` folder entries as images (one too many each).
  Rust counts files.
- Import extracts `export_manifest.json` into the data folder, and any
  other entry wherever it points. Rust writes only the four folders.
- Check for Updates toasts "You are running the latest version!" whatever
  the updater then finds (its result has no isOutdated), so a newer
  release gets that toast and the Update Available box. A failing check
  toasts twice ("Update error: ..." from the updater's event and "Update
  check failed: ..." from the button). Rust shows one message per outcome.
- The startup check toasts "You are running the latest version!" at every
  launch once a release has latest.yml (the update-not-available event
  toasts whoever asked). Rust's startup check shows only an available
  update.
- The update boxes are built with innerHTML and feather.replace is never
  called on them, so their icons stay empty; their close buttons use
  inline onclick, which the page's CSP (no 'unsafe-inline') blocks. Rust
  draws the icons and its close buttons work.
- Update Available stays open under the download box, and the download box
  stays open under Update Ready. Rust shows one box at a time.

## Deferred to M2 (boards)

- Done in M2c1: createSnippet's card at 100,100. compare-actions still
  masks board counts and skips board files, since Electron loses that card
  at its restarts (see above); compare-m2c covers it.

## Electron behaviour kept for parity (fix later, on purpose)

- A click on a card's resize handle with no move still applies the
  220x140 minimum and saves (stopResize reads the size back).
- The compiled colours button reads "Toggle Colors" until first clicked,
  whatever the setting; then "Hide Colors"/"Toggle Colors".
- The picker's pointer sits on the rim for any colour with saturation of
  1% or more (saturation 0..100 times the radius, clamped).
- Startup board: Electron shows the first board in app-state.json and ignores
  `uiState.currentBoardId`, so the last-open board is never restored. (M2)
- Board items never cut their last tree line: the "last line" query in
  Board.js matches the connector element. (cosmetic)
- Sidebar tags were HTML-escaped and then set as text, so `&` showed as
  `&amp;`. The Rust app shows raw tags; no difference on current data.
- Root sort compares names by code unit (uppercase before lowercase), not
  locale order: "Start Here" sorts before "boards".

## Data seen in the wild

- `snippets/snippets/characters/Remi_*.json`: a character saved one folder too
  deep by an older build. Shown where it is, as Electron does.

## Code review (2026-12-05, branch cleanup/code-review off redesign 6f23683)

Ronan asked for a pass over the program for major issues, cleanup,
organisation and optimisation. Result: no major defect in the Rust code.
Tests pass, default clippy is clean after this pass, data files are written
through a temp file, images are cached, the live folder is polled every 3 s.

Changed:
- Cargo `license` was MIT; README and package.json say AGPL-3.0. Now AGPL-3.0.
- `Icon` borrowed its path data from the static table instead of copying a
  String for every icon drawn.
- Two clippy `map_or(true, ..)` warnings; main.rs's stale "M1" module doc.
- `.claude/worktrees/` ignored.

Tried and dropped: `[profile.release]` with lto, codegen-units = 1, strip.
The exe went 12.84 MB (older build) to 12.63 MB for a 2 min build: no proven
gain, so it is not kept.

Left for Ronan (not done, each touches files the redesign session is editing
or is his call):
- No LICENSE file exists (never committed); README links to it.
- style.css: 98 of its 402 class names appear nowhere in the Rust sources
  (1.x leftovers). Remove once redesign settles.
- board.rs is 1700 lines; the colour picker (~280 lines) and the compiled
  prompt bar could be their own modules.
- `cargo fmt --check` reports 60 diffs; one formatting commit after redesign
  merges, added to .git-blame-ignore-revs.
- The image data-URL cache (app/src/images.rs CACHE) never evicts, and image
  files are read on the UI thread.
- Branch fix/lint-errors is Electron-era and can be deleted.

## Run from source with .bat files (2026-12-05)

Ronan: no exe installer for now; a .bat to launch and one to update, until
the program is ironed out. Added at the repo root:
- `launch.bat`: builds the release exe if it is missing, then starts it.
- `update.bat`: `git pull --ff-only`, then `cargo build --release`.
Both need Rust and git installed. Run for real: update.bat built in 56 s and
launch.bat opened the PromptWaffle window from rust	arget
elease.
The installer script (`npm run build`) is kept but not the way to run it
for now. The in-app update check still reads GitHub Releases; no 2.0 release
is published, so it stays silent.

## Resize kept a snapped pair apart (2026-12-05)

Ronan: resizing a card that has another snapped to its right end
disconnected them. Cause: the resize moved the card's right edge and left
the snapped card where it was, so the pair was no longer flush and the link
was pruned. Fix (app/src/board.rs GestureLayer): the snapped chain rides the
width change during the resize and on release. Checked in the app on a
throwaway data folder: two snapped cards, the left one widened, the joint
stayed and boards.json kept `linkedTo` with the right card flush.

## Joint lock: snapped cards that move as one (2026-12-05)

Ronan asked for a lock button where two cards join, so the locked cards
stick together and can be dragged around as a group, however many are
locked to each other.
- The joint tab is now a button (lock / unlock icon). It sets `linkLocked`
  on the right-hand card, beside `linkedTo`.
- Drag or arrow-nudge a card: `pw_core::board::drag_group` walks back
  across locked joints to the first card of the run, then takes everything
  snapped on after it. An unlocked joint behaves as before (pulling the
  right card away detaches it; the left card carries the chain).
- A card held by a locked joint does not snap elsewhere on drop.
- The group stops at the board's left and top edges together.
- A position-locked card is never dragged along. `linkLocked` goes when
  the link is pruned.
Checked in the app on a throwaway folder: lock clicked, right card dragged,
both moved; boards.json has linkLocked and the pair flush.

## Generate panel: queue the board's prompt in ComfyUI (2026-12-05)

Ronan wants PromptWaffle to work on top of ComfyUI: an image generation
area, later a Workflow tab showing ComfyUI's editor. He chose to build the
Generate panel first. Step 1, done:

- Toolbar button "Generate" opens a panel beside the board
  (app/src/generate.rs; rules in core/src/comfy.rs, tests core/tests/comfy.rs).
- Workflow: "Use ComfyUI's last run" reads `/history?max_items=1`, which
  holds the last queued workflow in API format, so nothing is exported by
  hand. Kept in comfyui/workflow.json; settings in comfyui/generate.json.
- "Prompt goes to": every string input named like a prompt; the default is
  found by walking back from a sampler's `positive` input.
- Generate: POST /prompt, poll /history/<id> each second, fetch pictures
  from /view into the panel. Cancel deletes from the queue and interrupts.
  Click a picture for the viewer; the copy button gives back its prompt.

Found on Ronan's own 59-node workflow, each now handled:
- The history hands list-valued widget inputs back bare; the server then
  reads them as broken links. They are sent as {"__value__": [...]}, as
  the editor sends them.
- A seed over 32 bits put one node (PW_Grain, max 4294967295) out of range.
  ComfyUI answered 200 and silently ran without the outputs that depend on
  it. Seeds are now below 2^32, and a 200 with node_errors is taken off
  the queue and reported.
- Impact's wildcard node runs on `populated_text`, which the editor fills
  from `wildcard_text`. Both get the prompt.

Real run: test board prompt -> his workflow -> a picture back in 11 s.
Not done: step progress (needs the websocket), a Workflow tab, picking a
workflow file, wildcard expansion inside the sent prompt. Ronan raised
making our own ComfyUI prompt node; not needed so far.


## 2026-12-05 Workflow view: ComfyUI's editor inside the window

Ronan: "now build the workflow tab".

- A Prompts / Workflow switch at the start of the toolbar (`ViewSwitch`,
  `Ui::workflow_view`). In Workflow, everything in `.board-layout` but the
  editor and the Generate panel is hidden, so Generate works in both views.
- The editor is a second native webview (`WorkflowFrame`, wry
  `build_as_child`) laid over the `#workflowHost` element; the page reports
  that element's rectangle each frame it changes and the webview follows.
  Opened on first showing, hidden (not closed) on Prompts, so the editor
  keeps its state. Reload loads the address again; a changed address in
  the Generate panel is loaded on the next showing.
- Why not an iframe (tried first, came up black): ComfyUI's
  `origin_only_middleware` (server.py) answers 403 to any request with
  `Sec-Fetch-Site: cross-site`, and a frame inside `http://dioxus.index.html`
  is one. Read over the WebView2 debugging port: `RESP 403
  http://127.0.0.1:8188/`. A test page on another port loaded in the same
  frame. Only `--enable-cors-header` on ComfyUI would lift it, which also
  drops its protection, so that was not asked of the user.
- The webview uses the profile folder Dioxus gives its own
  (%LOCALAPPDATA%\<exe name>), one browser process for both. It is a
  different browser profile from Chrome: the editor opens on its default
  graph the first time, and a workflow is opened there once.

Real run: Workflow shows ComfyUI's editor with its graph; opening Generate
narrows it; Prompts hides it; Workflow again shows it as it was left.

Known, not done: the switch makes the toolbar wrap to two rows below about
1700 px; a dropdown that opens over the editor area would sit behind it
(none does today).
- 2026-12-05: Workflow view (21ffbea) pushed to main on Ronan's word; main = redesign.

## 2026-12-05 PromptWaffle Prompt: our own ComfyUI node, live

Ronan: "our own prompt node that shows the color sections of the prompts
in the prompt node as we change it in our program"; for Nodes 2.0; named
like the tool; clear install steps in the repo.

- The pack is `comfyui-node/promptwaffle` (node class `PromptWafflePrompt`,
  shown as "PromptWaffle Prompt", category PromptWaffle). One hidden
  `text` widget (what runs and what a saved workflow keeps), one STRING
  output, and a DOM widget that draws the sections in the cards' colours.
- Live: the app posts `comfy::feed` ({text, sections:[{text,color,joined}]})
  to the pack's `POST /promptwaffle/prompt` whenever the compiled prompt
  changes and each time the Workflow view opens (`use_prompt_feed`, one
  sender thread, newest only, silent on failure). The pack passes it on
  with ComfyUI's `send_sync`; the page script redraws every such node and
  sets its text. `GET /promptwaffle/prompt` gives a newly opened editor
  the last one. So it works in the Workflow view and in a browser alike.
- Generate's default target is this node when the workflow has one.
- Install: `install-comfyui-node.bat` (asks for the ComfyUI folder, copies
  the pack, remembers the folder in the ignored comfyui-node/installed-to.txt);
  update.bat repeats the copy. README has the steps. Installed on Ronan's
  ComfyUI at F:\Stability Matrix\Packages\ComfyUI on his word; it loads at
  his next ComfyUI restart.

Real run, on a second ComfyUI started on port 8199 with only this pack and
Nodes 2.0 on (his own left running): the node showed the test board's two
coloured sections; adding a third card from the sidebar while in the
Workflow view redrew it at once, and the node's text followed.
(The pack sits in comfyui-node/, not comfyui/: .gitignore ignores any folder named comfyui, and the first commit went out without the pack.)
- 2026-12-05: PromptWaffle Prompt node (ee51dca, c68abae) pushed to main on Ronan's word; main = redesign.

2026-12-05, after Ronan said "i dont see the node connected": the saved
workflow did hold the links; what was missing was the feed. His running
exe predated it, and once rebuilt the open board was empty. Two faults
found on the way and fixed:
- The feed was sent only on a change, so a ComfyUI started later (or a
  test instance writing over it) left the node stale. It is now repeated
  every 5 s; the node script ignores a repeat that changes nothing.
- update.bat's `call install-comfyui-node.bat` failed on this machine
  (NoDefaultCurrentDirectoryInExePath=1: cmd does not look in the current
  folder). It now calls it by full path.
- 2026-12-05: feed repeat and update.bat fix pushed to main on Ronan's word; main = redesign.

## 2026-12-05 Sidebar redesign (Ronan approved the mockup, then the screenshots)

Standing rule from today: anything he can see is shown (mockup, then a
screenshot of the real thing) before it is committed.

- Top row: search, "+" (new snippet, still #newSnippetBtn for the tour),
  "⋯" (New folder, Sort, Open/Close all; it reuses `Ui::sort_menu_open`).
  The Folder / Snippet / A–Z / Open all row is gone. Trash still shows
  there only while something deletable is dragged.
- Tag chips under the search: the six most-used tags, "+N" for the rest.
  A chip puts the tag in the search (a second click clears it), so there
  is no second filter state.
- Boards have their own list above the tree (every board, whatever folder
  its file is in). The tree is snippets only; a folder holding boards and
  no snippet is not drawn, an empty folder still is. The folder action
  "New board in folder" went with that.
- Rows are one line. A snippet on the open board is dimmed with a check
  and a dot in its card's colour. Full text and tags are in the tooltip.

Not as the mockup, on purpose: hover does not expand the row (the list
would shift under the pointer); only on-board snippets have a colour dot
(a snippet has no colour until it is a card).

Real run on the throwaway data: resting view, the menu, a chip filter,
hover. Not tried: keyboard through the Boards list, drag and drop, a
large library.

## 2026-12-05 Four obvious improvements (Ronan approved the screenshots)

- Toolbar fits one row at 1400 px: below 1900 the long labels shorten;
  below 1550 New board, Clear, Image, Watch and View are icon only, the
  sidebar is 280 px and the gaps tighten. In the Workflow view the tools
  that act on the board's cards (`.board-only`) are hidden; the board
  picker, Characters, Wildcards and Generate stay.
- In the Workflow view the library folds to a 44 px rail (`.sidebar.rail`,
  `#libraryRailBtn`); folded again at each start.
- Folder names are the size of the rows they hold.
- A card with more text than fits fades at its foot (mask on
  `.card-content`) instead of slicing a line.

Seen at 1400 px only. Not tried: wide windows, under about 1300 px, the
Generate panel open at the same time.

## Sub-tools pass: Character Builder and Wildcard Studio (2026-12-05)

Ronan: "Go ahead and make changes and push" (to `redesign`).

- Character Builder: the ten fields are two columns (Name across both), so
  the editor does not scroll at 1400 x 1150. An image slot with no image is
  one small row holding its Choose button (`.character-image-section.empty`).
  A Cancel button (`#cancelCharacterBtn`) sits before the saving buttons;
  Copy and Export are on the footer's left.
- Both dialogs: a disabled button goes grey, not a faded purple.
- Wildcard Studio: "New" (`#profileCreatorToggle`) sits beside the profile
  dropdown; its form opens under it as before. The prompt box is 240 px
  tall at least. A rolled pick shows in the accent color on its row.
- Footers match: quiet actions left, then Cancel, Save and add to board,
  the primary.

Seen: the empty Builder, and the Studio after rolling Art Style. Not
tried: a saved character with images, the new-profile form open, narrow
windows.

### Follow-up, same day ("Continue")

Checked what the pass above had not tried, and fixed what showed:

- New-profile form opens under the dropdown; its two inputs were smaller
  than every other field in the dialog, now the same size.
- At 1000 x 800 the Builder's footer labels wrapped to two lines. Labels
  no longer wrap; under 1150 px Copy and Export are icons and the two image
  slots stack. The Studio was fine at that size.
- Builder fields: `autocomplete: off` (WebView2 dropped a list of past
  entries over the Gender field, and Esc closed that list, not the dialog).
- Card menu: Duplicate (`#duplicateCardItem`) adds a second card of the
  same snippet 24 px down and right. It takes the next palette color; the
  original's color, size and custom text are not copied.
- Bug found while trying Duplicate: a right-click on a card's header
  started a drag, so the card followed the pointer to the menu and the
  first click on a menu item only dropped it. The header's mousedown now
  starts a gesture for the left button only. Seen: right-click, move the
  pointer away, the card stays; Duplicate then works on the first click.

Not tried: a saved character with images; the resize handle has the same
unguarded mousedown (it sits away from the menu, left alone).

Pushed to `main` on Ronan's word (2026-12-05): 989f8c7..b7db6df (sidebar,
one-row toolbar, sub-tools pass, Duplicate and the right-click drag fix).

## Bug hunt, used as a person would (2026-12-05)

Ronan: "keep looking for bugs ... as if you're a human user". Walked the
test copy: new snippet, tags, search, tag chips, Character Builder save
and add to board. Found and fixed:

- **Toolbar blown several rows tall** when the board held a character
  with no reference pictures: the Active character panel sits in the
  toolbar since the one-row pass, and its "No reference images" note was
  squeezed into a tall thin column. The panel now shows only when there is
  a picture to show.
- A tag typed twice in two cases ("Lighting, lighting") was saved twice
  and gave two chips that lit together. `split_tags_create` keeps the
  first; the chips count tags by lower case.
- The toast after New snippet named the file ("snippet_1796524179243").
  Now "Snippet created and added to the board".
- Every new snippet's card landed at 100,100, exactly over the last one.
  `add_card` steps 24 px down and right until the corner is free.
- Escape did not clear the library search. Two causes: nothing handled
  it (now `close_top`'s last case, when nothing else is open), and
  WebView2's list of past entries swallowed the first Escape
  (`autocomplete: off` on the search box).

Seen and left: the search term is kept across restarts (by design,
`search_term` in the saved state), so the app can open with the library
filtered; a card with two rows of tags shows one faded line of text;
double-clicking card text selects a word and offers "Split into new
snippet" over the text; other text inputs (New snippet, Studio) still have
the autofill list and so may need Escape twice. Not tried: the Active
character panel with a real picture in the one-row toolbar, drag and drop
from the library, Generate.

### Bug hunt, second round ("Keep going")

Drag from the library, undo and redo, the board's right-click menu and
New board, on the test copy.

- **Two boards of one name shared one set of cards.** `sync_tree` matched
  a board file to a loaded board by name, so at start the second file's
  cards replaced the first board's in memory (and the next save would have
  written that). It matches by the file's id first, by name only when no
  loaded board has that id. Test: `two_boards_of_one_name_each_keep_their_cards`.
  The sidebar's rows and `open_board` had the same by-name lookup: both
  rows lit, showed one count and opened one board. Now by id first.
- New board refuses a name already taken (any case), under the name field.
- A new board opens when it is made; it used to stay on the old one.
- A card's tags keep to one line. Three tags wrapped to two rows and the
  text under them was pushed out of a card of the usual height.
- WebView2's list of past entries is off for every text box (one focusin
  listener in `KEYS`); it covered the New board error and took Escape.

Worked as expected: drag a snippet onto the board, Ctrl+Z, Ctrl+Y, the
board menu. Seen and left: New board still asks for a Folder though the
sidebar lists boards flat. Not tried: folders (new, rename, delete),
Edit snippet, Workflow view, Generate, a character with a picture.

## Save, sort, organize audit (2026-12-05)

Ronan: "Make sure how we save sort organize items is correct and
logical". Read `tree.rs` and `store.rs`, then did each thing in the test
copy.

Fixed:
- **"Sort A to Z" sorted snippets by file name**, and a snippet's file is
  `snippet_<ms>`, so the list was really oldest to newest: "zebra stripes"
  sat above "apple orchard". The order now goes by what the row shows, the
  snippet's text (`Entry::label`). Folders and boards still go by name.
- The Boards list ignored the sort direction; it now follows it.
- **A moved snippet's card lost its snippet at the next board save.** The
  store rewrote the card paths on disk, but the boards in memory kept the
  old path and wrote it back. `drop_into` now retargets the cards in
  memory too (snippet moves and folder moves). Seen: move, change the
  board, the saved path is the new one.
- **Rows jumped when a drag began.** The "move to root" drop zone opened
  at the top of the list and pushed every row down 56 px, out from under
  the pointer, so a drop on a folder landed on its neighbour. The zone is
  now under the list and says "Drop here to take out of its folder".
- New folder with a name already there said "Created folder" and made
  nothing. `create_folder` refuses it.
- Wildcard Studio's save kept a tag typed twice; it uses the same split
  as New snippet.

Checked and sound: files are written whole through `write_json`; a move
refuses to overwrite a file or folder of the same name; a folder cannot
go into itself; deletes ask first and say what goes with a folder.

Gaps, not built (each is a feature, for Ronan to pick): no rename for a
folder or a board; a snippet moves only by drag (no "Move to folder" in
its menu); deletes are permanent (no bin); New board still asks for a
Folder though boards are listed flat; only one sort (by name), no
newest-first.

## Organize: rename, Move to folder (2026-12-05)

Shown to Ronan first; committed on "Make fixes then push".

Ronan: "Make recommended changes" (the gaps from the audit above).

Built:
- Rename folder: a pencil in the folder's hover actions opens a small
  dialog. `Store::rename_folder` renames in place, refuses a taken name,
  and the cards under it follow, on disk and in memory. An open folder
  stays open.
- Rename board: a pencil on the board row on hover (in the count's
  place). The board keeps its file and id. A taken name is refused.
- Snippet menu: "Move to folder…" with the folder list. It makes the
  same move a drag does (`drop_into`).
- New board no longer asks for a Folder: boards are listed in one place.

Bugs this turned up, fixed:
- A board inside a renamed or moved folder was saved back to its old
  path, which made the old folder again with a second copy of the board
  (two "Default Board" rows). `retarget_cards` now also sets each board's
  `filePath` from the tree.
- **Starter snippets came back on every start.** `startup` made Start
  Here and any missing default snippet each time (Electron's behaviour,
  with a test that said so), so deleting, moving or renaming them was
  undone at the next launch. They are now made on the first start only
  (no `boards/Default Board.json` yet). Test:
  `a_deleted_or_renamed_starter_does_not_come_back`.

The two things seen and then fixed before the commit:
- A folder's four hover buttons were 32 px each (`.action-button`'s
  min-width) and the name gave up 148 px: "Start Here" read "Start H…".
  They are 24 px on a folder row and the name gives up 116 px.
- A folder that holds boards and no snippet is hidden in the sidebar but
  was offered in the folder pickers. `all_folders` leaves it out.

Not built: a bin for deletes, newest-first sort. Seen and left: the
folder pickers list folders in file order ("Starter" before
"characters"), not A to Z.

## Bug hunt round three: snippet menu, edit (2026-12-05)

Walked Edit / Duplicate / Delete snippet, the Workflow view and the Generate
panel in the test copy (snaptest folder). Generate itself was not pressed (it
would run on the real ComfyUI).

- **The right-click snippet menu stayed open under Edit, Duplicate and
  Delete**, and kept the keyboard: typing "animal" into the Edit dialog's
  fields pressed the menu's letters instead (a = Add to board, d = Delete
  snippet), so a card was added and the delete confirmation came up. The
  three items now close the menu like the others (`menus.rs`).
- **An edited snippet kept its old text on the board and in the prompt**
  until restart: the cards read from the boards' own copy of the snippets,
  which `Ui::reload` did not refresh. `reload` now refreshes it.
- **Edit saved "animal, Animal" as two tags** (the create dialog already
  kept one). `merge_tags_edit` now compares case-insensitively; test added.
- Folder pickers (new snippet, Move to folder) list folders A to Z instead
  of file order (`Ui::all_folders`).

Seen, left alone: Esc does not close the Generate panel (a docked panel with
its own ×, like the metadata panel).

## README check and wiki (2026-12-05)

Ronan: "always check readme for updates make a wiki as well". README was
stale on ComfyUI: it still described the 1.x Send to ComfyUI text-file
method, which 2.0 does not have. Replaced with the Generate panel and
Workflow view; added launch.bat/update.bat, rename/move, snapping, backup.
The screenshots in `screenshots/` are still the 1.x ones (not retaken).
Wiki source is `docs/wiki/` (one file per page); the GitHub wiki is a copy
of that folder. CHANGELOG got an [Unreleased] section.

Wiki publish (2026-12-05): wiki enabled on the repo (has_wiki=true), but
`git push` to PromptWaffle.wiki.git is refused ("Repository not found")
until a first page is saved on github.com. Not published yet. Pushed to
main: b7db6df..df5b8b1.

## README screenshots retaken (2026-12-05)

Ronan: "Go ahead update images". `screenshots/main-interface.png`,
`wildcard-studio.png` and `character-builder.png` are now of the 2.0 app
(debug build, 1500×960 window) on a made-up demo library, not anyone's real
data. `comfyui-integration.png` showed the removed text-file method and is
deleted. No ComfyUI screenshot: the Workflow view would show Ronan's own
workflow.

## Tour rewritten: 13 steps (2026-12-05)

Ronan: "update the in app tutorial guide as well to make it better", then
"The tour may need more now", then "Commit" after seeing screenshots.
`assets/tutorial-steps.json` and `TARGETS` in `tutorial.rs` went from 5 to
13 steps; they must stay the same length and order. New steps: card
buttons, More/Expand/Fit to view, find and organize, boards, pictures,
ComfyUI, View menu, saving and backup. Two old lines were wrong for the
redesign ("Snippet in the sidebar" is a +; the … menu is not next to the
logo text). Ran all 13 in the demo copy.

## License: MIT (2026-12-05)

Ronan: "The license should be mit". README, package.json and Cargo said
AGPL-3.0 and pointed at a LICENSE file that was never in the repo. Now
MIT everywhere, with a LICENSE file (copyright "Fablestarexpanse", the
GitHub account; all commits are his). This supersedes the earlier note in
this log that set Cargo's license to AGPL-3.0.

## README cut down (2026-12-05)

Ronan: "Cleanup readme ... readme is to dense". 546 lines to about 90: what
it is, one screenshot, install, how it works, feature list, ComfyUI in
three steps, links. Detail lives in `docs/wiki/` (linked as repo files,
since the GitHub wiki is not published). Release notes left the README;
the 1.4.0 and 1.4.2 notes, which only the README had, were moved into
CHANGELOG.md. The Roadmap section was dropped (several items were done or
stale); it is in git history at ec2e48f if wanted back.

Screenshots renamed to `screenshots/v2-*.png` (2026-12-05): Ronan still saw
the 1.x pictures on GitHub after main had the new files (GitHub's raw URLs
returned the new bytes; his browser held the old ones under the same
names). New names cannot be served from an old cache.

## Generate: "Use the open workflow" (2026-12-05)

Ronan: "is there a way i dont need to run the comyworkflow for it to be
usable". The panel could only take a workflow from ComfyUI's /history.
New button asks the Workflow view's editor (the child webview) for
`app.graphToPrompt().output`, which is the API form its own Run button
queues. WebView2's script call returns values, not promises, so the script
leaves the answer in `window.__pwApi` and a second call reads it.
If the editor has not been made yet the button opens the Workflow view and
keeps asking for up to a minute; a page still loading throws
("computeExecutionOrder" of undefined) or has no `app`, and both are
retried for the first 20 tries. Tried against the running ComfyUI from the
demo copy: one click, "10 nodes loaded", target picked. Generate itself not
pressed. Not tried: a subgraph workflow, an older ComfyUI frontend.

## Workflow view hid the picture viewer and dialogs (2026-12-05)

Ronan: clicking a generated picture to view it did nothing in the Workflow
view, only in Prompts. The editor is a native child webview, which is
always drawn above the page, so the viewer opened underneath it. Same for
Character Builder, Wildcard Studio, the tour and menus. The script that
reports the host's rectangle now reports zero size while
`.image-viewer-overlay`, any `[role="dialog"]` or a `.context-menu` exists,
so the editor hides and comes back with its state. Checked with Character
Builder over the Workflow view in the demo copy; the picture viewer itself
was not opened there (no generated picture in the demo copy), it matches
the same selector.

## Generated pictures: whole picture, and what to do with one (2026-12-05)

Ronan: "i wish i could see full image no matter shape ... a way to put it as
a refrence image or save it as a character or save the prompt as a full
snippet". Shots were a 2-column grid of square crops with one copy button.
Now one per row, uncropped (max 60vh), and four buttons under each:
Reference (`images::add_files`, split out of `upload`), Character
(`characters::open_with_image`: first free slot of the draft or a new
character; refuses when both are taken), Snippet (the "Save prompt as
snippet" dialog with that picture's prompt), Copy.
`PW_TEST_SHOTS` (image paths, `;` between) preloads the panel with
pictures so this can be tried without a run, like PW_TEST_DIALOG_FILE.
Tried all four with it in the demo copy. Not tried with a real generated
picture: the one run attempted failed inside ComfyUI (the unsaved 10-node
test workflow pairs a Fibo model with the wrong text encoder).
Seen, left alone: adding a reference image makes the toolbar two rows tall
at 1500 px with the Generate panel open.

## Starter library (2026-12-05)

Ronan: the default prompts and characters are meh; give a new user a good
selection of examples for each thing.
What a first run really gets is the repo's bundled `snippets/`, `boards/`,
`profiles/`, `wildcards/` (`seed_data_dir`); `Store::startup`'s three Start
Here snippets only appear when no bundled `boards/Default Board.json` exists,
which does not happen from source or packaged. So the library is files, made
by `scripts/make-starter-library.py` (edit its lists, rerun): 31 snippets in
Subjects, Places, Lighting, Camera, Style, Finishing; boards Night portrait
(id board-default), Forest landscape, Storybook fox, Food photo, with snapped
pairs; characters Mara, Tobias, Kaelen, Juno; nine wildcard lists filled out.
`snippets/Start Here` removed. `.gitignore` no longer ignores `snippets/*`
(the Rust app never writes into the repo).
`Boards::load`: with no saved board list the default board used to be made
in memory as "Default Board" and only took the file's cards, so the example
board showed under that name; now the file's board is used whole and put
first. Test `the_starter_library_opens_on_its_example_board`.
Cards are 300x150 so two lines of text show.
Tried: fresh data folder copied as a clean clone would seed it; board, folders,
Character Builder (Kaelen loads). Not tried: Wildcard Studio with the new lists.
Seen, left alone: an untracked `boards/app-state.json` in this checkout
(Default Board + "Test me") is copied by seeding too, so a first run from
this checkout shows those two boards' names instead; a clean clone has no
such file. Existing users' libraries get none of this (first run only).

## Generate: seed control and Remove (2026-12-05)

Ronan: a way to delete a generated picture, and to see the seed and set it
to hold, forward, back or random.
`Settings.new_seed` became `seed` + `seed_mode` (`SeedMode`: Random, Hold,
Forward, Back; generate.json "seed", "seedMode"; an old "newSeed": false
loads as Hold). As ComfyUI's control-after-generate: the field is the seed
the next run is sent with, and it moves on when the run is sent. Hold now
writes our seed into the workflow; the old unticked box left the workflow's
own seeds alone. Seeds stay under 2^32 and Forward/Back wrap there.
Each picture keeps its seed; its "# seed" button puts it in the field and
sets Hold. Remove takes the picture out of the panel only: ComfyUI has no
call to delete an output file, so the saved file stays.
Tried with PW_TEST_SHOTS: field and mode show, the seed button sets 12345 +
Hold, Remove drops the picture. Not tried: a real run, so the seed stepping
after a run is covered only by the core test.
Seen: with Hold and an unchanged prompt ComfyUI will skip the run as cached.

Seed stepping tried on a real run (2026-12-05): test copy against the
running ComfyUI with a 4-node workflow (EmptyImage 64x64 -> ImageAddNoise
seed -> PreviewImage, plus a text primitive for the prompt), field set to
100. Seeds ComfyUI's history recorded, in order: Forward 100, 101; Back 102,
101; Hold 100; Random 100, after which the field showed a drawn seed. Each
run returned its picture, the repeated Hold one included.

## Image metadata panel removed (2026-12-05)

Ronan: not sure we need it any more; on being asked, "Yes, remove it".
It was nine hand-filled fields per board (sampler, steps, seed...) from the
Electron app; the Generate panel now runs the real workflow and shows the
real seed. Gone: app `metadata.rs`, core `metadata.rs` (fields, copy/paste
text, PNG parameters, the one-time import from Electron's localStorage),
their two test files, `Ui.meta` / `meta_collapsed`, `Pending::ClearMetadata`,
the View menu item, about 450 lines of CSS, the `rusty-leveldb` dependency.
`boards/metadata.json` is no longer read or written; an existing one is left
in the data folder and still goes into backups as any file there does.
