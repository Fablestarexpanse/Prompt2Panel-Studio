# Layout audit: Prompt2Panel on its own (2026-12-15)

Taken after step 1 of the move (app opens on Comic, board out of reach), on a copy of the data, at 1920x1040. Mockup of the proposal: a Characters tab after Style Lab, one top row.

## Board leftovers still on screen
1. **Workflow view** still shows the board's header (Default Board ▾, Saved, Characters, Wildcards) and the board's prompt bar at the bottom (PROMPT 2 cards 67 words, Card colors, More, Expand, Copy).
2. **Character Builder**: "Save and add to board" button.
3. **Settings ▸ ComfyUI**: "Workflow, prompt target, seed and size stay in the Generate panel": the Generate panel is board-only. Assistant note says "PromptWaffle does not start one" (rename step).
4. **Start ▸ More ▸ Take the tour** is the only tour entry left besides the app menu; fine, keep.

## Layout
5. **Two top rows**: the view switch (Comic / Workflow), Characters and Assistant sit on a row of their own above the comic tabs. Proposal: Comic / Workflow go to the rail as two buttons, Characters becomes a tab, Assistant moves to the right end of the tab row. One row; about 50 px more for the page.
6. **Three comic pickers**: the dropdown above Pages, the Comics list on Start, the Assistant's Comic list. Keep the dropdown and Start's list; the Assistant's list stays only while it can work in another comic than the open one (decide later).
7. **Characters is a dialog** over the comic, with no link to the comic's cast. Proposal (mockup): a **Characters** tab after Style Lab. Left: this comic's cast first, with @ names and the pages each is on, then other characters. Middle: the fields, the prompt sent, a note for this comic. Right: reference pictures (up to five) and **Make a reference picture** in this comic's Style Lab look (front, side, back, face close-up, turnaround sheet; tries; keep as reference N).
8. **Assistant opens on every tab** and takes 400 px. Unchanged for now: it remembers open/closed.

## Not changed
Page, Edit, Lettering, Final proof keep their layouts; they were audited in rounds 1-9 (docs/AUDIT_2026-12-15_COMIC_RUN.md).

## Done 2026-12-15

Items 1-3, 5 and 7 are built (one top row, Characters tab with Make a reference picture, board header and prompt bar gone, Add to board gone, Settings note). 6 and 8 left as they are. README is rewritten in step 10 of the move.
