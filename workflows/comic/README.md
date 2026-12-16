# Prompt2Panel example comic workflows for ComfyUI

Prompt2Panel does not need these files: its own **Ideogram 4.6** and **Moss** workflows, and one for every model family, are built into the app and use only nodes that come with ComfyUI. These are the same ideas as ComfyUI graphs you can open, change and use with **Use for Generate** or **Use for Lettering** in the **Workflow** view.

| Workflow | In Prompt2Panel |
| --- | --- |
| [P2P_Comic_Moss_V1](P2P_Comic_Moss_V1.json) | **Use for Generate**; choose **Moss layout** for panel boxes or **Prose** for a plain prompt. |
| [P2P_Comic_Ideogram46_T2I_V1](P2P_Comic_Ideogram46_T2I_V1.json) | **Use for Generate**; choose **Prose**. |
| [P2P_Comic_Ideogram46_Edit_V1](P2P_Comic_Ideogram46_Edit_V1.json) | **Use for Lettering**: it is then used by **Letter with model** and **Remove text**. |

**P2P INPUT** is a **Prompt2Panel Prompt** node: the text box Prompt2Panel fills with each prompt. The canvas starts at 1024 × 1536; Prompt2Panel sets it to the page size. The seed controls drive each graph's sampler. Both Ideogram graphs start with Magic Prompt off.

**Nodes they need** besides ComfyUI's own:

- Prompt2Panel's nodes (`install-comfyui-node.bat` in the repository folder).
- [LoRA Manager](https://github.com/willmiao/ComfyUI-Lora-Manager): each graph has four LoRA stacks (style, detail, character, system), empty to start. Add LoRAs made for that workflow's model, and put trigger words in the prompt or the panel's description.
- The edit graph also uses [rgthree](https://github.com/rgthree/rgthree-comfy)'s group toggles.

For the edit graph, Image 1 is the page to change. For extra references, load files into Images 2–6 in ComfyUI and enable their groups in order. Then press **Use for Lettering** again and pick **P2P IMAGE – Image 1 / edit source** as the upload target. With all five extra groups bypassed, the single image input is picked by itself. The edit keeps Image 1's exact size.

A workflow made for PromptWaffle, with a PromptWaffle Prompt node, still works: Prompt2Panel takes the prompt in either node.
