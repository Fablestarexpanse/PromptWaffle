# PromptWaffle comic workflows for ComfyUI

Open a workflow in PromptWaffle’s **Workflow** tab. Use **Use for Generate** for either generation workflow. The Comic view’s **Workflow** readout shows which one is active.

| Workflow | PromptWaffle setup |
| --- | --- |
| [PW_Comic_Moss_V1](PW_Comic_Moss_V1.json) | Choose **Moss layout** for panel coordinates or **Prose** for a plain prompt. |
| [PW_Comic_Ideogram46_T2I_V1](PW_Comic_Ideogram46_T2I_V1.json) | Choose **Prose** for comic art. |
| [PW_Comic_Ideogram46_Edit_V1](PW_Comic_Ideogram46_Edit_V1.json) | Choose **Use for Lettering**. This makes the workflow available to **Letter with model** and **Clean art**. |

Board prompts work with both generation workflows. The generation canvas starts at 1024 × 1536. **PW INPUT** is the text field PromptWaffle fills. Its seed controls drive the sampler in each graph. Both Ideogram graphs start with Magic Prompt turned off.

Each graph has four LoRA Manager stacks for style, detail, character, and system. They start empty. Add LoRAs made for that workflow’s model. Enter any trigger words in the prompt or the relevant panel description.

For the edit graph, Image 1 is the page to change. For extra references, load files into Images 2–6 in ComfyUI and enable the corresponding groups in order. Then click **Use for Lettering** again and select **PW IMAGE – Image 1 / edit source** as PromptWaffle’s upload target. PromptWaffle supplies each new page to that input and carries through the saved reference selections. With all five extra groups bypassed, it selects the single image input automatically. The edit output retains Image 1’s exact dimensions.

These graphs use local models and the existing PromptWaffle ComfyUI node and LoRA Manager. The edit graph also uses rgthree’s group toggles.
