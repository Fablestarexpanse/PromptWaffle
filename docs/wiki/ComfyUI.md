# ComfyUI

Three ways to use a board's prompt in ComfyUI. All of them expect ComfyUI to be running; its address is set in the Generate panel (default `http://127.0.0.1:8188`). The light under that address is green when ComfyUI answers there and red when nothing does; it is checked every ten seconds.

## The PromptWaffle Prompt node

A ComfyUI node whose output is the prompt of the board you have open. It updates as you change the board and shows the prompt in the board's colours.

**Install**

1. Double-click `install-comfyui-node.bat` in the PromptWaffle folder.
2. Paste your ComfyUI folder when asked: the one that contains `custom_nodes`.
3. Restart ComfyUI.
4. Add **PromptWaffle > PromptWaffle Prompt** and connect its `prompt` output to where your prompt text goes, for example the `text` input of a CLIP Text Encode node.

By hand: copy `comfyui-node\promptwaffle` into ComfyUI's `custom_nodes` folder and restart ComfyUI. `update.bat` brings an installed node up to date.

## The Generate panel

While a run is going, the status line counts the sampler's steps as ComfyUI's own page does ("step 12 of 30 (40%)"); before the first step, while models load, it counts seconds. On the Prompts board the panel stays open on the right; only the Assistant takes its place there, and closing the Assistant brings it back. The toolbar has no Generate button. In the Workflow view, **Use for Generate** opens it with the workflow open there.

1. Pick a workflow in the **Workflow** list; its first line names the one in use:
   - Under each family (Krea 2, MOSS, Qwen Image 2.1, Flux 3 Klein, Anima, H3 Image, FIBO 2), every model ComfyUI has from it; picking one makes a plain text-to-image workflow for it.
   - Under **From ComfyUI**, **The workflow open in the Workflow view** (it does not have to be run first; if the Workflow view has not been opened yet, PromptWaffle opens it and waits for ComfyUI's editor to load) and **The workflow ComfyUI last ran**.
2. PromptWaffle says how many nodes it loaded. The workflow is kept until you load another, so do this again after changing it in ComfyUI. A workflow with partner nodes that run on a paid online service is not taken: PromptWaffle names those nodes, and you replace them in ComfyUI. If ComfyUI does not answer that question, PromptWaffle says so. Every run is checked again before it is sent: a run with a paid node is not sent, and neither is one when ComfyUI cannot be asked.
3. **Prompt goes to**: the text input that will receive the board's prompt. The PromptWaffle Prompt node is picked if the workflow has one; otherwise the text the sampler's positive input leads to. A text box that feeds the negative prompt is never picked by itself; if PromptWaffle finds no other, it asks you to pick one. Flux's and SD3's own text nodes get the prompt in each of their text boxes. SDXL's gets it in both boxes too, unless its second box (`text_l`) has words of its own, such as a style line: those are kept. Pick another if that is wrong.
4. **Seed for the next run** is the seed the next picture is made with; type one to choose it. **After each run** says what it does next: **Random** draws a new one, **Fixed** keeps it, **Incremental** adds 1, **Decremental** takes 1 away. Under the board **Width** and **Height**, seven aspect ratios and 1 to 6 megapixels set the size of the next render. On the Prompts board, **Workflow settings** below them (folded; click to open) shows every setting the workflow has (models, steps, CFG, sampler and the rest) and **Add a LoRA**; a change is kept with the workflow.
5. **Generate**. The panel shows the time while it runs and the pictures when it is done. Each picture is shown whole, whatever its shape; click it to see it full size. **Cancel** stops the run, also while it is still being sent.

Under each picture:

- **Give to a character** (the first button) puts it on a character you already have: choose the character and whether it is the **Profile picture** (the picture shown in the library) or one of its reference pictures: **In place of** one it has (listed by name), or **New reference picture** while it has fewer than four. Then **Save** (or **Replace**).
- **Reference** adds it to the open board as a reference image.
- **New character** opens Character Builder with it as a reference picture, in the first free image slot.
- **Snippet** saves the prompt that made it as one snippet.
- **Copy** copies that prompt.
- The **# number** is the seed that made it: click it to use that seed for the next run and hold it.
- **Remove** takes the picture out of the panel. The file ComfyUI saved stays in ComfyUI's output folder.

If ComfyUI refuses the workflow or stops with an error, the panel shows ComfyUI's message. A slow or missed answer while a run is waited for is asked again; the wait ends only when ComfyUI misses several in a row. If ComfyUI is restarted or its queue is cleared while a run waits, the panel says ComfyUI no longer has this run: press **Generate** again.

### What your workflow needs

| To | The workflow needs |
|---|---|
| Make a picture from the board | A text box for the prompt: a PromptWaffle Prompt node, a CLIP Text Encode node (also Flux's, SD3's and SDXL's), or a text node that feeds one. And a **Save Image** or **Preview Image** node, or the run makes no picture PromptWaffle can show. |
| Choose the seed | A number input named `seed` or `noise_seed`. Without one, ComfyUI may skip a run it has already made. |
| Set the size (board size) | An image size PromptWaffle can set, such as an Empty Latent Image's width and height. Without one, the picture comes out at the workflow's own size. |
| Any of these | Nodes that run on your own computer. Partner nodes that run on a paid online service are refused. |

## The Workflow view

The **Workflow** tab beside **Prompts** shows ComfyUI's own editor inside the PromptWaffle window. The library folds to a rail, and the board picker and the prompt stay on screen, so you can change boards and watch the PromptWaffle Prompt node follow. **Reload** reloads the editor. The editor stays on ComfyUI's own address; a link elsewhere is not followed. ComfyUI's **Export** downloads are let through.
