# Prompt2Panel

![Version](https://img.shields.io/badge/version-2.1.0-blue.svg)
![License](https://img.shields.io/badge/license-MIT-green.svg)
![Platform](https://img.shields.io/badge/platform-Windows-lightgrey.svg)

Prompt2Panel is a Windows desktop app for making comics with ComfyUI: a script becomes pages of panels, the panels get art from your own models, the art gets lettering, and the pages become a book.

![Prompt2Panel, a comic page with its panels and art](screenshots/v2-comic.png)

## Install

There is no installer; it runs from source. Install [Rust](https://rustup.rs) and [Git](https://git-scm.com), clone this repository, and double-click `launch.bat`. The first run builds the app. `update.bat` pulls the latest source and rebuilds. Prompt2Panel has no updater: it never looks for a new version or installs one by itself.

Your data lives in `%APPDATA%\prompt2panel\data`. The first time Prompt2Panel starts, it copies your comics, characters and styles from PromptWaffle's folder, if you have one; PromptWaffle's own folder is only read.

## How it works

A comic is made in tabs, left to right:

- **Start**: your comics (new, import a script, rename, delete), the page size for every page, book details and export.
- **Style Lab**: try a ComfyUI workflow, its settings and LoRAs on a test subject, and keep the look for the whole comic.
- **Characters**: build the cast from fields and reference pictures, and draw reference pictures in the comic's look.
- **Page**: lay out panels, put characters in them, describe each shot, and generate the art for the whole page or panel by panel.
- **Edit**: redraw, remove, extend or sharpen part of a render, or several areas at once, with whichever model your ComfyUI has (Krea 2, MOSS, Qwen, Flux, Anima, H3, FIBO 2) or one of your own edit workflows; keep answers as layers.
- **Lettering**: place balloons, captions and sound effects, style them (font, outline, opacity, blend), then draw them as placed or have an image-edit model letter them.
- **Final proof**: order, note and approve pages, then export the book as EPUB, CBZ, PDF or a folder of pictures.

The app opens with a short tour that points at each part of the window.

Scripts can be imported, written by the **Assistant** with a model on your own computer (LM Studio, Ollama, llama.cpp; off until you turn it on), or by an outside LLM with the skill in [`skills/prompt2panel-comic-script`](skills/prompt2panel-comic-script/SKILL.md). The Assistant can also work on a comic step by step: it proposes one step at a time (revise a shot, generate, redraw a panel, letter, check, approve) and runs each only when you press Go.

- **Workflow**: ComfyUI's own editor inside the Prompt2Panel window, to use the workflow open there for the art or the lettering.
- **Settings**: one dialog for the ComfyUI address, the Assistant, the page format of a new comic, the data folder and backups. Lights show whether ComfyUI and the model server answer.
- **Your data stays local**: plain JSON files, no account, no telemetry, backup to a ZIP.

![Characters tab](screenshots/v2-characters.png)

## ComfyUI

Prompt2Panel draws with your own ComfyUI, at `http://127.0.0.1:8188` unless you set another address in Settings.

1. Double-click `install-comfyui-node.bat`, paste your ComfyUI folder when asked, and restart ComfyUI. This installs the prompt box the bundled comic workflows use, and the nodes the Edit tab's **Guide** uses. Prompt2Panel needs no other node pack.
2. In **Style Lab**, pick a workflow (a bundled one, any model your ComfyUI has, or your own), make a test, and press **Use settings for comic**.

Details are in the [ComfyUI guide](docs/wiki/ComfyUI.md).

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

For developers: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) says what each crate and file is, and [docs/STATUS.md](docs/STATUS.md) says what is unfinished and what is known to be wrong. Old audits and design notes are in [docs/archive](docs/archive).

## Contributing

Pull requests are not being accepted yet while the app is still changing quickly. Bug reports and feature requests are welcome as [issues](https://github.com/Fablestarexpanse/Prompt2Panel-Studio/issues).

## Support

If Prompt2Panel is useful to you, star the repository or tell other creators about it.
