# Log

Decisions and findings, newest first. Commit messages hold the why of each change; this file holds what is decided or measured outside one change.

## 2026-12-16

- **Prompt2Panel stands alone** (owner): no mention of the app it came from, anywhere. Removed with it, on the owner's choice: the first-start copy of an older library, reading that app's backups' extra folders, its prompt node class, its credential-store entry for the Assistant key (enter the key again once) and its PNG marker for exported styles (styles exported before this no longer import). The old working log, plans, audits and release notes went too; they stay in git history.
- Names now: core crate `p2p_core`, lock file `prompt2panel.lock`, CSS variables `--p2p-*`, test variables `P2P_TEST_*`, credential entry "Prompt2Panel assistant", style PNG marker `prompt2panel-style`, ComfyUI outputs under `prompt2panel_*` and `prompt2panel/`.
- ComfyUI nodes: Prompt2Panel Prompt, Prompt2Panel Krea 2 Guide, Prompt2Panel Depth, in `custom_nodes\prompt2panel`. The built-in workflows need only ComfyUI's own nodes.
- Example workflows come twice (owner): **Base** copies with only ComfyUI's own nodes (LoRA groups of bypassed LoraLoaders, Ctrl+B to turn on; no rgthree) for anyone, and the LoRA Manager versions kept for the owner's own use. Base loses LoRA Manager's empty slots, automatic trigger words and preview cards.
