# PromptWaffle Prompt (ComfyUI node)

A node that outputs the prompt of the board open in PromptWaffle, and shows
it as the board's coloured sections, updated as the board changes.

Install: put (or link) this folder in ComfyUI's `custom_nodes`, restart
ComfyUI, add **PromptWaffle > PromptWaffle Prompt** and wire its output to
where the prompt text goes.

The folder also holds **PromptWaffle Krea 2 Guide** and **PromptWaffle Depth**
(`krea2_guide.py`), used by the Comic Edit tab's Guide: a Krea 2 control
file from `loras` applied to the model, and a depth picture made with a
Depth Anything V2 model in Hugging Face form under `models/depth_anything`.

PromptWaffle sends changes to `POST /promptwaffle/prompt` at the ComfyUI
address set in its Generate panel.
