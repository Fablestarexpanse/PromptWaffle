# Layout and placement audit, 2026-12-12

Asked for by the owner: "Do a audit on layout and placement etc". This audit covers where things sit, alignment, spacing, sizes, what gets cut off or pushed out of sight, and whether the same control is in the same place everywhere. It does not cover behaviour (that was docs/AUDIT_2026-12-12.md).

How it was done:

- The test build was driven by script (`rust/app/tests/drive.mjs`) on a throwaway library. It took 23 screenshots at 1920×1040 and 23 at 1280×800: every Prompts view, panel, menu and dialog, and every Comic tab and inspector tab. Nobody at the screen.
- Two read-only reviewers looked at every picture at full size and checked causes in `style.css` and the rsx markup. I checked the biggest claims by eye (Prompts P1, P4; Comic K1) and in the code (P5).
- Not captured: the comic menu (the click missed), the Generate panel's Workflow and Prompt-and-run folds when open, and anything below 1280 wide.

Severity: **major** = hides or blocks the main action, or the work surface is crushed; **minor** = inconsistent or untidy; **polish** = nice to have. Effort: S = under an hour, M = a few hours.

## 1. Short answer

At 1920 the layout mostly holds: the board and the page dominate, panels step aside, and dialogs keep one button order. At **1280 it breaks in one recurring way**: side panels keep their full width, and the main surface and the main buttons pay for it. The comic page shrinks to about 200 px when the Assistant is open (K1). The Generate and Send buttons fall below the fold of their panels (P1, P2). The toolbar wraps to two rows (P4), and the renders strip shows no renders (K3). Fixing K1, P1, P2 and P4 removes most of what a user would notice.

## 2. Prompts side

| id | screen | problem | fix | sev | effort |
|---|---|---|---|---|---|
| P1 | 1280 Generate panel | The **Generate button is below the fold**. The panel shows only down to "Seed for the next run". **Checked by eye.** | Footer that stays put for Generate/Cancel (generate.rs:1539-1550): `position: sticky; bottom: 0` in `.generate-panel` (style.css:7103). | major | S |
| P2 | 1280 Assistant | The prompt box is cut in half and **Send is off screen**. | The same footer that stays put, for the box and Send (`.generate-panel.assistant-panel`, style.css:9828). Only Task, Cast and Look scroll. | major | S |
| P3 | Generate panel, both widths | Four full-width setup buttons (Use Ideogram 4.6, Use Moss, Use ComfyUI's last run, Use the open workflow) take about 200 px at the top. One-time setup gets the best place and pushes the per-run settings down. | One row: "Workflow: 15 nodes [Change ▾]", with the four choices in a menu or a closed fold. | major | M |
| P4 | 1280 Prompts toolbar | The toolbar **wraps to two rows**, leaving a stray divider and empty space on row one. That costs about 45 px of board. **Checked by eye.** | A further container step (next to style.css:7594): Generate/Assistant as icon plus dot; Image, Folder and View into the "…" menu; the board select may shrink. | major | M |
| P5 | Toolbar | Generate and Assistant **look the same whether their panel is open or closed**. The green dot is server status, which confuses it more. The code sets `aria-pressed`, but no rule styles it in the board header. **Checked in code.** | `.board-header .control-btn[aria-pressed="true"]`, styled like the comic tab toggle (style.css:8540). | major | S |
| P6 | Settings | The LM Studio model list scrolls inside a dialog that also scrolls. Ollama, Look again and Add a server fall below the fold; at 1280 only the list shows. | `.llm-models` max-height about 228 px (6 rows), with the chosen model first (style.css:10461). | major | S |
| P7 | Generate vs Assistant | They share one slot but are different widths (about 295 vs 370 px). The board edge jumps 75 px when you switch. | One width variable for both, draggable like the Comic panes. | minor | S |
| P8 | 1280 Workflow view | The prompt bar, the Assistant and the board tools all stay, so the ComfyUI editor gets about 800×470 and its own notices cover the graph. | In the Workflow view, fold the prompt bar to its header line and close side panels by default. | minor | M |
| P9 | Workflow strip | Use for Generate, Use for Lettering and Reload are spread across the full width (`space-between`, style.css:7324). | Status on the left; the three buttons grouped on the right. | minor | S |
| P10 | Character Builder vs Wildcard Studio vs Settings | The dialogs sit in different places: Character Builder is pinned near the top at a fixed 85% height, the others are centred. Header padding, title size and the × differ. | Centre Character Builder like `.modal` (style.css:1333), with `max-height: 85vh` and one shared dialog header. | minor | M |
| P11 | Character Builder, 1920 | About 260 px of empty space above the footer (fixed height). The library column is so narrow that descriptions wrap 3-4 lines. Placeholders are cut ("elderl", "(comma"). | Height auto (P10), a wider library column, shorter placeholders. | polish | S |
| P12 | Character Builder, Wildcard Studio | With an empty form, **Cancel looks strongest** (bright, focused) and Save looks grey. The order is right; the weight is upside down. | Keep the primary button's colour when it is off, at half strength. Do not focus Cancel first. | minor | S |
| P13 | Wildcard Studio | "+ New" (32 px) and the profile select (40 px) don't line up. Section labels mix title case and small capitals. | Same height; one label style. | polish | S |
| P14 | Settings | The "chosen" model row is shorter than the "Use" rows, so the list steps. | `.llm-use { min-height: 28px }`. | polish | S |
| P15 | Prompt bar | "4 out of view" and "Fit to view" are about the board but sit in the prompt bar. Card colors is in two places (prompt bar and View menu). | Move the two chips onto the board's bottom-left corner; keep Card colors once. | polish | S |
| P16 | Sidebar | Two "…" buttons 60 px apart (app menu and library menu), with nothing saying which is which. | A distinct icon for the app menu, or different tooltips. | polish | S |
| P17 | Assistant | The model line wraps its address onto its own line. At 1920 there is about 200 px of empty space above the box. | One line with an ellipsis and the full text in a tooltip; P2's footer closes the gap. | polish | S |
| P18 | Toolbar, 1920 | The view tabs sit about 2 px lower and taller than the other toolbar controls. | Same 36 px height; centre the row. | polish | S |

## 3. Comic view

| id | screen | problem | fix | sev | effort |
|---|---|---|---|---|---|
| K1 | 1280, Assistant open: Layout, Lettering, Render | **The page shrinks to about 200 px wide**, because the inspector (about 465 px) and the Assistant (about 400 px) keep their full widths. In Lettering the balloon palette is wider than the page. **Checked by eye.** | A saved drag width beats the clamp: cap it, e.g. `min(var(--pw-inspector, clamp(260px,26%,400px)), 30%)` (style.css:10255, 8063, 9154) and `min(var(--pw-assistant,400px), 32vw)` (10772). Better: below about 1500 wide the Assistant lays over the page, or takes the inspector's place. | major | M |
| K2 | 1280 (Assistant open) | The tab row wraps to 3 rows (tabs, Final proof, undo/redo/Fit). In Layout the tools stack into 4 full-width rows. Together they push the page down about 330 px. | Mostly goes with K1. Then let the tab row scroll sideways, and give the Layout tools one row of icons when narrow (style.css:10363). | major | S |
| K3 | 1280 renders strip | "Renders / Prefer render / Compare / bin" fill the whole width. Compare is cut off and **no renders show**. | Let `.comic-renders-tools` shrink, with icon-only buttons when narrow (style.css:10834). | major | S |
| K4 | 1280 Edit | "New paint layer" and "Make take" are squeezed to about 14 px tall, with their text spilling out. | `flex-shrink: 0` on Layers rows (style.css:10665), or a fixed footer for the two buttons (comic_edit.rs:2798). | major | S |
| K5 | Final proof | At 1280 **Export book is below the fold** and the format list wraps. At 1920 the page grid leaves about 120 px empty and "Note on Page 1" is half cut off. | Export and its warning in a side-column footer that stays put; grid `minmax(200px, 1fr)` (style.css:9966). | major | S |
| K6 | Edit vs the other tabs | Undo/redo sit on the tab row everywhere except Edit, where they move to the options row and Inspector takes their place. Layout has no Fit. | The same undo/redo/Fit in every tab, with Edit's Inspector after them. | minor | S |
| K7 | Style Lab | The pages column is hidden, but its 160 px stays, empty. Controls use bigger type than the inspector. The "Prompt (" select and the seed are cut off at 1280. | Collapse the column or move the comic picker into the head. Match inspector sizes. Give the prompt select the full width. | minor | S |
| K8 | Edit, 1920 | The right column is a fixed 258 px, while about 220 px of canvas sits unused. "New paint layer" and "Make take" look like layer rows, not buttons. "COLOUR, BRUSH" wraps to two lines. The five selection-mode icons have no label. | Make the two actions small buttons in the Layers header; label "Brush"; give the modes a label or tooltips. | minor | S |
| K9 | All inspector tabs | The inspector's tab rule and the workspace head's rule don't line up (about 14 px apart). Accordion values run to the edge, past the name field. | One fixed height for both heads; the same right padding as the inspector body. | minor | S |
| K10 | Output tab | Its Copy button is bigger than the Panel tab's Copy. The prompt text is larger and runs under the footer. | The same small button class; the prompt box scrolls on its own, with a max height. | polish | S |
| K11 | Lettering | It opens on the Panel tab, but the first block ("On this page") is about the whole page. The hint "style it here" doesn't say where "here" is. | Put "On this page" under Page; hint: "…in the panel on the right". | minor | S |
| K12 | Pages list | Rows are about 71 px tall with a 28×42 picture. A wide page shows as a sliver. | Shorter rows, or a bigger picture (40×60) fitted on a dark box. | polish | S |
| K13 | Assistant in Comic | About 370 px of empty space above the box, and the box is 100 px tall for a one-line request. | The box grows from 2 lines; P2's footer. | polish | S |

## 4. Worth keeping

- At 1920 the board and the page dominate, and the quiet dark panels step aside.
- The comic footer (1 Art, 2 Lettering, 3 Review) is pinned at the bottom of the inspector, with Generate page and Approve page bottom right, at both widths.
- Edit and Final proof put the inspector aside to give the page room. K1 asks for the same thing when the Assistant opens at 1280.
- Every dialog keeps one footer order: destructive or secondary on the left, then Cancel, then the primary button on the right.
- The toolbar's labels shorten with the toolbar's own width; P4 is one more step of the same idea.
- The Edit tool box's coloured groups, and the Final proof captions.

## 5. Suggested order

1. **Footers that stay put for the main buttons:** P1, P2, K5 (all S). These are the cheapest fix with the most effect: the main action is always visible.
2. **Width caps at 1280:** K1, then K2 and K3, which mostly follow from it.
3. **The toolbar:** P5 (open state, S), then P4 (one row at 1280, M).
4. **Edit and Settings squeeze:** K4, P6 (S).
5. **Same control, same place:** K6, P7, P9, P10, K9.
6. The rest, as polish.

Visual changes: pictures first, commit only on the owner's word.
