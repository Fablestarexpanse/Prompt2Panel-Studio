# ComfyUI

Prompt2Panel draws every picture with your own ComfyUI. Its address is set in **Settings** (default `http://127.0.0.1:8188`). The light beside that address is green when ComfyUI answers there and red when nothing does; it is checked every ten seconds.

## The nodes

`install-comfyui-node.bat` installs Prompt2Panel's own three nodes. The built-in workflows use only nodes that come with ComfyUI; Prompt2Panel's nodes are for your own workflows and for Edit's **Guide**. No other node pack is needed (of the example workflows in `workflows/comic`, the **Base** ones need nothing else; the others also need LoRA Manager and rgthree). The [README](https://github.com/Fablestarexpanse/Prompt2Panel-Studio#prompt2panels-comfyui-nodes) shows where each node goes, with pictures.

1. Double-click `install-comfyui-node.bat` in the Prompt2Panel folder.
2. Paste your ComfyUI folder when asked: the one that contains `custom_nodes`.
3. Restart ComfyUI.

In a Command Prompt, from the Prompt2Panel folder, with your own ComfyUI folder:

```cmd
install-comfyui-node.bat "C:\ComfyUI"
```

By hand: copy `comfyui-node\prompt2panel` into ComfyUI's `custom_nodes` folder and restart ComfyUI. `update.bat` brings installed nodes up to date.

- **Prompt2Panel Prompt**: an optional prompt box for your own workflows. Wire its `prompt` output to the text input that should get the prompt; Prompt2Panel writes each panel's prompt into it before a run and picks it as **Prompt goes to** first. The example workflows in `workflows/comic` use it.
- **Prompt2Panel Krea 2 Guide** and **Prompt2Panel Depth**, which the [Comic Edit](Comic-Edit) tab's **Guide** uses. Krea 2 Guide loads a Krea 2 control file from the `loras` folder (such as `depth-control-lora.safetensors` from Patil/Krea-2-depth-controlnet) and takes the model, VAE, the latent being sampled and a control picture; its MODEL output goes to the sampler. Depth makes a depth picture (near = white) with a Depth Anything V2 model kept in Hugging Face form under `models/depth_anything`.

## The Generate panel

Each comic draws with its own Style Lab settings (**Use settings for comic** in Style Lab). The Generate panel is for a workflow of your own: in the Workflow view, **Use for Generate** opens it with the workflow open there, and in Comic, steps that need it open it (such as **Choose another** for a workflow).

While a run is going, the status line counts the sampler's steps as ComfyUI's own page does ("step 12 of 30 (40%)"); before the first step, while models load, it counts seconds. This is the same in Page, Style Lab and Lettering.

1. Pick a workflow in the **Workflow** list, as in Style Lab; its first line names the one in use:
   - **Ideogram 4.6** and **Moss** come with Prompt2Panel. Their models must be in ComfyUI; a missing file is named.
   - Under each family (Krea 2, MOSS, Qwen Image 2.1, Flux 3 Klein, Anima, H3 Image, FIBO 2), every model ComfyUI has from it; picking one makes a plain text-to-image workflow for it, as Style Lab does.
   - **Saved styles** takes the workflow and settings of a style saved in Style Lab.
   - Under **From ComfyUI**, **The workflow open in the Workflow view** (it does not have to be run first; if the Workflow view has not been opened yet, Prompt2Panel opens it and waits for ComfyUI's editor to load) and **The workflow ComfyUI last ran**.
2. Prompt2Panel says how many nodes it loaded. The workflow is kept until you load another, so do this again after changing it in ComfyUI. A workflow with partner nodes that run on a paid online service is not taken: Prompt2Panel names those nodes, and you replace them in ComfyUI. If ComfyUI does not answer that question, Prompt2Panel says so. Every run is checked again before it is sent, whichever workflow it uses (also Style Lab and the Edit tab's workflows): a run with a paid node is not sent, and neither is one when ComfyUI cannot be asked.
3. **Prompt goes to**: the text input that will receive the panel's prompt. The Prompt2Panel Prompt node is picked if the workflow has one; otherwise the text the sampler's positive input leads to. A text box that feeds the negative prompt is never picked by itself; if Prompt2Panel finds no other, it asks you to pick one. Flux's and SD3's own text nodes get the prompt in each of their text boxes. SDXL's gets it in both boxes too, unless its second box (`text_l`) has words of its own, such as a style line: those are kept. Pick another if that is wrong.
4. **Seed for the next run** is the seed the next picture is made with; type one to choose it. **After each run** says what it does next: **Random** draws a new one, **Fixed** keeps it, **Incremental** adds 1, **Decremental** takes 1 away.

The pictures a run makes are shown in the panel, each whole, whatever its shape; click one to see it full size. Under each picture:

- **Give to a character** (the first button) puts it on a character you already have: choose the character and whether it is the **Profile picture** (the picture shown in the library and cast) or one of its reference pictures: **In place of** one it has (listed by name), or **New reference picture** while it has fewer than four. Then **Save** (or **Replace**).
- **New character** opens the Characters tab with it as a reference picture, in the first free image slot.
- **Copy** copies the prompt that made it.
- The **# number** is the seed that made it: click it to use that seed for the next run and hold it.
- **Remove** takes the picture out of the panel. The file ComfyUI saved stays in ComfyUI's output folder.

If ComfyUI refuses the workflow or stops with an error, Prompt2Panel shows ComfyUI's message. A slow or missed answer while a run is waited for is asked again; the wait ends only when ComfyUI misses several in a row. If ComfyUI is restarted or its queue is cleared while a run waits, Prompt2Panel says ComfyUI no longer has this run: start it again.

### What your workflow needs

| To | The workflow needs |
|---|---|
| Make a picture for a comic page | A text box for the prompt: a Prompt2Panel Prompt node, a CLIP Text Encode node (also Flux's, SD3's and SDXL's), or a text node that feeds one. And a **Save Image** or **Preview Image** node, or the run makes no picture Prompt2Panel can show. |
| Choose the seed | A number input named `seed` or `noise_seed`. Without one, ComfyUI may skip a run it has already made. |
| Set the size (a page's or a panel's size) | An image size Prompt2Panel can set, such as an Empty Latent Image's width and height. Without one, the picture comes out at the workflow's own size. |
| Comic lettering (**Use for Lettering**) | A **Load Image** node for the page and a text box for the edit prompt. |
| Any of these | Nodes that run on your own computer. Partner nodes that run on a paid online service are refused. |

## The Workflow view

**Workflow** on the rail shows ComfyUI's own editor inside the Prompt2Panel window. **Use for Generate** takes the workflow open there for the Generate panel, **Use for Lettering** takes it as the comic's lettering edit, and **Reload** reloads the editor. The editor stays on ComfyUI's own address; a link elsewhere is not followed. ComfyUI's **Export** downloads are let through.
