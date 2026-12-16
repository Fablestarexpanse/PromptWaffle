# Assistant: work on the comic, step by step

Approved by the owner on 2026-12-15 (mockup: three moments of one run; "Asks before each step").

## What it does

A new Assistant task, **Work on the comic, step by step**, in the Comic view. The model
plans in words and ends each answer with one step line. The app shows the step as a card
with **Go / Skip / Stop**; nothing runs until Go. After a step, the result goes back to the
model, which proposes the next step. Typing at any time changes the plan.

## Step lines (read in `pw_core::assistant::step_in`)

```
Step: open page 2
Step: revise page 2 panel 3: <the panel's new shot>
Step: generate page 2
Step: redraw page 2 panel 3
Step: letter page 2
Step: letter page 2 with model
Step: check page 2
Step: approve page 2
Step: done
```

Page and panel numbers count from 1, panels in reading order. The last `Step:` line of an
answer counts; one the app cannot read is sent back once with the reason.

## Why it works the way it does

- Step lines, not tool calls: the vision model in use (qwen4-35b-a3b-uncensored in LM
  Studio) does not report tool support; a line works with any model.
- Every step that changes a page runs in the Comic view's page store (`ComicWorkspace`), the
  same path as the buttons: saving, Undo and the open page stay right. The Assistant sends
  the step through `Ui::agent_step` and waits for `Ui::agent_done`.
- Redraw one panel uses Panel by panel: that panel is drawn at its frame's shape with the
  comic's Style Lab setup, then Make page puts it over the page's art. The page becomes a
  Panel-by-panel page with the old art under the panels; earlier renders stay.
- Check uses the two-pass check (look first, then read the script).
- It cannot delete anything.
