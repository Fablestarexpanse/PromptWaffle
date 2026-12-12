"""PromptWaffle's Krea 2 guide nodes.

A Krea 2 control file (such as depth-control-lora.safetensors from
Patil/Krea-2-depth-controlnet) holds two things:

- "first.weight" [6144, 128] and "first.bias": a new input layer for the
  DiT. Each image token is the noisy latent's 64 values followed by the
  control latent's 64 values (checked against the base model: columns 0-63
  match its own 64-wide input layer, 64-127 are new).
- "blocks.N.<layer>.A" [rank, in] and ".B" [out, rank]: a LoRA on the 28
  blocks, with no alpha, so scale 1.

"PromptWaffle Krea 2 Guide" encodes the control picture with the model's
VAE at the size of the latent being sampled, puts the LoRA on the model
and swaps its input layer for one that adds the control tokens.
"PromptWaffle Depth" makes the depth picture (near = white) with a Depth
Anything V2 model in Hugging Face form, kept in models/depth_anything.
"""

import os

import torch
import torch.nn.functional as F

import comfy.ldm.common_dit
import comfy.lora
import comfy.model_management
import comfy.utils
import folder_paths

DEPTH_DIR = os.path.join(folder_paths.models_dir, "depth_anything")
folder_paths.add_model_folder_path("depth_anything", DEPTH_DIR)


class GuidedFirst(torch.nn.Module):
    """The DiT's input layer with control tokens added to the image tokens.

    The tensors are plain attributes, not parameters, so ComfyUI's weight
    loading leaves them alone; they are moved to the sampling device once.
    """

    def __init__(self, weight, bias, control):
        super().__init__()
        self.weight, self.bias, self.control = weight, bias, control
        self.cache = None

    def forward(self, img):
        key = (img.device, img.dtype)
        if self.cache is None or self.cache[0] != key:
            w = self.weight.to(*key)
            self.cache = (key, w[:, :64], w[:, 64:], self.bias.to(*key), self.control.to(*key))
        _, w_img, w_ctrl, bias, control = self.cache
        out = F.linear(img, w_img, bias)
        n = control.shape[1]
        if img.shape[1] >= n:
            # Image tokens come first; reference tokens after them get none.
            ctrl = comfy.utils.repeat_to_batch_size(control, img.shape[0])
            out[:, :n] = out[:, :n] + F.linear(ctrl, w_ctrl)
        return out


_loaded = {}


def _control_file(name):
    path = folder_paths.get_full_path_or_raise("loras", name)
    if _loaded.get("path") != path:
        _loaded.clear()
        _loaded.update(path=path, sd=comfy.utils.load_torch_file(path, safe_load=True))
    return _loaded["sd"]


class PromptWaffleKrea2Guide:
    @classmethod
    def INPUT_TYPES(cls):
        return {"required": {
            "model": ("MODEL",),
            "vae": ("VAE",),
            "latent": ("LATENT", {"tooltip": "The latent being sampled; the control picture is made its size."}),
            "control_image": ("IMAGE",),
            "control_file": (folder_paths.get_filename_list("loras"), {"tooltip": "A Krea 2 control file in the loras folder."}),
            "strength": ("FLOAT", {"default": 1.0, "min": 0.0, "max": 2.0, "step": 0.05}),
            "depth": ("BOOLEAN", {"default": True, "tooltip": "A depth picture: made grey and stretched to full range."}),
        }}

    RETURN_TYPES = ("MODEL",)
    FUNCTION = "run"
    CATEGORY = "PromptWaffle"
    DESCRIPTION = "Keeps the shape of a control picture (depth or lines) while Krea 2 draws."

    def run(self, model, vae, latent, control_image, control_file, strength, depth):
        sd = _control_file(control_file)
        weight, bias = sd.get("first.weight"), sd.get("first.bias")
        if weight is None or bias is None or weight.shape[1] != 128:
            raise ValueError(f"{control_file} is not a Krea 2 control file (no 128-wide first layer).")

        h, w = latent["samples"].shape[-2:]
        image = control_image[..., :3].movedim(-1, 1)
        image = comfy.utils.common_upscale(image, w * 8, h * 8, "bilinear", "disabled")
        if depth:
            grey = image.mean(dim=1, keepdim=True)
            low = grey.amin(dim=(2, 3), keepdim=True)
            high = grey.amax(dim=(2, 3), keepdim=True)
            image = ((grey - low) / (high - low).clamp(min=1e-6)).repeat(1, 3, 1, 1)
        encoded = vae.encode(image.movedim(1, -1))
        # The Qwen-Image VAE's latent format is shaped for video (B, C, T, H, W).
        if encoded.ndim == 4:
            encoded = encoded.unsqueeze(2)
        encoded = model.model.process_latent_in(encoded)[:, :, 0]
        encoded = comfy.ldm.common_dit.pad_to_patch_size(encoded, (2, 2))
        b, c, eh, ew = encoded.shape
        control = encoded.reshape(b, c, eh // 2, 2, ew // 2, 2).permute(0, 2, 4, 1, 3, 5).reshape(b, (eh // 2) * (ew // 2), c * 4)

        patched = model.clone()
        if strength > 0:
            lora = {}
            names = {}
            for key, tensor in sd.items():
                if key.startswith("blocks.") and key.endswith((".A", ".B")):
                    base = key[:-2]
                    lora[f"{base}.lora_{'down' if key.endswith('.A') else 'up'}.weight"] = tensor
                    names[base] = f"diffusion_model.{base}.weight"
            patches = comfy.lora.load_lora(lora, names)
            if not patched.add_patches(patches, strength):
                raise ValueError("The model took none of the control file's block weights. Is it Krea 2?")
        patched.add_object_patch("diffusion_model.first", GuidedFirst(weight.float(), bias.float(), control.float().cpu()))
        return (patched,)


_depth = {}


def _depth_models():
    if not os.path.isdir(DEPTH_DIR):
        return []
    return sorted(d for d in os.listdir(DEPTH_DIR) if os.path.isfile(os.path.join(DEPTH_DIR, d, "config.json")))


class PromptWaffleDepth:
    @classmethod
    def INPUT_TYPES(cls):
        return {"required": {
            "image": ("IMAGE",),
            "depth_model": (_depth_models(), {"tooltip": "A Depth Anything V2 folder in Hugging Face form, in models/depth_anything."}),
        }}

    RETURN_TYPES = ("IMAGE",)
    FUNCTION = "run"
    CATEGORY = "PromptWaffle"
    DESCRIPTION = "A depth picture of the image, near = white."

    def run(self, image, depth_model):
        from transformers import AutoImageProcessor, DepthAnythingForDepthEstimation

        folder = os.path.join(DEPTH_DIR, depth_model)
        device = comfy.model_management.get_torch_device()
        if _depth.get("folder") != folder:
            _depth.clear()
            _depth.update(folder=folder,
                          processor=AutoImageProcessor.from_pretrained(folder),
                          model=DepthAnythingForDepthEstimation.from_pretrained(folder).eval())
        model = _depth["model"].to(device)
        out = []
        with torch.no_grad():
            for picture in image:
                rgb = (picture[..., :3].clamp(0, 1) * 255).byte().cpu().numpy()
                inputs = _depth["processor"](images=rgb, return_tensors="pt").to(device)
                pred = model(**inputs).predicted_depth.unsqueeze(1).float()
                pred = F.interpolate(pred, size=picture.shape[:2], mode="bicubic", align_corners=False)[0, 0]
                pred = (pred - pred.min()) / (pred.max() - pred.min()).clamp(min=1e-6)
                out.append(pred.unsqueeze(-1).repeat(1, 1, 3).cpu())
        model.to("cpu")
        return (torch.stack(out),)


NODE_CLASS_MAPPINGS = {"PromptWaffleKrea2Guide": PromptWaffleKrea2Guide, "PromptWaffleDepth": PromptWaffleDepth}
NODE_DISPLAY_NAME_MAPPINGS = {"PromptWaffleKrea2Guide": "PromptWaffle Krea 2 Guide", "PromptWaffleDepth": "PromptWaffle Depth"}
