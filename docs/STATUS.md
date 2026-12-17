# Status

Where the project stands, for someone picking it up. Keep this file short and current; decisions and findings go in `docs/LOG.md`, the why of each change in its commit message.

## Where it is

- Version **1.0.0** (owner, 2026-12-15), not yet released. It runs from source with `launch.bat` and is updated with `update.bat`.
- Everything is on `main` (pull requests #1-#14). New work goes on a branch off `main`; GitHub deletes a branch once its pull request is merged.
- **There is no updater** (owner's decision): the app never checks for, downloads or runs a new version.
- **No exe installer** until the owner asks for one.

## Not tried by hand

Each of these passes its unit tests, or was driven by script, but nobody has done it at the screen:

- Run by script on 2026-12-17 and passed, in a test copy: Letter with model and Approve with a lettering layer hidden; Try again after a failed step; the Style Lab link on a step card; Move data folder through the Windows folder picker, and Use the default folder. The Light theme was looked at on every Comic tab at 1920 wide. Still not looked at: a window of 1280 wide or less with the changes of 2026-12-17 (only the Edit tool list was), and the restart after a folder change in a build without the test's debugging port.
- Design review changes of 2026-12-17 (one row of tools over the page, Final proof with Export first, Settings with a section list and folded model lists, Lettering list icons, Edit tools as a named list, the Art card in grey): clicked through by script in a test copy at 1920 wide, with the Assistant panel open, and at text size Larger; the Edit list also at 1280 and 1150 wide and in the Light theme. Not looked at: the Light theme on the other four, a window under 760 wide (Settings hides its section list there), a server with no model chosen.
- Restore and Verify backup in Settings; backup and restore of a comic with imported pictures.
- Script import and export with a `Chapter:` line; a chaptered EPUB in a real e-reader; `epubcheck` on any EPUB.
- Trash: deleting and putting back a render, a saved layout, a whole comic; Empty trash; a refused Put back.
- Generate all pages: a run that fails mid-batch; Moss mode; a page that is left out.
- Right-to-left pages: script import with `Reading:`, model lettering, Moss layout.
- Page formats: Moss layout on strip and tall pages; a book mixing page sizes exported.
- Comic shortcuts: Ctrl+Shift+N, Delete, Ctrl+Enter, Ctrl+Shift+Enter.
- The tour (13 steps since PR #7) on a small window, and started from Final proof.
- Assistant: a real vision model; a hosted API with a key; "unload before Generate".
- The embedded ComfyUI editor stepping aside for native dialogs.
- Comic Edit: most tools driven by script only. Guide's Depth was run for real; Lines never (no Krea 2 lines control file exists). Reference: Character… and File… never run.

## Known problems

- Assistant, step by step: notes a model writes before its answer in plain prose ("The user wants...", "Wait, ...") are now dropped by a word-based rule, checked on saved answers but not yet seen live. With "unload after every answer" on, the first answer after an art run waits for the model to load again: 29-60 s measured on 2026-12-16 (the 7 minutes seen once on 2026-12-15 did not come back).
- Panel art: Krea 2 does not always follow an extreme expression in the shot (a "scream" came back calm, four tries of four).

- `cargo audit` lists five warnings, none a vulnerability, all in crates the UI toolkit brings in (fxhash, paste and proc-macro-error unmaintained; glib and rand 0.7 unsound).
- Status lights: only the toolbar lights were seen working; the panel wording, the Workflow bar and a lost run were not tried.

## Planned, not started

- One export path.
- Covers, spreads, bleed.
- Split `rust/app/src/comic.rs`.

## Housekeeping

- The GitHub wiki mirrors `docs/wiki/`. `docs/wiki/` is the source: after changing a page there, copy the folder into a clone of `Prompt2Panel-Studio.wiki.git` and push.
- There is no CI.

## Working rules

- Never experiment on the real library in `%APPDATA%`; start the app with `--user-data-dir=<a throwaway folder>`.
- A visual change is shown (screenshot) before it is committed.
- README, CHANGELOG and `docs/wiki/` are updated in the same push as the change.
- Commit messages say why, and what the app now refuses that it did not before.
- Partner/API nodes in ComfyUI cost money per run; the built-in Ideogram 4.6 and Moss graphs run locally and are free.
