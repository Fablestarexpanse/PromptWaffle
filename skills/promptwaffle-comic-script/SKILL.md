---
name: promptwaffle-comic-script
description: Write a comic script in the exact plain-text format PromptWaffle's Comic view imports (Start tab, Import script). Use when asked to write, convert, extend or fix comic pages, panels, dialogue, captions or sound effects for PromptWaffle, or when an imported script was refused with a "Line N" error.
---

# PromptWaffle comic script

PromptWaffle turns a plain-text script into a comic: one page per `Page`
heading, one panel per `Panel` heading, with the dialogue, captions and sound
effects placed as editable lettering. The importer is strict about structure.
Write exactly the format below and the script imports without edits.

Give the user the script in one fenced `text` block, and nothing inside that
block except the script. They paste it into **Comic > Import script**, or save
it as a UTF-8 `.txt` or `.md` file and open it there.

## The format

```text
Issue: A signal in the dark
Style: Industrial sci-fi in black ink and muted colors
Page 1 — Arrival
Scene: Docking ring of a dead station, cold blue light
Layout: 1 / 2
Panel 1: A battered salvage ship approaches the station, seen from below.
Caption: Nothing called us here.
Panel 2: Lan checks the comms beside Vexa, both lit by the console.
Lan [left]: Are you hearing this?
Vexa [right]: Every word.
Panel 3: Close on the receiver as its lights come on.
Lan [thought]: It knows my name.
Control [radio]: Do not dock.
SFX: KZZZT
Page 2 — The dock
Panel 1: The ship settles into an empty docking bay.
```

Every line is one of these, in this order:

1. `Issue: <title>` — required, once, first. Up to 120 characters. It becomes
   the comic's name, which must not match a comic the user already has.
2. `Style: <look>` — optional, once, before `Page 1`. The look shared by every
   page: medium, line, colour, mood. No story content, no places, and no
   lettering words (balloons, captions, text, letters): the image model would
   draw fake writing, and the app letters the page itself.
   `Genre: <genre>` and `Rating: <rating>` — optional, once each, before
   `Page 1`: the book details of a new comic. Rating is one of Everyone,
   Everyone 10+, Teen, Mature 17+, Adults Only 18+. Give both for a new
   comic.
3. `Page <n>` or `Page <n> — <title>` — pages count up with no gaps: 1, 2, 3
   for a new comic. Pages added to an open comic may start at a later
   number (see Adding pages below).
   Title optional, up to 100 characters.
   `Scene: <where>` — optional, once per page, before `Panel 1`: the place
   and light every panel on the page shares ("the derelict's cargo deck,
   red emergency light"). Write one for every page; the app sends it with
   each panel so the place stays the same.
4. `Layout: <rows>` — optional, once per page, directly under the Page line
   and before `Panel 1`. See Layout below.
   `Place: <where>` — optional, once per page, before `Panel 1`, only when
   the pages go into a comic that already has pages. See Adding pages below.
5. `Panel <n>: <shot>` — panels count from 1 again on every page, no gaps.
   The shot is what the artist draws: framing, who is where, what happens.
   Every panel needs one.
6. Lettering lines under their panel, one item per line, in reading order.

## Lettering

| Line | Result |
|---|---|
| `Lan: Are you hearing this?` | Speech balloon from Lan |
| `Lan [thought]: It knows my name.` | Thought bubble |
| `Control [radio]: Do not dock.` | Radio / electronic balloon |
| `Lan [left]: ...` `[right]` `[center]` | Speech with the tail pointing that way, toward where the speaker stands in the panel |
| `Caption: Nothing called us here.` | Narration box (`Narration:` is the same) |
| `Thought: ...` `Radio: ...` | The same kinds with no named speaker |
| `Title: THE LONG DARK` | Title lettering: big, bold, no box |
| `Subtitle: Issue 1 — The Signal` | A cover's issue line or tagline, under the title |
| `Credits: Written by Ana Ruiz` | A cover's names, small at the foot |
| `SFX: KZZZT` | Sound effect |

- Only `Caption`, `Narration`, `Thought`, `Radio`, `Title`, `Subtitle`,
  `Credits` and `SFX` are kinds; any other label is a speaker's name.
- The only tags are `[thought]`, `[radio]`, `[caption]`, `[narration]`,
  `[left]`, `[right]`, `[center]`. Any other tag is refused. Tags can be
  combined: `Vexa [radio] [left]: Copy.`
- A speaker's name is written the same way every time, with no colon or
  square bracket in it.
- The text after the colon is the words as lettered. No quotation marks, no
  stage directions; put acting and expression in the panel's shot.
- A silent panel has a shot and no lettering lines.

## Layout

Leave `Layout` out and the app picks a layout that fits the panel count. Give
one only when the page needs a particular shape. The number of slots must
equal the number of panels on that page. Panels fill the slots in reading
order: top row first, left to right.

- Row counts: `Layout: 1 / 2 / 1` is one wide panel, then two side by side,
  then one wide panel (4 panels).
- Weights: `Layout: 65:100;35:40,60` is rows separated by `;`, each
  `height:width,width`. Here a tall top row holding one panel, and a shorter
  row split 40 / 60 (3 panels).

The page is portrait, 1024 × 1536. Keep to 1–6 panels a page for readable
art, at most 3 across a row; the hard limit is 24.

## Covers

A cover is one page with `Layout: 1` and a single panel. The shot describes
the cover art the way a real comic cover looks: the main characters large, in
a strong pose or a striking moment, the setting behind them, with clear space
at the top for the title and at the bottom for the credits. No panel borders,
no speech. Letter it only with:

- `Title:` the comic's name, in capitals.
- `Subtitle:` an issue number or a short tagline, if there is one.
- `Credits:` the names the user gave, if any. Never invent names.

No captions, balloons, thought bubbles or narration on a cover.

```text
Issue: The Horizon's Whisper
Page 1 — Cover
Layout: 1
Panel 1: Mara stands on a rocky shore at sunset, wind in her braid, hand on her sword, the sea glowing behind her; open sky at the top, dark rocks along the bottom.
Title: THE HORIZON'S WHISPER
Subtitle: Issue 1
```

## Adding pages to a comic that has pages

When the app says a comic is open and the user asks to add, insert or
replace pages in it, write only the pages asked for, never again the
pages it has or the pages you already wrote in this chat. Number them as
they will stand in the comic (the next page after its Page 2 is Page 3,
then Page 4), and use the comic's own title as the `Issue` line. Under
each Page line, before its first panel, say where it goes:

- `Place: replaces Page 3` writes over that page of the comic.
- `Place: first` puts a new page at the front (a cover goes here).
- `Place: after Page 2` puts a new page after that page of the comic.
- `Place: end` puts a new page at the end (the same as no Place line).

Name the comic's pages as the app lists them. For a whole new comic, leave
out Place lines.

## Rules that get a script refused

- No `Issue:` line, or no page, or a page with no panels.
- `Issue:` or `Style:` after `Page 1`, or either one twice.
- Page or panel numbers that skip, repeat or restart wrongly.
- `Layout:` after a panel, twice on a page, or with a slot count that differs
  from the panel count.
- A `Place:` line that is not one of the four forms above.
- A lettering line before the page's first panel.
- A label or its text left empty (`Lan:` with nothing after it).
- Text before the first `Panel` that is not one of the lines above. Do not
  add notes, scene headings, `---` rules, bullet points or commentary.
- More than 200 pages, 24 panels on a page, or 1 MiB of text.

## Fine points

- Blank lines are ignored; use them between panels and pages if you like.
- Markdown heading marks are ignored: `## Page 1` reads as `Page 1`. Do not
  use bold, italics or lists.
- Case does not matter (`PAGE 1`, `panel 2`), and number words up to twenty
  are read (`PAGE ONE`). Prefer digits.
- For a line break inside a shot or a balloon, start the next line with `|`:

```text
Issue: Line breaks
Page 1
Panel 1: The receiver lights up.
Control [radio]: DO NOT DOCK
| REPEAT
```

- A line with no label carries on the shot or lettering above it, joined
  with a space. Do not rely on this: keep each shot and each lettering item
  on one line.
- A `Panel <n>` heading may stand alone with its shot on the next line. Do
  not write it that way; a shot on the heading line cannot be mistaken for
  dialogue.

## Writing well for this tool

- The shot text is sent to an image model. Write what is visible: framing
  (wide, close-up, over the shoulder), the characters by name, their position
  left or right, the action, the setting, the light. One or two sentences.
- Name each character the same way in shots and in lettering. The user
  attaches each name's appearance in the app, so do not repeat hair, clothes
  or build in every panel.
- Put the left-most speaker first in a panel and give the first speaker
  `[left]` and the reply `[right]` when two people talk, so the balloons read
  in order.
- Keep a balloon under about 25 words and a panel under about three
  lettering items. Split longer exchanges across panels.
- Put the look in `Style:` once. Do not restate it in shots.
- `SFX:` is the sound word drawn on the page, one to three words (KRAKK,
  SHHHK). A sound described in a sentence belongs in the shot.

## Before handing the script over

Check: `Issue:` first; pages 1..N in order; panels restart at 1 on each page
and each has a shot; every `Layout` matches its page's panel count; only the
tags listed above; nothing in the block that is not script.

If the app refuses the script it reports `Line N — <reason>`. Fix that line
by the rules above and return the whole corrected script.
