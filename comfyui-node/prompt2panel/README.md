# Prompt2Panel nodes for ComfyUI

**Prompt2Panel Prompt**: an optional prompt box for your own workflows. Wire
its `prompt` output to the text input that should get the prompt;
Prompt2Panel writes each panel's prompt into it before a run. The example
workflows in `workflows/comic` use it.

**Prompt2Panel Krea 2 Guide** and **Prompt2Panel Depth** (`krea2_guide.py`)
are used by the Edit tab's Guide, which adds them to its graph by itself: a
Krea 2 control file from `loras` applied to the model, and a depth picture
made with a Depth Anything V2 model in Hugging Face form under
`models/depth_anything`.

Install: run `install-comfyui-node.bat` from the repository folder, or put
(or link) this folder in ComfyUI's `custom_nodes`, then restart ComfyUI.
The main README shows where each node goes, with pictures.
