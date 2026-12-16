"""Prompt2Panel's nodes for ComfyUI: the prompt box here, the Krea 2 guide
and depth nodes in krea2_guide.py.

The prompt box is where the bundled comic workflows (workflows/comic) take
their prompt: Prompt2Panel writes the panel's prompt into its `text` before
each run.

PromptWaffle's own pack, in custom_nodes/promptwaffle, has nodes of the
same kind under PromptWaffle names; the two packs can be installed side by
side, and Prompt2Panel takes a workflow with either prompt node.
"""

class Prompt2PanelPrompt:
    @classmethod
    def INPUT_TYPES(cls):
        return {"required": {"text": ("STRING", {"multiline": True, "default": ""})}}

    RETURN_TYPES = ("STRING",)
    RETURN_NAMES = ("prompt",)
    FUNCTION = "run"
    CATEGORY = "Prompt2Panel"
    DESCRIPTION = "A prompt box: Prompt2Panel writes each panel's prompt into it before a run."

    def run(self, text):
        return (text,)


NODE_CLASS_MAPPINGS = {"Prompt2PanelPrompt": Prompt2PanelPrompt}
NODE_DISPLAY_NAME_MAPPINGS = {"Prompt2PanelPrompt": "Prompt2Panel Prompt"}

# The guide and depth nodes use parts of ComfyUI that an older ComfyUI may
# not have; if they cannot load, the prompt node still does.
try:
    from . import krea2_guide
except Exception as error:
    print(f"[Prompt2Panel] The Krea 2 guide and depth nodes could not load, so they are left out: {error}")
else:
    NODE_CLASS_MAPPINGS.update(krea2_guide.NODE_CLASS_MAPPINGS)
    NODE_DISPLAY_NAME_MAPPINGS.update(krea2_guide.NODE_DISPLAY_NAME_MAPPINGS)
__all__ = ["NODE_CLASS_MAPPINGS", "NODE_DISPLAY_NAME_MAPPINGS"]
