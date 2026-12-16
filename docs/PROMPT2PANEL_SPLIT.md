# Prompt2Panel: turning PromptWaffle into a comic-only app

Written 2026-12-15 from branch `redesign` at `9c6fb0e`. A study only: no code was changed. Line counts are `wc -l` at that commit.

**Started 2026-12-15 (owner: "Start moving it").** Work happens in the new repository on branch `move`, which first brought in PromptWaffle's `redesign` (its PR #130, not yet merged there). Progress: every step of section 5 is done (steps 2–8 and 10 on 2026-12-15, owner: "Keep going till fully cleaned and converted"); also the Characters tab and one top row (docs/LAYOUT_AUDIT_P2P.md). Q3, Q4 and Q5 were decided along the way (section 6). Version (Q6): 1.0.0.

## The owner's decision (2026-12-15)

The first version of this study planned two apps: PromptWaffle keeping the board, and a new Prompt2Panel. The owner ruled that out: **the board is retired**. There will be one app, Prompt2Panel, which is today's Comic view. The board, the snippet sidebar, Wildcard Studio, Live and the board's Generate panel are **deleted, not split out**. Section 2 keeps the old options for the record only.

## In short

- This is far less work than a split. There is no second app, no shared crates and no data shared between two running apps. The work is **delete the board code, then rename what is left**. It moves to **a new repository of its own** (decided 2026-12-15; the existing `Prompt2panel` repository is the website), carrying the history. The Cargo workspace (`core` + `app`) stays the same inside it.
- **About 8,000 lines go**: ~5,500 in the app crate, ~2,300 in core and ~2,000 of board tests. **About 15,000 comic lines stay as they are.** The mixed files (`generate.rs`, `assistant.rs`, `settings.rs`, `tutorial.rs`, `ui.rs`, `main.rs`, `board_markup.rs`) lose their board halves.
- The comic code hardly touches the board. It uses `board::write_clipboard` (a 10-line helper that moves to a shared module) and `ui.tree.read()` as a re-read trigger for characters (`comic.rs:3524`).
- **Data is copied, never moved** (decided 2026-12-15). On first start, Prompt2Panel copies comics, characters, styles, ComfyUI and Assistant settings from `%APPDATA%\promptwaffle\data\prompt-waffle` into `%APPDATA%\prompt2panel`. The old folder, with its boards, snippets and wildcards, is left untouched, so PromptWaffle 2.1.0 still works on it.
- About 10 PR-sized steps (section 5). Each one leaves the app building and `cargo test --workspace` and `node rust/app/tests/comic-lettering.cjs` passing.

---

## 1. Dependency map

### 1.1 Comic code: stays, unchanged

**App** (≈10,800 lines): `comic.rs` 5053, `comic_edit.rs` 3352, `comic_lettering.rs` 691, `comic_production.rs` 500, `comic_proof.rs` 372, `edit_models.rs` 258, `style_library.rs` 170, `style_workflow.rs` 425.
**Core** (≈4,700): `comic.rs` 2949, `comic_book.rs` 552, `comic_script.rs` 687, `comic_projects.rs` 170, `comic_styles.rs` 137, `style_library.rs` 232.
**Assets**: `comic_edit.js`, `comic_lettering.js`, `splits.js`, the bundled workflows (`moss_art`, `ideogram46_art`, `ideogram46_lettering`, `fibo2_edit`, `sam3_select`) and the comic fonts.
**Tests**: core `comic.rs`, `comic_production.rs`, `comic_projects.rs`, `page_stress.rs`, `style_library.rs`, `edit_workflow.rs`; app `comic-lettering.cjs`.

### 1.2 Shared code: stays, loses its board half

| File | Keeps | Loses |
|---|---|---|
| `app/src/generate.rs` (2542) | ComfyUI client (`agent`, `get_json`, `post_json`, `upload_bytes`, `StepWatch`), `resolve_models`, paid-node refusal, seeds, `queue_prompt`, every comic run (l.~640-1555), `LetteringSettings`, `WorkflowFrame` / `open_editor` | `GeneratePanel` (l.1586), `BoardSizePresets`, `generate_board` (l.942), `use_prompt_feed` (l.2286), `set_board_size`/`set_board_dimension`, `AssignShotImage`/`as_reference`/`as_character` (if only the panel uses them), the board parts of `ViewSwitch` (l.2226). About 600-700 lines |
| `app/src/assistant.rs` (1622) | servers, chat, unload, comic work (`follow_comic`, script import, Show it the page), the Comic picker | `ask_about_card`, the board prompt read at l.787, `add_to_board`/`set_card_text` replies, the prompt tasks (see Q5) |
| `core/src/assistant.rs` (999) | chat, script rules, `comic_script_instructions` | maybe the seeded prompt tasks (`improve-prompt.md`, `shorten-prompt.md`, `tags-to-prose.md`, l.252-254) |
| `app/src/characters.rs` (1097) | the whole Character Builder | the "Add to board" button (`crate::board::add_to_board`) |
| `app/src/settings.rs` (338) | ComfyUI, Assistant, Comic, Library/Backup sections | the board tour button and any board-only choices |
| `app/src/tutorial.rs` (573) | `COMIC_STEPS` becomes the only tour | `STEPS` and `assets/tutorial-steps.json` (13 board steps); its calls to `board::click/undo/redo` |
| `app/src/ui.rs` (761) | `data`, `modal`, `toasts`, `gen`, `assistant`, `builder`, `open_comic`, comic signals, `workflow_view` | `boards`, `active_board_id`, `tree`*, `selection`, `card_els`, `board_el`, `drag`, `gesture`, `merged`, `picker`, `studio`, `live`, `history`/`future`/`baseline`, sort/search/expand fields; `Modal`/`Pending` board variants |
| `app/src/main.rs` (607) + `board_markup.rs` (263) | window, fonts, the layout around `ComicView` | sidebar, board header, board canvas, `ViewSwitch` Board button |
| `app/src/images.rs` (488), `dialogs.rs` (755) | image viewer, confirm dialogs | `board::save`, board-image handling, delete/clear-board dialogs |
| `core/src/comfy.rs` (1126) | everything comic | `feed` (l.43) and its use of `board::compiled_text`: the board's prompt feed to the node |
| `core/src/store.rs` (781) | `Store::lock`, `write_json`, `resolve` (characters are written through it), `set_aside` | snippet and board reading once nothing calls it; its `wildcards::file_safe` use (l.468) moves into `store` |
| `core/src/backup.rs` (327) | backup of `comics`, `comfyui`, `assistant`, `style-library`, `snippets/characters` | `boards`, `wildcards`, `profiles` in `FOLDERS`; the Electron-library import counts for boards |

\* `ui.tree` only exists so the comic re-reads characters (`comic.rs:3524`). Replace it with a `characters_rev` counter that the Character Builder bumps when it saves.

### 1.3 Board code: deleted

App: `board.rs` 2079, `sidebar.rs` 912, `menus.rs` 385 (the app menu's non-board entries move to the Comic view's ⋯ menu), `wildcards.rs` 744, `live.rs` 511 (plus `assets/image-viewer.html` if only Live uses it), and app `backup.rs` 249 (its board-import parts). Core: `board.rs` 1364, `tree.rs` 262, `wildcards.rs` 480, `color.rs` 146, `model.rs` 77 (check what `store` still needs from it), `txt.rs` 53. Board tests: core `board_actions`, `boards`, `colors`, `links`, `moves`, `sidebar_state`, `wildcards`, and the board parts of `data` and `images` (≈2,000 lines).

Bundled seed data: `paths::SEED_FOLDERS` (`snippets`, `boards`, `profiles`, `wildcards`) shrinks to what the comic needs: probably only `snippets/characters` examples, if there are any.

### 1.4 The ComfyUI node pack (`comfyui-node/promptwaffle`)

`PromptWafflePrompt` and the `/promptwaffle/prompt` route (`__init__.py:5-53`) exist only to feed the board's prompt into a workflow, so they lose their purpose. `PromptWaffleKrea2Guide` and `PromptWaffleDepth` (`krea2_guide.py`) are used by Edit and stay. Removing the Prompt node breaks any of the user's own ComfyUI workflows that still contain it, which is Q4.

---

## 2. The old split options (for the record)

(a) Two apps in one workspace with shared crates, (b) a separate repository, (c) one codebase with feature flags. All three assumed the board stays as its own app. That is now ruled out, so none of them applies. What remains is like (a) without the second app: one workspace, `core` + `app`, renamed.

---

## 2b. Repository (decided 2026-12-15)

The program gets **its own new git repository**. It is not this one, and it is not the existing `Prompt2panel` repository, which holds the website.

- **How:** create the empty GitHub repository, then push this repository's `main` to it as its first content. In a fresh clone: `git remote add p2p <url>`, then `git push p2p main`, plus the tags if wanted. That carries all history, so `git blame` and the PR numbers in commit messages still lead back to the work. Then clone the new repository into its own folder (for example `F:\Cursor Projects\Prompt2Panel`) and do every step of section 5 there.
- **What goes with it:** `rust/`, `comfyui-node/` (with its install `.bat`), `skills/promptwaffle-comic-script` (rename it to match), `docs/` (with the wiki), `launch.bat`, `update.bat`, `.gitignore`, and `README.md`/`CHANGELOG.md` (rewritten in step 10). The Electron leftovers and `docs/archive` can be dropped in the new repository.
- **`update.bat`** does a `git pull`, so in the new folder it pulls from the new repository on its own. Nothing to change beyond names.
- **The GitHub wiki** is per repository. The new repository gets its own wiki, filled from its `docs/wiki` (the same copy-the-whole-folder routine as now).
- **PromptWaffle** stays where it is as the last version with the board. Whether to archive it on GitHub is a question for the owner (Q1b).
- **Local memory and notes** for Claude sessions are kept per project folder, so the new folder starts without them. Copy the relevant memory files across when the work starts.

## 3. Data

Today: `paths::user_data_dir` = `%APPDATA%\promptwaffle`, `data_dir` = `…\data\prompt-waffle`.

| Under `data\prompt-waffle` | After |
|---|---|
| `comics\` (Original comic at the root, others in `comics\projects\<id>`), `comics\assistant-chat*`, `style-library\`, `style-lab\` | used as now |
| `comfyui\`, `assistant\` | used as now (the board feed's keys are ignored) |
| `snippets\characters\` + `images\` | used as now (see Q3) |
| `snippets\` (everything else), `boards\`, `wildcards\`, `profiles\` | **left on disk, not read, never deleted** |
| `app-state.json` | keeps `layout`, `settings.comicPageFormat`, the comic tour flag; old sidebar keys are ignored |
| `promptwaffle.lock` | kept (only one app now, so nothing to change) |

**Decided 2026-12-15: copy into a new folder, `%APPDATA%\prompt2panel`.** It is still AppData userData, as the standing rule requires. Only the name changes.

How the copy works:

- **Where:** `paths::user_data_dir` (`paths.rs:14`) joins `"prompt2panel"` instead of `"promptwaffle"`. `data_dir` (`paths.rs:25`) becomes `<userData>\data` (suggested), dropping the `prompt-waffle` part. A new `paths::copy_from_promptwaffle(new_user_data)` runs in `main.rs` before `Store::lock`.
- **When:** only if the new data folder does not exist and `%APPDATA%\promptwaffle\data\prompt-waffle` does. It does not run when `--user-data-dir` is given (tests, test copies of the data).
- **What:** `comics`, `style-library`, `style-lab`, `comfyui`, `assistant`, `snippets\characters` (with `images`) and `app-state.json`. Not copied: `boards`, `wildcards`, `profiles`, the rest of `snippets`, `promptwaffle.lock`, and backups.
- **Safely:**
  - Before copying, take the old folder's `promptwaffle.lock` with `Store::lock`. If PromptWaffle 2.1.0 is open, stop and say "Close PromptWaffle, then start Prompt2Panel again"; copying while it writes could copy half-saved files.
  - Copy into `data.copying` with the existing `paths::copy_dir` (`paths.rs:52`), then rename it to `data` in one step, so a crash mid-copy leaves no half folder behind and the next start tries again.
  - Write `copied-from.txt` (old path, date) into the new folder.
- **Never** move or delete the old folder. PromptWaffle 2.1.0 keeps working on it, and nothing the user made is lost.
- **After the copy, the two folders go their own ways.** A comic changed in old PromptWaffle later is not copied again. The Data-and-Backup wiki page says so.
- **Test:** a core test with a temp folder covers four cases: copied once, not copied when the new folder exists, refused while the old lock is held, and a half copy (`data.copying` left behind) retried.
- **Paths inside the files:** checked 2026-12-15, and nothing needs rewriting. Characters store relative paths (`snippets/characters/...`, `core/characters.rs:426`). In the owner's real data folder, no `.json` under `comics`, `snippets\characters`, `comfyui` or `assistant` contains `C:\Users…` or `promptwaffle\data`.
- **`exports\`** also exists in the real folder. Whether to copy it is open (Q8).

---

## 4. What the app loses, keeps and needs

**Loses (user-visible):** the board and its cards, the snippet sidebar (folders, search, sort), Wildcard Studio, Live, the board's Generate panel and its size presets, the Board/Comic switch, the board tour, "Add to board" in the Character Builder, the Assistant's card tasks, and the prompt feed to the PromptWaffle Prompt node.

**Keeps:** all six Comic tabs, the Assistant (comic work), the Character Builder, the ComfyUI editor view (`WorkflowFrame`), the Edit nodes, saved styles, backup, the comic tour and Settings.

**Needs (not built yet):**
- A frame without the board: a left rail (Comic, Cast, Workflow, Styles, Settings) or a top bar, with the app opening on the Start tab. The earlier mockup's Prompt2Panel window shows this.
- The app menu entries that lived in the sidebar's ⋯ menu (`menus.rs`): Settings, What's new, Backup and Restore, Open data folder, Restart tour. They move to the comic's own menu.
- The name: package `promptwaffle` → `prompt2panel` (`rust/app/Cargo.toml`), `WindowBuilder` title, `winresource` details in `build.rs`, a new icon and logo, and the brand text in `main.rs:46`.
- Launchers: `launch.bat` sets `EXE=rust\target\release\promptwaffle.exe`, so it must follow the new binary name. `update.bat` stays. No installer and no updater (standing rule).
- Docs: README, CHANGELOG `[Unreleased]`, `docs/wiki` (drop Boards-and-the-Prompt, Snippets-and-Folders, Wildcard-Studio, Images; rewrite Home, Getting-Started, Keyboard-Shortcuts and Data-and-Backup; Comic-Pages and Comic-Edit become the core pages), `docs/ARCHITECTURE.md`, and the comic-script skill's mentions of PromptWaffle.

---

## 5. Order of work (each a PR; the app builds and both test commands pass after each)

0. **New repository: done 2026-12-15.** https://github.com/Fablestarexpanse/Prompt2Panel-Studio (public). PromptWaffle's `main` at `891f07e` (merge of PR #129) was pushed with full history; no tags. When the move starts, push PromptWaffle's newer `main` to it first (`git push <url> origin/main:main`, a fast-forward), because the work still in progress, PR #130 among it, is not in it yet. Every later step is done there, not in `PromptWaffle`.
1. **Comic first (done 2026-12-15).** The app opens on the Comic view's Start tab. The Board button leaves `ViewSwitch`, and the sidebar folds to a rail with Cast, Workflow, Settings and the ⋯ menu. The board code is still there but cannot be reached. This is the cheapest way to try the new app by hand before anything is deleted.
2. **Characters without the tree (done).** Replace `ui.tree.read()` in `comic.rs:3524` with a `characters_rev` signal. Move `write_clipboard` from `board.rs` to `ui.rs`, and fix the four calls in `comic.rs` plus those in `characters.rs`, `generate.rs` and `assistant.rs`.
3. **Generate without the board (done; the Generate panel stays for workflows of the user's own, its board size, Reference and Snippet buttons went).** Delete `BoardSizePresets`, `generate_board`, `use_prompt_feed` and the board size code. Delete `comfy::feed` and its test.
4. **Assistant without cards (done).** Delete `ask_about_card`, the card replies and the board prompt read. Keep or drop the prompt tasks, depending on Q5.
5. **Remove Wildcard Studio and Live (done)**: `wildcards.rs`, `live.rs`, `ui.studio`, `ui.live`, and their menu entries. Core `wildcards.rs` goes once `store.rs` has its own `file_safe`.
6. **Remove the board and the sidebar (done)**: `board.rs`, `sidebar.rs`, `board_markup.rs` (replaced by a small comic layout), the board fields of `Ui`, the board variants of `Modal` and `Pending`, the board dialogs, the board tour and `tutorial-steps.json`, plus core `board.rs`, `tree.rs`, `color.rs` and their tests. This is the biggest PR, but it only deletes code.
7. **Trim core and backup (done; `style.css` went from 11,897 to 6,593 lines, every removed selector names a class or id no source file uses; settings moved from `boards/app-state.json` to `app-state.json`, and the first-start copy brings PromptWaffle's over)**: the unused parts of `store.rs`, `SEED_FOLDERS`, the `backup::FOLDERS` list and the Electron board import. Also sweep CSS: remove the board, sidebar, wildcard and Live selectors from `style.css`. It has 11,724 lines, and about 2,700 are under comic-looking selectors. How much of the rest is board-only has not been measured; check each selector by searching for it before deleting it.
8. **The ComfyUI node (done: kept, see Q4; route and coloured display removed)**: remove `PromptWafflePrompt` and its route, or keep it (Q4). Update `comfyui-node/promptwaffle/README.md` and `install-comfyui-node.bat` to match.
9. **Rename to Prompt2Panel (done 2026-12-15)**: package and binary name, window title, icon, `build.rs`, `launch.bat`, version (Q6), `.gitignore`/`dist` paths if they name the exe.
9b. **New data folder (done 2026-12-15, `<userData>\data`)**: `user_data_dir` → `%APPDATA%\prompt2panel`, plus `copy_from_promptwaffle` and its test (section 3). It lands together with the rename or right after it, never before, so a build that still says PromptWaffle never writes to the new folder.
10. **Docs (done; the GitHub wiki copy is still to make)**: README, CHANGELOG, wiki (then copy `docs/wiki` to the GitHub wiki), ARCHITECTURE, STATUS, and the skill.

The `PromptWaffle` repository itself stays as the last version with the board (2.1.0 and everything on `main` before step 0). No marker tag is needed.

---

## 6. Open questions for the owner

1. ~~Marker for the last board version~~ This is settled by the new repository: `PromptWaffle` stays as it is.
1b. ~~New repository~~ **Done 2026-12-15:** `Fablestarexpanse/Prompt2Panel-Studio`, public, full history. Still open: what happens to `PromptWaffle` afterwards, archived on GitHub or kept open for board fixes?
2. ~~Data folder~~ **Decided 2026-12-15:** copy into `%APPDATA%\prompt2panel` on first start (section 3). Still open: `<userData>\data` (suggested) or a different folder inside it.
3. **Characters (decided 2026-12-15: left in `snippets\characters`, `paths::CHARACTERS`; no move, so no copy can go wrong):** leave them in `snippets\characters` (no move), or move them to a `characters\` folder now that snippets are gone (needs a one-time copy)?
4. **PromptWaffle Prompt node (decided 2026-12-15: kept, because the bundled `workflows/comic/PW_Comic_*.json` use it as their prompt box; only the board feed, its route and its coloured display went):** remove it (its only job was the board feed) or leave it in the pack so old workflows still load?
5. **Assistant prompt tasks (decided 2026-12-15: dropped; `assistant/tasks` keeps only `comic-script.md` rules and a README)** ("Improve the prompt", "Shorten the prompt", "Tags to sentences"): drop them, or point them at a panel's or page's prompt in the comic?
6. **Version (decided 2026-12-15: 1.0.0):** does Prompt2Panel start at 3.0.0, or at 1.0.0 under the new name?
7. **Old board files on disk:** leave them alone for good (recommended), or offer a one-time "remove old board data" button in Settings?
8. **`exports\`** (book exports and similar): copy it into the new folder too, or leave it in the old one?
9. **Icon, logo, licence:** a new icon and logo for Prompt2Panel. Is MIT still the licence?
