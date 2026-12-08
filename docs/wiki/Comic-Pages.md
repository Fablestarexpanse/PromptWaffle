# Comic Pages

The **Comic** view, between Prompts and Workflow in the toolbar, is for comic pages. You lay out a page's panels, write what each panel shows, and copy one prompt for the whole page. Changing one panel means editing that panel's text, not the whole prompt.

## The page

The page is 1024 × 1536, a 2:3 sheet. Each panel shows its number in reading order: tier by tier from the top, left to right inside a tier. The numbers follow the panels as you move them.

- Drag a panel to move it.
- Click a panel, then drag one of its eight handles to resize it.
- Edges snap to the page margin, to other panels' edges and to one gutter away from them. Hold **Alt** to place a panel freely.

## Panel tools

- **Add panel** puts a new panel in the middle of the page.
- **Split left/right** and **Split top/bottom** turn the selected panel into two with a gutter between.
- **Remove** deletes the selected panel.

## Layouts

The layout list starts with six: 5 panels top wide, 4 panels grid, 3 panels tiers, 6 panels grid, 5 panels bottom wide and Splash. Picking one replaces the page's panels.

To keep your own, type a name and press **Save layout**. It joins the list; saving under a name that is already there replaces it. The bin beside it deletes the saved layout with that name. **changed** beside the list means the page no longer matches the layout it started from.

## Pages

**Page** at the top lists the comic's pages. **New page** copies the layout, characters, their notes, the relationship line, and the art-pass switches. It starts with empty panel text and lettering. The bin deletes the open page. To rename a page, type in the field under the list and press Enter.

## Comic style

One text for the whole comic: the medium, the line and colour, the gutters, anything that holds on every page. It is written once and starts every page's prompt.

## Characters on this page

Use **Add a character** to pick someone from your Character Builder library. Their appearance comes from the library and updates when you edit it there. Use the field below their description for details specific to this page, such as an outfit, expression, or prop. Use the last field for a relationship the drawing should show, such as how tall the characters are relative to one another.

The **×** beside a character removes them from the page. Characters deleted from the library are skipped in the prompt.

## Panel text

Each panel has a field, in reading order, named by where the panel is: "Panel 2, middle-left". Write the shot: who is where and what happens. Clicking a field marks its panel on the page.

A panel's text stays with it when you move, split or remove panels. If you pick a layout with fewer panels, the text that no longer has a panel is kept on the last one.

## Lettering

Open **Lettering** under a panel and select **Add lettering**. Pick **Speech balloon**, **Caption**, or **SFX**, then enter the exact words to draw. Add a placement such as “above Mara” or “by the gangway” if needed. A balloon without a placement goes in the top third of its panel.

Keep the shot in the panel's text field and enter dialogue, captions, and sound effects in their own lettering rows. The output switches act on those rows. Lettering follows its panel when you change the layout, just like shot text.

## Page prompt

Under the panel fields is the prompt for the page:

1. the comic style
2. the characters' appearances and page notes, followed by the relationship line
3. the layout in a sentence ("Five panels in three tiers: one wide panel in the top tier, ...")
4. each panel with shot text or lettering, in reading order

**Full prompt** includes all the lettering. **Art pass** includes the shot descriptions and whatever you enable under **Include in art pass**. **Text** controls speech balloons and captions. **SFX** controls lettered sound effects. Both start off. The art prompt asks for closed mouths and room for any speech balloons you leave for the edit.

**Lettering edit** lists just the lettering left out of the art pass, with panel numbers and placements, for use with the finished artwork in an image-edit workflow. **Copy** puts the selected output on the clipboard.

## Moss layout and Generate

Choose **Moss layout** for a compact JSON prompt with one box per panel. The Text and SFX switches also control the lettering boxes in this output. Balloons and captions share the top third of their panel, ordered left to right. SFX go near the lower right. Placement notes describe where the lettering belongs within the shot. Use the displayed canvas dimensions in your ComfyUI workflow so the boxes line up with the image.

Open **Generate** in the toolbar to load a ComfyUI workflow and pick its prompt input. Then select an output in **Page prompt** and press **Generate** there. The response and any finished images appear in the Generate panel. For **Lettering edit**, load an image-edit workflow with the finished page as its input first.

## Where it is kept

In your library's `comics` folder: pages in `comics/pages`, saved layouts in `comics/layouts`, the comic style in `comics/comic.json`. Everything saves itself as you type.

Backups hold the `comics` folder too.
