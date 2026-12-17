# Architecture

Prompt2Panel is a Windows desktop app written in Rust, for making comics with ComfyUI. The window is a WebView2 page drawn by [Dioxus](https://dioxuslabs.com) 0.7; there is no web server and no separate front-end build.

Characters are snippet-shaped JSON under `snippets/characters/`. Some element ids and class names the stylesheet uses (`board-container`, …) are older than their current use.

The app has no updater (the owner's decision): it never checks for, downloads or runs a new version; it only opens the releases page in the browser.

## Layout

```
rust/
  core/   crate prompt2panel-core, library name p2p_core. Data only: no UI, no window.
  app/    crate prompt2panel. The window, every view, all HTTP to ComfyUI and the model server.
snippets/characters/   the starter characters copied into a new data folder
comfyui-node/    Prompt2Panel's custom nodes for ComfyUI (prompt box, Krea 2 guide, depth), with its installer .bat
workflows/       ComfyUI graphs for comics, with a README
skills/          the comic-script format description, compiled into core
scripts/         make the icon and the starter characters
docs/wiki/       the user manual; the GitHub wiki is a copy of this folder
```

Run from source with `launch.bat` (or `cargo run -p prompt2panel` in `rust/`). Tests: `cargo test` in `rust/`, and `node --test rust/app/tests/comic-lettering.cjs` (both: `npm test`). To try the running app as a person would, see the head of `rust/app/tests/person.mjs`.

User data is always in `%APPDATA%\prompt2panel\data`, also when run from source. `--user-data-dir=<folder>` points the app at another folder; use that for any experiment.

## `rust/core` (p2p_core)

Rule: nothing here knows about the UI. Everything takes the data folder as a `&Path` and is tested in `rust/core/tests/`.

| File | What it holds |
|---|---|
| `paths.rs` | Where the data folder is; seeding the starter characters |
| `store.rs` | The safe file write most writers use (temp file, flushed to disk, renamed); holding writes during a restore; setting a damaged file aside; the one-copy-per-library lock |
| `state.rs` | `app-state.json`: the tour flag, the Settings dialog's choices, pane widths, small settings |
| `images.rs` | Picture file types and MIME types; a picture made small enough to send to a model |
| `characters.rs` | Characters: their files under `snippets/characters/`, pictures, @ names |
| `style_library.rs` | Saved styles |
| `backup.rs` | Backup ZIP: write, restore, verify |
| `comfy.rs` | ComfyUI workflows in API format: find the prompt, seed, size and output nodes and set them; the Generate panel's settings |
| `assistant.rs` | Talking to an OpenAI-format model server; settings; the script rules |
| `comic.rs` | **The comic model**: page, layout, panels, lettering, renders, approval, page formats, the trash, the page prompt |
| `comic_projects.rs` | More than one comic in a library (`comics/projects/<id>/`) |
| `comic_script.rs` | Plain-text comic script to pages, and back |
| `comic_styles.rs` | Saved lettering styles |
| `comic_book.rs` | Final proof and export: EPUB, CBZ, PDF, image folder |

Comic words, as the code uses them:

- **comic** (also "project"): one book's pages. The first lives in `comics/`, the others in `comics/projects/<id>/comics/`.
- **page**: one sheet, a JSON file in `comics/pages/`. Holds its **layout** (panels and their boxes), each panel's shot text and lettering, its cast and its chapter title.
- **render**: one picture of a page, in `comics/renders/<page id>/<number>/`. Its `output` says what made it: art, lettered, image edit, imported…
- **preferred render**: the one the book uses. **Approved** means the owner signed that render off and the page has not changed since.
- **book**: the details written into an export (title, author, language…), stored in `comics/comic.json`.

## `rust/app`

One file per view. State shared between views is one struct of signals, `Ui`, in `ui.rs`.

| File | What it draws |
|---|---|
| `main.rs` | Start-up, the window and its rail, serving pictures to the page |
| `ui.rs`, `dialogs.rs` | Shared state; modals and toasts |
| `menus.rs` | The app menu |
| `images.rs` | Pictures as data URLs; the full-size picture viewer |
| `icons.rs` | The Feather icons, drawn as inline SVG |
| `settings.rs` | The Settings dialog |
| `characters.rs` | The Characters tab |
| `style_library.rs` | Saved styles: browse, use, rename, import, export |
| `generate.rs` | The Generate panel, every ComfyUI request, the embedded ComfyUI editor (Workflow view) |
| `assistant.rs` | The Assistant panel |
| `comic.rs` | The Comic view. `ComicWorkspace` (about 520 lines) holds the state and lays out its parts, each its own component: `ComicMenu`, `ComicPageRail` (pages rail), `ComicHeader` (above the canvas), `ComicStage` (the page and its panels), `ComicRenderStrip` (renders strip), the inspector's `ComicPanelTab`, `ComicPageTab` and `ComicOutputTab`, and `ComicGenerateFooter`. `PageStore` keeps the open page and saves it. Also Style Lab, the lettering list and the comic trash |
| `style_workflow.rs` | Style Lab: a ComfyUI workflow's settings and LoRAs for the comic |
| `comic_edit.rs`, `edit_models.rs` | The Edit tab (select part of a take and change it; canvas work in `assets/comic_edit.js`); the model families Edit can redraw with |
| `comic_lettering.rs` | The Place lettering tools |
| `comic_production.rs` | Import script and Import images dialogs |
| `comic_proof.rs` | Final proof and Export book |
| `tutorial.rs` | The tour, the shortcuts list, and the page-wide keyboard handler (the `KEYS` JavaScript string) |
| `backup.rs` | Back up / Restore / Verify |

JavaScript is kept small and lives in two places: strings passed to `document::eval` inside the Rust files (keyboard handling, tour placement, dialog open/close), `assets/comic_edit.js` (the Edit tab's canvas), and `assets/comic_lettering.js` (dragging and drawing lettering on a page; tests in `rust/app/tests/comic-lettering.cjs`, run with `node`, not by `cargo test`).

All styling is one file, `assets/style.css`. The board's rules were swept out with the board; a selector whose class or id no source file names is dead.

## Where to look first

- Why something is the way it is: `git log` (commit messages say why), then `docs/LOG.md` (decisions and findings, newest first).
- What is unfinished, known problems and open items: `docs/STATUS.md`.
