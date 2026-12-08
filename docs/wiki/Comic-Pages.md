# Comic Pages

The **Comic** view, between Prompts and Workflow in the toolbar, is for comic pages: a page with panels, and (in coming versions) a prompt for each panel. So far it has the page layout.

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

## Where it is kept

In your library's `comics` folder: the page in `comics/pages`, saved layouts in `comics/layouts`. The page saves itself after every change.

Backups hold the `comics` folder too.
