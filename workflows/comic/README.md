# Prompt2Panel example comic workflows for ComfyUI

Prompt2Panel does not need these files: its own **Ideogram 4.6** and **Moss** workflows, and one for every model family, are built into the app and use only nodes that come with ComfyUI. These are the same ideas as ComfyUI graphs you can open, change and use with **Use for Generate** or **Use for Lettering** in the **Workflow** view.

| Workflow | Base (ComfyUI's own nodes) | In Prompt2Panel |
| --- | --- | --- |
| [P2P_Comic_Moss_V1](P2P_Comic_Moss_V1.json) | [P2P_Comic_Moss_Base_V1](P2P_Comic_Moss_Base_V1.json) | **Use for Generate**; choose **Moss layout** for panel boxes or **Prose** for a plain prompt. |
| [P2P_Comic_Ideogram46_T2I_V1](P2P_Comic_Ideogram46_T2I_V1.json) | [P2P_Comic_Ideogram46_T2I_Base_V1](P2P_Comic_Ideogram46_T2I_Base_V1.json) | **Use for Generate**; choose **Prose**. |
| [P2P_Comic_Ideogram46_Edit_V1](P2P_Comic_Ideogram46_Edit_V1.json) | [P2P_Comic_Ideogram46_Edit_Base_V1](P2P_Comic_Ideogram46_Edit_Base_V1.json) | **Use for Lettering**: it is then used by **Letter with model** and **Remove text**. |

**P2P INPUT** is a **Prompt2Panel Prompt** node: the text box Prompt2Panel fills with each prompt. The canvas starts at 1024 × 1536; Prompt2Panel sets it to the page size. The seed controls drive each graph's sampler. Both Ideogram graphs start with Magic Prompt off.

**Nodes they need** besides ComfyUI's own:

- Prompt2Panel's nodes (`install-comfyui-node.bat` in the repository folder).
- The **Base** graphs need nothing else. Their four LoRA groups (Style, Detail, Character, System) each hold two of ComfyUI's own LoRA loaders, bypassed to start: pick a LoRA file in one and press Ctrl+B on it to turn it on. Put its trigger words in the prompt or the panel's description.
- The other graphs use [LoRA Manager](https://github.com/willmiao/ComfyUI-Lora-Manager) for the same four stacks, empty to start, and the edit graph uses [rgthree](https://github.com/rgthree/rgthree-comfy)'s group toggles. Add LoRAs made for that workflow's model.

For the edit graph, Image 1 is the page to change. For extra references, load files into Images 2–6 in ComfyUI and enable their groups in order (in the Base graph, select a group and press Ctrl+B). Then press **Use for Lettering** again and pick **P2P IMAGE – Image 1 / edit source** as the upload target. With all five extra groups bypassed, the single image input is picked by itself. The edit keeps Image 1's exact size.

