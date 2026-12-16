# Prompt2Panel nodes for ComfyUI

**PromptWaffle Prompt**: a prompt box. The bundled comic workflows
(`workflows/comic`) take their prompt from it, and Prompt2Panel writes each
panel's prompt into it before a run. It keeps its PromptWaffle name, because
saved workflows find it by that name.

**PromptWaffle Krea 2 Guide** and **PromptWaffle Depth** (`krea2_guide.py`)
are used by the Edit tab's Guide: a Krea 2 control file from `loras` applied
to the model, and a depth picture made with a Depth Anything V2 model in
Hugging Face form under `models/depth_anything`.

Install: run `install-comfyui-node.bat` from the repository folder, or put
(or link) this folder in ComfyUI's `custom_nodes`, then restart ComfyUI.
