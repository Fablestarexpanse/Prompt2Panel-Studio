# Prompt2Panel

![Version](https://img.shields.io/badge/version-1.0.0-blue.svg)
![License](https://img.shields.io/badge/license-MIT-green.svg)
![Platform](https://img.shields.io/badge/platform-Windows-lightgrey.svg)

Prompt2Panel is a Windows desktop app for making comics with ComfyUI: a script becomes pages of panels, the panels get art from your own models, the art gets lettering, and the pages become a book.

![Prompt2Panel, a comic page with its panels and art](screenshots/v2-comic.png)

## Install

There is no installer; it runs from source. Install [Rust](https://rustup.rs) and [Git](https://git-scm.com), clone this repository, and double-click `launch.bat`. The first run builds the app, which takes a few minutes. `update.bat` pulls the latest source and rebuilds. Prompt2Panel has no updater: it never looks for a new version or installs one by itself.

Or in a Command Prompt (`cmd`). Skip the first line if Git and Rust are already installed, and open a new Command Prompt after it so `git` and `cargo` are found:

```cmd
winget install --id Git.Git -e && winget install --id Rustlang.Rustup -e
git clone https://github.com/Fablestarexpanse/Prompt2Panel-Studio.git
cd Prompt2Panel-Studio
launch.bat
```

To update later, close Prompt2Panel, then in that folder:

```cmd
update.bat
```

If the build mentions `link.exe` or MSVC, install the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++**, then run `launch.bat` again.

Your data lives in `%APPDATA%\prompt2panel\data`. The first start puts four starter characters there.

## How it works

A comic is made in tabs, left to right:

- **Start**: your comics (new, import a script, rename, delete), the page size for every page, book details and export.
- **Style Lab**: try a ComfyUI workflow, its settings and LoRAs on a test subject, and keep the look for the whole comic.
- **Characters**: build the cast from fields and reference pictures, and draw reference pictures in the comic's look.
- **Page**: lay out panels, put characters in them, describe each shot, and generate the art for the whole page or panel by panel.
- **Edit**: redraw, remove, extend or sharpen part of a render, or several areas at once, with whichever model your ComfyUI has (Krea 2, MOSS, Qwen, Flux, Anima, H3, FIBO 2) or one of your own edit workflows; keep answers as layers.
- **Lettering**: place balloons, captions and sound effects, style them (font, outline, opacity, blend), then draw them as placed or have an image-edit model letter them.
- **Final proof**: order, note and approve pages, then export the book as EPUB, CBZ, PDF or a folder of pictures.

The app opens with a short tour that points at each part of the window, step by step. The wiki's [Your First Comic](https://github.com/Fablestarexpanse/Prompt2Panel-Studio/wiki/Your-First-Comic) makes a whole comic with a picture of every step.

Scripts can be imported, written by the **Assistant** with a model on your own computer (LM Studio, Ollama, llama.cpp; off until you turn it on), or by an outside LLM with the skill in [`skills/prompt2panel-comic-script`](skills/prompt2panel-comic-script/SKILL.md). The Assistant can also work on a comic step by step: it proposes one step at a time (revise a shot, generate, redraw a panel, letter, check, approve) and runs each only when you press Go.

- **Workflow**: ComfyUI's own editor inside the Prompt2Panel window, to use the workflow open there for the art or the lettering.
- **Settings**: one dialog for the ComfyUI address, the Assistant, the page format of a new comic, text size, a light or dark theme, time limits for runs and answers, the data folder (which can be moved) and backups. Lights show whether ComfyUI and the model server answer.
- **Your data stays local**: plain JSON files, no account, no telemetry, backup to a ZIP.

![Characters tab](screenshots/v2-characters.png)

## ComfyUI

Prompt2Panel draws with your own ComfyUI, at `http://127.0.0.1:8188` unless you set another address in Settings.

1. Install Prompt2Panel's ComfyUI nodes (below) and restart ComfyUI.
2. In **Style Lab**, pick a workflow (a built-in one, any model your ComfyUI has, or your own), make a test, and press **Use settings for comic**.

Details are in the [ComfyUI guide](docs/wiki/ComfyUI.md).

### Prompt2Panel's ComfyUI nodes

Prompt2Panel's built-in workflows use only nodes that come with ComfyUI. Its own three nodes are for your own workflows and for the Edit tab's **Guide**. No other node pack is needed.

**Install**

1. Double-click `install-comfyui-node.bat` in the Prompt2Panel folder.
2. Paste your ComfyUI folder when asked: the one that holds `custom_nodes`. The nodes are copied to `custom_nodes\prompt2panel`.
3. Restart ComfyUI.

In a Command Prompt, from the Prompt2Panel folder, with your own ComfyUI folder:

```cmd
install-comfyui-node.bat "C:\ComfyUI"
```

By hand: copy `comfyui-node\prompt2panel` into ComfyUI's `custom_nodes` folder and restart ComfyUI. `update.bat` copies the nodes again after an update.

To check, double-click an empty spot of the ComfyUI canvas and type **Prompt2Panel**: the three nodes are listed.

![Installing Prompt2Panel's three ComfyUI nodes](screenshots/comfyui-nodes-installed.png)

**Prompt2Panel Prompt: in your own workflow**

Optional. Without it, Prompt2Panel writes the prompt into the text of the CLIP Text Encode that feeds the sampler's positive input. Add it when a workflow has several text boxes and you want to say which one gets the prompt: its `prompt` output goes to that text input. Prompt2Panel always picks this node first.

![Where Prompt2Panel Prompt goes in a workflow](screenshots/comfyui-prompt-node.png)

Turn a CLIP Text Encode's `text` box into an input by dragging the `prompt` wire onto it. Use the workflow in Prompt2Panel from **Style Lab** or the **Workflow** view; **Prompt goes to** then shows the Prompt2Panel Prompt node.

**Prompt2Panel Krea 2 Guide and Prompt2Panel Depth: for Guide in the Edit tab**

You do not wire these yourself: when you use **Guide** (Krea 2 only), Edit adds them to its own graph. They need two downloads:

- `depth-control-lora.safetensors` from [Patil/Krea-2-depth-controlnet](https://huggingface.co/Patil/Krea-2-depth-controlnet), in ComfyUI's `models/loras`.
- A Depth Anything V2 model in Hugging Face form, such as [depth-anything/Depth-Anything-V2-Large-hf](https://huggingface.co/depth-anything/Depth-Anything-V2-Large-hf), as a folder in `models/depth_anything` (create the folder).

The graph Edit builds, for reference (a Load Image of your selection feeds both VAE Encode and Depth):

![Where Prompt2Panel Krea 2 Guide and Depth go](screenshots/comfyui-guide-nodes.png)

**Example workflows** in `workflows/comic` use Prompt2Panel Prompt too. Each comes twice: a **Base** version with only ComfyUI's own nodes, and one that also needs [LoRA Manager](https://github.com/willmiao/ComfyUI-Lora-Manager) and, for the edit graph, [rgthree](https://github.com/rgthree/rgthree-comfy). See [their README](workflows/comic/README.md).

## User guide

- [Getting Started](docs/wiki/Getting-Started.md)
- [Comic Pages](docs/wiki/Comic-Pages.md)
- [Characters](docs/wiki/Character-Builder.md)
- [Comic Edit](docs/wiki/Comic-Edit.md)
- [Assistant](docs/wiki/Assistant.md)
- [ComfyUI](docs/wiki/ComfyUI.md)
- [Keyboard Shortcuts](docs/wiki/Keyboard-Shortcuts.md)
- [Data and Backup](docs/wiki/Data-and-Backup.md)

## Building

```bash
cargo run --release --manifest-path rust/Cargo.toml -p prompt2panel   # run
npm test                                                              # cargo test + lettering JS tests
```

You need Rust 1.89 or newer (stable, MSVC toolchain with the Visual Studio C++ build tools) and the WebView2 runtime that Windows 11 already has. `update.bat` also needs Git. Node is needed only for `npm test`.

Windows only for now; macOS and Linux builds have not been tried. Every change is in [CHANGELOG.md](CHANGELOG.md).

For developers: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) says what each crate and file is, and [docs/STATUS.md](docs/STATUS.md) says what is unfinished and what is known to be wrong.

## Contributing

Pull requests are not being accepted yet while the app is still changing quickly. Bug reports and feature requests are welcome as [issues](https://github.com/Fablestarexpanse/Prompt2Panel-Studio/issues).

## Support

If Prompt2Panel is useful to you, star the repository or tell other creators about it.
