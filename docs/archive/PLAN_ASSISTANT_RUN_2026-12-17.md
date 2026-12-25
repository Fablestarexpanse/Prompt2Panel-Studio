# Plan: Assistant "Run to the end"

Asked by the owner 2026-12-17: "plan out a run to end option for us to test, don't run it yet". Built the same day on his "Build it" (branch `assistant-run-to-end`); what was run and what was not is in `docs/LOG.md`. The tests at the end of this file are not run: they wait until his ComfyUI job is done.

Differs from the plan as written: checking each page is a tick box in the check list (ticked by itself only when the chosen model is known to see pictures); the model's own answering is not a line in the check list, since a card can only be there if it answered.

## What it is

In **Work on the comic, step by step**, a step card gets a third button beside Go and Skip: **Run to the end**. It runs that step and every step the Assistant proposes after it, with no Go between them, until the Assistant says it is done or something stops the run.

It is the same loop as today (`go` → `start` → result → `send` → next card in `rust/app/src/assistant.rs`); the only new thing is that a new card is started by the app instead of by a click, inside limits.

## Version 1 uses the steps that exist

Write, Layout, Wears, Revise, Generate, Redraw, Letter, Check, Undo. Not in version 1: style, making characters, Edit-tab tools (no steps exist for them yet).

## Before it starts: a short check list

Shown in a small dialog when Run to the end is pressed, each line with a tick or a warning:

- The comic has a look (warning only: pages are drawn in the model's plain style).
- Characters are ticked under Cast (warning only).
- An art workflow is chosen and ComfyUI answers (blocks).
- The Assistant's model answers (blocks).
- Lettering: **By hand** (default), **With a model**, or **None**; a model must be chosen for the second.
- Limits, with defaults he can change: at most 3 art runs per page, at most 80 steps in all.

## What stops a run

| Event | What happens |
|---|---|
| The Assistant says done | Run ends, summary shown |
| Stop pressed | Current image run is cancelled as today, run ends |
| A step fails (ComfyUI error, model error) | Run ends on that card, Try again offered |
| The Assistant asks a question or proposes no step | Run ends; it is waiting for him |
| A step the app refuses (unknown @ name, unreadable script) | The Assistant is told why, twice at most, then the run ends |
| A Write that would drop lettering from a page | Run ends on that card: his call |
| An Approve step | Not run. The Assistant is told approval is left to the user |
| A page reaches its art-run limit, or the run its step limit | Run ends, says which limit |
| The app is closed | Run ends; finished steps stay |

## What the Assistant is told in a run

- One added paragraph: it is running to the end; do not ask questions; for each page in order: write it if empty, draw it, check it if a vision model is set, letter it as chosen, then the next page; never approve; end with done.
- **Shorter memory.** Today the whole chat is sent every time, and a 5-page comic already filled about 5,000 of the model's 8,192 tokens. In a run each request carries the rules, the comic's state now (already rebuilt every time), his request, and the last 6 step results only. This is audit item A8 and is needed for any run past 3 or 4 pages.

## What he sees

- A bar over the chat while it runs: "Running to the end · step 7 · page 2 of 5 · 3 art runs" and **Stop**.
- Every step is still a row in the chat, as now, so the run can be read back.
- At the end: pages written, drawn, lettered, checks passed or failed, why it stopped, time taken. Pages are left unapproved for him to look at.

## Known costs

- The Assistant's model is unloaded after every answer so the image model has the memory. In a run that is a reload per step: slow, but the two do not fit together on one card.
- A check needs a vision model; that path has never been run with one. Without one the run skips checks.

## Build

- `rust/core/src/assistant.rs`: the run's limits and counters, the decision "run this card, or stop, and why" as a plain function with unit tests, the added paragraph, the shortened history.
- `rust/app/src/assistant.rs`: the button, the check list dialog, the bar, starting the next card, the summary.
- Docs: CHANGELOG, wiki Assistant page, LOG.

## Tests, in order (run 2026-12-17: results in `docs/LOG.md`; test 2 was folded into 3, as ComfyUI was free)

1. Unit tests of the decision function: every row of the table above.
2. Words only, no ComfyUI: a 3-page comic, Write/Layout/Wears steps. Needs the Assistant's model, so it waits for his GPU too.
3. Full run in the test copy: 3 pages, Moss, lettering by hand. Record steps, time, tokens per request, where it stopped.
4. The same with lettering by a model.
5. Stop in the middle of an art run; a run with a wrong workflow file, to see the failure stop.
6. A 6-page run, to see the shortened memory hold.
