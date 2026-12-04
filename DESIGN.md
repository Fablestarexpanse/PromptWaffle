---
name: PromptWaffle
description: A quiet, dark workbench for building image prompts out of reusable snippet cards.
colors:
  app-night: "#0f1115"
  sidebar-slate: "#181b21"
  panel-graphite: "#22262e"
  field-iron: "#2f343e"
  hover-ash: "#363b47"
  active-pewter: "#40444b"
  board-felt: "#2f3136"
  signal-indigo: "#6366f1"
  signal-indigo-deep: "#4f46e5"
  success-jade: "#10b981"
  danger-coral: "#ef4444"
  warning-amber: "#f59e0b"
  info-azure: "#3b82f6"
  text-chalk: "#f3f4f6"
  text-fog: "#9ca3af"
  text-smoke: "#6b7280"
  border-seam: "#2f343e"
  border-ridge: "#374151"
typography:
  title:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.4
  control:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
    fontSize: "0.85rem"
    fontWeight: 500
    lineHeight: 1
  label:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1.3
  prompt:
    fontFamily: "Monaco, Menlo, 'Ubuntu Mono', monospace"
    fontSize: "0.85rem"
    fontWeight: 400
    lineHeight: 1.4
rounded:
  sm: "6px"
  md: "8px"
  lg: "12px"
  full: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
components:
  button-primary:
    backgroundColor: "{colors.signal-indigo-deep}"
    textColor: "{colors.text-chalk}"
    rounded: "{rounded.md}"
    padding: "0 12px"
    height: "36px"
  button-toolbar:
    backgroundColor: "{colors.panel-graphite}"
    textColor: "{colors.text-chalk}"
    rounded: "{rounded.md}"
    padding: "0 12px"
    height: "36px"
  button-toolbar-hover:
    backgroundColor: "{colors.hover-ash}"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.text-fog}"
    rounded: "{rounded.sm}"
    size: "32px"
  input-field:
    backgroundColor: "{colors.field-iron}"
    textColor: "{colors.text-chalk}"
    rounded: "{rounded.md}"
    padding: "12px"
  board-card:
    textColor: "{colors.text-chalk}"
    rounded: "{rounded.md}"
    padding: "12px"
  dock:
    backgroundColor: "{colors.panel-graphite}"
    padding: "16px 24px"
---

# Design System: PromptWaffle

## Overview

**Creative North Star: "The Quiet Workbench"**

PromptWaffle is a tool used for long sessions beside ComfyUI, in a dim room, with the screen shared between the board and generated images. The interface is a dark, low-contrast workbench that recedes so the user's own material (coloured snippet cards and the compiled prompt) is the brightest thing on screen. Chrome is graphite and slate; colour belongs to content and to the one action that finishes the job.

Density is moderate: a fixed sidebar library on the left, a single-row toolbar, the board, and a docked compiled prompt that is always visible. Everything the user does repeatedly (add a snippet, copy the prompt) is one click or one key; everything rare lives behind a menu. The redesign rejected the 1.x habits of captioned toolbar rows, rainbow accents, filled buttons on every row, and side stripes on boxes.

**Key Characteristics:**
- Dark, layered neutrals; no gradients on chrome.
- One indigo primary per surface (Copy to Clipboard on the main view, Save in Wildcard Studio).
- Content colour comes from the user's cards, darkened so white text stays readable.
- Prompt text is monospace; everything else is Inter.
- Motion is short, ease-out, paint-only, and off under reduced motion.

## Colors

Layered graphite neutrals with a single indigo signal and semantic accents used only for state.

### Primary
- **Signal Indigo** (#6366f1): focus rings, selected states, the active-toggle border. **Signal Indigo Deep** (#4f46e5) fills the one primary button per surface.

### Neutral
- **App Night** (#0f1115): the window behind everything.
- **Sidebar Slate** (#181b21): the library column.
- **Panel Graphite** (#22262e): toolbar, dock, dialogs, toasts, toolbar buttons.
- **Field Iron** (#2f343e): inputs and textareas; doubles as the subtle border seam.
- **Hover Ash** (#363b47) / **Active Pewter** (#40444b): hover and pressed surfaces.
- **Board Felt** (#2f3136): the board surface the cards sit on (user-changeable via Background).
- **Text Chalk** (#f3f4f6): primary text. **Text Fog** (#9ca3af): secondary text, placeholders, hints. **Text Smoke** (#6b7280): decorative only, never for text a user must read.

### Semantic
- **Success Jade** (#10b981), **Danger Coral** (#ef4444), **Warning Amber** (#f59e0b), **Info Azure** (#3b82f6): toasts, destructive menu items, and state. Never decoration.

### Named Rules
**The One Signal Rule.** Each surface has exactly one filled indigo button: the action that finishes the task. Everything else is a toolbar or ghost button.

**The User's Colour Rule.** Card colours are the user's data and stay as stored; the interface darkens them with a 38% black overlay so white text reaches 4.5:1, instead of changing the palette.

## Typography

**Body Font:** Inter (with -apple-system, Segoe UI, Roboto, sans-serif)
**Prompt Font:** Monaco (with Menlo, Ubuntu Mono, monospace)

**Character:** Inter carries every control and label at small, even sizes; monospace marks the one thing the user will paste elsewhere, the compiled prompt.

### Hierarchy
- **Title** (600, 16px, 1.3): dialog and section headings (Wildcard Studio sections, Image Metadata).
- **Body** (400, 14px, 1.4): snippet text, form values, card text (13px in dense rows).
- **Control** (500, 0.85rem): toolbar and dock buttons.
- **Label** (600, 12px): form labels; nothing a user must read goes below 11px.
- **Prompt** (400, 0.85rem mono, 1.4): the compiled prompt and the studio's generated sections.

### Named Rules
**The Inherit Rule.** Buttons, inputs, selects and textareas inherit the page face; no control falls back to the browser's Arial.

## Layout

A two-column app: a sticky sidebar (320px, widens to 480px from the brand row) and a main column holding the toolbar, the board, and the docked compiled prompt. The toolbar is one row of 36px controls in three groups (Board, Content, Appearance) separated by 24px, wrapping to a second row only below about 1500px. Group captions exist for screen readers only. The compiled prompt is a sticky dock at the bottom of the main column (z-index 200) so it never scrolls away. Side panels (Image Metadata) take the board's height and scroll inside themselves; nothing makes the whole page scroll.

Spacing runs on 4px steps: 8px between related controls, 12px card padding, 16–24px between groups and panel edges.

## Elevation & Depth

Depth is tonal first: night, slate, graphite, iron, each a step lighter. Shadows are small and dark, used for things that float (menus, dialogs, toasts, cards being dragged).

### Shadow Vocabulary
- **Rest** (`box-shadow: 0 1px 2px 0 rgba(0,0,0,0.3)`): toolbar and panels.
- **Raised** (`box-shadow: 0 4px 6px -1px rgba(0,0,0,0.3)`): cards and menus.
- **Floating** (`box-shadow: 0 10px 15px -3px rgba(0,0,0,0.3)`): dialogs and toasts.

### Named Rules
**The No-Glass Rule.** No backdrop blur or translucent chrome; surfaces are opaque so text reads over anything.

## Shapes

Gently rounded rectangles: 6px for small controls and chips, 8px for buttons, inputs and cards, 12px for dialogs. Borders are 1px seams in Field Iron or Border Ridge. No one-sided stripes on boxes: state is shown with a full border, a tint, or an icon.

## Components

### Buttons
- **Shape:** gently rounded (8px), 36px tall in the toolbar and dock.
- **Primary:** Signal Indigo Deep fill, Text Chalk label, one per surface.
- **Toolbar:** Panel Graphite with a 1px seam; Hover Ash on hover. A toggle shows its state with `aria-pressed` and an indigo border, and keeps one label.
- **Ghost:** transparent 32px square with a Text Fog icon; used for repeated per-row actions (randomize, folder actions, card actions) and the sidebar tools.
- **Destructive:** Danger Coral text after a separator in menus; Wildcard Studio's Clear asks for a second click.

### Cards / Containers
- **Board cards:** the user's colour with the 38% dark overlay, 8px radius, 12px padding, white text, a tag chip and three ghost actions (colour, lock, remove).
- **Panels:** Panel Graphite, 1px seam, 8px radius.

### Inputs / Fields
- **Style:** Field Iron background, 1px seam, 8px radius, Text Fog placeholders reading as examples ("e.g., 7").
- **Focus:** Signal Indigo border with a soft 2px indigo ring.

### Navigation
- **Sidebar:** brand row (logo, name, version, widen control, app menu), a row of ghost tools, search (Ctrl+F or /), then the folder tree. Folders are keyboard buttons; their actions appear on hover or focus.

### Compiled Prompt Dock
The signature component: a sticky dock with the monospace prompt, each card's text highlighted in its card colour, and one row of actions ending in the primary Copy to Clipboard (Ctrl+Shift+C).

## Do's and Don'ts

### Do:
- **Do** keep one filled indigo button per surface.
- **Do** darken user colours with an overlay rather than editing stored colours.
- **Do** animate only paint properties (`--pw-tprops`), with ease-out, at 0.12–0.25s, and honour `prefers-reduced-motion`.
- **Do** give every dialog `role="dialog"`, focus on open, Tab trapped inside, and Escape to close.
- **Do** keep text at 11px or above and placeholders at Text Fog.

### Don't:
- **Don't** add captions above toolbar groups or a second toolbar row at desktop widths.
- **Don't** use side stripes, rainbow bars, gradients or glass on chrome.
- **Don't** use text glyphs (•, ▼) as icons; use the Feather set or a drawn chevron.
- **Don't** use `transition: all` or overshoot easing.
- **Don't** fill repeated per-row buttons with accent colour.
