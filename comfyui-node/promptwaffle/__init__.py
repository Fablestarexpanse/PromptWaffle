"""PromptWaffle's nodes for ComfyUI: the prompt node here, the Krea 2
guide and depth nodes in krea2_guide.py.

PromptWaffle posts the board's prompt, as coloured sections, to
/promptwaffle/prompt whenever the board changes. That is passed on over
ComfyUI's own socket, and every "PromptWaffle Prompt" node in an open
editor redraws and takes the text. The node outputs the text as a STRING.
"""

from aiohttp import web
from server import PromptServer

# The last prompt PromptWaffle sent: {"text": str, "sections": [{"text", "color", "joined"}]}.
STATE = {"text": "", "sections": []}


@PromptServer.instance.routes.post("/promptwaffle/prompt")
async def set_prompt(request):
    try:
        data = await request.json()
        text = data["text"]
        sections = data["sections"]
        if not isinstance(text, str) or not isinstance(sections, list):
            raise ValueError
    except Exception:
        return web.json_response({"error": "expected {text, sections}"}, status=400)
    STATE["text"] = text
    STATE["sections"] = sections
    PromptServer.instance.send_sync("promptwaffle.prompt", STATE)
    return web.json_response({"ok": True})


@PromptServer.instance.routes.get("/promptwaffle/prompt")
async def get_prompt(request):
    return web.json_response(STATE)


class PromptWafflePrompt:
    @classmethod
    def INPUT_TYPES(cls):
        return {"required": {"text": ("STRING", {"multiline": True, "default": ""})}}

    RETURN_TYPES = ("STRING",)
    RETURN_NAMES = ("prompt",)
    FUNCTION = "run"
    CATEGORY = "PromptWaffle"
    DESCRIPTION = "The prompt of the board open in PromptWaffle, kept current as the board changes."

    def run(self, text):
        return (text,)


NODE_CLASS_MAPPINGS = {"PromptWafflePrompt": PromptWafflePrompt}
NODE_DISPLAY_NAME_MAPPINGS = {"PromptWafflePrompt": "PromptWaffle Prompt"}

# The guide and depth nodes use parts of ComfyUI that an older ComfyUI may
# not have; if they cannot load, the prompt node still does.
try:
    from . import krea2_guide
except Exception as error:
    print(f"[PromptWaffle] The Krea 2 guide and depth nodes could not load, so they are left out: {error}")
else:
    NODE_CLASS_MAPPINGS.update(krea2_guide.NODE_CLASS_MAPPINGS)
    NODE_DISPLAY_NAME_MAPPINGS.update(krea2_guide.NODE_DISPLAY_NAME_MAPPINGS)
WEB_DIRECTORY = "./web"
__all__ = ["NODE_CLASS_MAPPINGS", "NODE_DISPLAY_NAME_MAPPINGS", "WEB_DIRECTORY"]
