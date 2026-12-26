# PromptWaffle Prompt (ComfyUI node)

A node that outputs the prompt of the board open in PromptWaffle, and shows
it as the board's coloured sections, updated as the board changes.

Install: put (or link) this folder in ComfyUI's `custom_nodes`, restart
ComfyUI, add **PromptWaffle > PromptWaffle Prompt** and wire its output to
where the prompt text goes.

PromptWaffle sends changes to `POST /promptwaffle/prompt` at the ComfyUI
address set in its Generate panel.
