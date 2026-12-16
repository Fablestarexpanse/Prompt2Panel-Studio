# Log

Decisions and findings, newest first. Commit messages hold the why of each change; this file holds what is decided or measured outside one change.

## 2026-12-16

- **Prompt2Panel stands alone** (owner): no mention of the app it came from, anywhere. Removed with it, on the owner's choice: the first-start copy of an older library, reading that app's backups' extra folders, its prompt node class, its credential-store entry for the Assistant key (enter the key again once) and its PNG marker for exported styles (styles exported before this no longer import). The old working log, plans, audits and release notes went too; they stay in git history.
- Names now: core crate `p2p_core`, lock file `prompt2panel.lock`, CSS variables `--p2p-*`, test variables `P2P_TEST_*`, credential entry "Prompt2Panel assistant", style PNG marker `prompt2panel-style`, ComfyUI outputs under `prompt2panel_*` and `prompt2panel/`.
- ComfyUI nodes: Prompt2Panel Prompt, Prompt2Panel Krea 2 Guide, Prompt2Panel Depth, in `custom_nodes\prompt2panel`. The built-in workflows need only ComfyUI's own nodes.
- Example workflows come twice (owner): **Base** copies with only ComfyUI's own nodes (LoRA groups of bypassed LoraLoaders, Ctrl+B to turn on; no rgthree) for anyone, and the LoRA Manager versions kept for the owner's own use. Base loses LoRA Manager's empty slots, automatic trigger words and preview cards.
- **@ names drawn for real** (test copy, Dead Signal page 2, Krea 2): with @ names in the page's shots, panel 1 (`@rosa`, `@dex`, `@mira`) came out with all three looks right; panel 3, which only says "Dex's hand", no longer sends Dex's description and no longer draws his face.
- **The two-pictures panel was the balloon-room line.** A panel drawn alone with "Leave some simple, low-detail background in the upper third." came back as two pictures (a strip across the top over a white gutter) on three seeds of three; the same prompt and seeds without that line gave one picture each time. Panel prompts no longer carry it. Whole-page prompts still do (untested there).
- **Notes in plain prose.** With thinking off, qwen4-35b-a3b in LM Studio still sometimes writes its notes first, untagged ("The user wants...", "Wait, they said..."), then the answer. `without_thinking` now drops leading paragraphs that speak of "the user" or open with Wait/Hmm, and the note-like ones after them; fences and `Step:` lines are kept, and notes alone are kept rather than an empty answer. A live run afterwards gave a clean answer, so the rule was not seen acting live.
