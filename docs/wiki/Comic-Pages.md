# Comic Pages

The **Comic** view, between Prompts and Workflow in the toolbar, is for comic pages. You lay out a page's panels, write what each panel shows, and copy one prompt for the whole page. Changing one panel means editing that panel's text, not the whole prompt.

Characters from your library and lettering (balloons, captions, sound effects) are coming.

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

**Page** at the top lists the comic's pages. **New page** makes one with the same layout and empty panels; the bin deletes the open page. The field under the list is the page's name: type a new one and press Enter to rename it.

## Comic style

One text for the whole comic: the medium, the line and colour, the gutters, anything that holds on every page. It is written once and starts every page's prompt.

## Panel text

Each panel has a field, in reading order, named by where the panel is: "Panel 2, middle-left". Write the shot: who is where and what happens. Clicking a field marks its panel on the page.

A panel's text stays with it when you move, split or remove panels. If you pick a layout with fewer panels, the text that no longer has a panel is kept on the last one.

## Page prompt

Under the panel fields is the prompt for the page:

1. the comic style
2. the layout in a sentence ("Five panels in three tiers: one wide panel in the top tier, ...")
3. each panel that has text, as "Panel 1, top wide: ..."

Panels with no text are left out; the note beside the title says how many are still empty. **Copy** puts the prompt on the clipboard.

## Where it is kept

In your library's `comics` folder: pages in `comics/pages`, saved layouts in `comics/layouts`, the comic style in `comics/comic.json`. Everything saves itself as you type.

Backups hold the `comics` folder too.
