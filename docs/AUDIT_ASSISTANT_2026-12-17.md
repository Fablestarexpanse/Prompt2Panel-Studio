# Assistant audit, 2026-12-17

Asked for by the owner: a heavy pass over the Assistant, how it works with the rest of the app, how well it writes image prompts, what Settings should let the user change, and characters in depth.

Nothing was changed by the audit. This file is the list to build from.

**Built since**: batch 1 (A1, A2, A4, A6, A7 and the "The" part of B7) on branch `assistant-audit-batch-1`, 2026-12-17; see `docs/LOG.md`. Batch 2 (A3, A5, A8, A9, B3) on branch `assistant-batch-2`, 2026-12-18: A3 as a task of its own (Add pages to this comic); B3 by ticking the characters a message names, not by listing the whole library (a list costs memory, A8). Batch 3 (C1-C5, part of D) on the same branch, 2026-12-18: shot guide, family note, panel shapes, card checks, Revise prompt preview, Settings ▸ Writing (shot length, shot guide). Not built from D: panels a page, words a balloon, characters told, private details (batch 4), proposing steps, check after every draw, step rules editable, fix tries. Batch 4 (characters) on the same branch, 2026-12-18: B4 (change step with old/new card; a run stops on it), B5 (short sheet to the model, sheet-repeat flag on cards), B6 (private details never sent to the model), B9 (no description said so), B10 (invented people described in every shot), B11 (leading "none,"), B12, B13. Then on the same branch: long shots asked for again, A10 (all seven), the rest of B7 (renames keep their @ name; duplicates had their own already), E raw marks and proposing Generate. Not built: B8 (one naming in all tasks; A1's conversion to @ names covers the pictures), B14 (reference pictures read by a vision model), a Settings choice for private details.

## How it was done

- **Read**: every prompt the Assistant is sent (`rust/core/src/assistant.rs`, `skills/prompt2panel-comic-script/SKILL.md`), how a page's words become the image prompt (`rust/core/src/comic.rs`), the panel code (`rust/app/src/assistant.rs`), Settings.
- **Second reader**: a separate read of the same code for bugs. Its findings are marked *second reader* where I did not re-check the lines myself.
- **Run live** in the test copy (main 9efac7d, local model at 8,192 tokens, ComfyUI with the Moss art workflow):
  - "Write a new comic": a 3-page story with a cover, five characters ticked, one outfit change, one invented character.
  - The script made into a comic ("Flooded Tunnel"), its prompts read, one panel and one whole page drawn.
  - Step by step: ten requests a user would make about characters and prompts.

Each finding says how it is known: **seen** (run live), **code** (read and checked), **second reader** (read by the second reader only).

## What works

- A whole page drawn from the Assistant's script came out right: five panels in the asked layout, Dex and Mira as their sheets say, Mira in the red diving suit the script's `Wears` line gave her on that page only. This was the first page drawn after a Wears line.
- The Wears step: "Dex is shirtless on page 4" became one card that changes only what he wears there.
- A refused script (cover panel numbered 2) was fixed by the model on the first retry, with no action from the user.
- A plain question ("who is in this comic?") got a plain answer and no card.

## A. Defects, worst first

### A1. One @ name on a page takes the descriptions off everyone else (seen)

A page written by "Write a new comic" or Import script names people plainly ("Mira", "Dex"). Step by step writes @ names. As soon as one shot on a page holds one @ name, the page counts as "written with @ names", and every person not written with @ loses their description and reference picture when a panel is drawn alone.

- **Run**: page 2 had "Dex", "Mira", "Halloran". I asked for Rosa; the step wrote "@rosa" into panel 2. Panel 1, drawn alone, was sent no description of Dex or Mira. Dex came out a white man in black; his sheet says dark brown skin, locs, orange coveralls.
- **Cause**: `Page::uses_mentions` is per page (`core/src/comic.rs:1240`); `panel_prompt` and `drawn_people` follow it (1247 to 1296).
- **Also set off by**: the @ chips above the shot box on the Page tab.
- **Fix**: one way of naming everywhere. Import and "Write a new comic" turn known names in shots into @ names; a panel with no @ name still falls back to names.

### A2. A character who is only talked about is drawn on the page (seen)

Import adds to a page's cast every library character whose name appears anywhere on it, dialogue included. Page 2's only mention of the Choir was Mira asking "And the Choir?". The Choir's whole description went into that page's prompt.

- **Cause**: `comic_production.rs:298` to 312 runs `named_in` over shots, speakers and balloon text.
- **Second reader**: any part of a name of three letters or more matches, so "Rose Black" would join on "a black cat". Not run.
- **Fix**: join from shots only.

### A3. "Write a new comic" writes pages for the comic that is open (seen)

With Walk One open I chose "Write a new comic" and asked for a new story. The script came back as `Issue: Walk One`, its cover as "Page 2 — Cover" with `Place: first`.

- As a new comic it is refused: "A comic already has that title".
- Into the open comic: a second cover, and three of four pages show "Choose: this comic has no Page 2", because the script's Place lines name its own pages.
- **Cause**: the note about the open comic is always sent in the Comic view (`app/src/assistant.rs:853`), and the Comic list above the Task list shows the open comic.
- **Fix**: two tasks. "New comic" is never told about the open one. "Add pages to this comic" is. Place lines naming a page of the same script are followed.

### A4. Every new comic with a cover gets two covers (seen)

The script rules teach the cover as "Page 1 — Cover". The app knows a cover only by the exact name "Cover" (`core/src/comic.rs:2206`), so it adds its own empty Cover in front (`comic_production.rs:338`). The story's first page becomes "Page 2 — Tunnel". This breaks the rule that the cover has no number.

- **Fix**: the importer reads a "Cover" heading and "Page N — Cover" as the cover; the rules teach "Cover".

### A5. A step the app cannot use vanishes without a word (seen)

Asked to give Mira a scar for good, the model wrote "Let me start with the cover" and `Step: write page 1` with no script. The app retried once, then showed the reply with no card and no reason. The user reads a promise and has nothing to press.

- **Cause**: `app/src/assistant.rs` near 1028 (second reader).
- **Fix**: show why the step could not be used, with Try again.

### A6. A new page copies the open page's cast and what they wear (code)

A Write step that adds a page copies the cast of whichever page is open when Go is pressed, Wears and outfit included (`core/src/comic.rs:2535`). With a page open where someone wears nothing, the new page has them unclothed too, and the model cannot know.

- **Fix**: a new page from a step starts with usual outfits.

### A7. `Wears X: none` means no clothes (code)

"none" is read the same as "nothing" (`core/src/comic.rs:508`), and that sends "wearing nothing" plus the private details. A model writing "none" to mean "nothing special" gets a nude.

- **Fix**: "none" is refused with a clear reason, or read as usual.

### A8. Nothing keeps the chat inside the model's memory (code, sizes measured)

Every request sends the rules, every page's shots and lettering, and the whole chat. Nothing is trimmed and a cut-off answer is not recognised.

- **Measured**: a 5-page comic after nine short requests was about 21,000 characters, roughly 5,000 of the 8,192 tokens the model had (estimate at four characters a token). A 12-page comic, or a longer session, goes past it.
- **Not run**: I did not drive it past the limit.
- **Fix**: use the loaded size the app already reads for Settings; shorten old turns; warn near the limit; say "the answer was cut off" when the server says so.

### A9. "Show it the page" ticks itself and changes the task (seen and code)

Typing any of "look", "see ", "picture", "image", "render", "drawn", "art " ticks the box (`app/src/assistant.rs:2020`). "start " contains "art ". It never unticks. My question "what does each of them look like?" ticked it.

- In "Write a new comic" with a drawn page open, the tick turns the request into a revision of that page (code, lines 808 to 832).
- In step by step the box shows, ticks, and does nothing.
- **Fix**: no self-tick. Show the box only where it works.

### A10. Smaller ones from the second reader (not re-checked)

- Cancel run during a Generate step is told to the model as "a new render was made".
- A waiting card runs on whichever page has that number when Go is pressed; move or delete a page first and another page is written over.
- After revise then redraw, Undo takes back the redraw's bookkeeping, not the shot.
- The Generate step sends the user's own "Prompt sent" when one is saved, so revised shots change nothing and the model is not told.
- Leaving the Comic view while a step runs drops the step's result.
- Resend in step by step removes the rows of steps that already ran; their changes stay.
- A script with no Wears line keeps the old outfit, though the model is told it puts the usual one back.

## B. Characters

| # | What happens | Known by | Fix |
|---|---|---|---|
| B1 | A1 above: descriptions dropped when names are mixed | seen | One naming convention |
| B2 | A2 above: talked-about characters drawn | seen | Join from shots only |
| B3 | It only knows ticked characters. "Add Rosa" invented a new Rosa (curly hair, grey jumpsuit) though Rosa Quintero is in Characters | seen | Tell it every character's name and @ name, one line each; full sheets only for the cast |
| B4 | It cannot change a character. "Give Mira a scar from now on" ended in nothing (A5) | seen | A character step that shows the sheet change on a card; at the least, a step that opens Characters at that person |
| B5 | It copies the sheet into shots though told not to: Mira's suit and harness, Daisy's ponytail, shorts and top, the Choir's skull, Dex's arm. Six of twelve shots. This is the owner's first complaint | seen | Do not hand it what it must not use: in script writing give name, one line of who they are, and a short "usual outfit". Flag shots that repeat a sheet |
| B6 | Private details are sent to the model with every request | code (`comic::sheet`, 634) | Send only when a page has someone wearing nothing; a Settings choice |
| B7 | @ names are the first word of the name: The Choir is `@the`, Daisy 1 is `@daisy`. Duplicate a character and both share one (second reader). Rename one and every old @ name is orphaned (second reader) | seen (`@the`) | Skip "the" and titles; keep the @ name on the sheet from creation |
| B8 | Three ways of naming: plain in script writing, @ in step by step, both in Revise | code | @ names everywhere |
| B9 | A character with an empty sheet (Pip) is only a name. The model made Pip "a small child" | seen | Tell it "no description; has reference pictures"; mark it in the Cast list |
| B10 | An invented character (Halloran) is described once, then only named. Drawn panel by panel, later panels have no description | seen in the script | Add the rule to script writing (step by step has it). Offer "Save Halloran as a character" |
| B11 | Sheet values go in raw: "The Choir: ancient, none, a ridged translucent skull" (the hair box starts "none,") and "1female" | seen | Skip a leading "none"; say in Characters that boxes are read as prose |
| B12 | The note on page Casts says "use it in place of their usual look when you write that page"; the library note says never describe look or outfit | code (`core/src/assistant.rs:296`, 321) | Drop the first; the app sends it |
| B13 | The outfit it writes for Wears repeats who they are ("cybernetic left arm") | seen | One line in the rule: the outfit only |
| B14 | It is not told who has reference pictures, and cannot look at them | code | Step 4 of the character plan, still open |

## C. Image prompts

### What it is told

- Script writing: six lines under "Writing well for this tool" (what is visible, framing, names, one or two sentences).
- Step by step: one sentence ("plain, concrete words for what must be seen: who, pose, facial expression, what is held, the setting").

### What it is not told

- Which image model draws the comic. The app knows the family (`app/src/edit_models.rs`, seven families).
- The page size and each panel's shape (wide, tall, square).
- The page's Scene line, in step by step.
- What the app puts round its words: the look, the scene, a line for each character, the layout sentence, three "Draw no…" lines, "Leave some simple, low-detail background in the upper third".
- Whether lettering is drawn in the art.
- How long a prompt may be.

Asked "which image model draws this comic, what size is the page, how should prompts be written", it said it cannot know and sent me to a "project settings panel" that does not exist.

### What it writes (twelve shots read)

- **Too long**: three to five sentences and 45 to 80 words each, against "one or two sentences". The whole-page prompt for a five-panel page was 435 words.
- **Things a picture cannot show**:
  - sound: "A sound comes up from below — not mechanical, not organic"
  - time passing: "Her expression shifts from fear to recognition", "the jaw petals open wider", "flicker"
  - people who are not there: "Halloran is gone — only his boot prints remain"
  - story memory: "His goggles are cracked further", "where Mira disappeared"
  - negatives: "no face or body visible"
- **Repeats**: the light and place in every shot though the Scene line carries them; the character sheet (B5).
- **Asked for "the best image prompt you can"**: it made the shot longer (about 120 words), put the usual outfit back in and added flicker. It takes more words for better.
- **Acting is the weak spot in the result**: "eyes wide" in fear was drawn as a calm smile. Layout, cast and outfit were right.

### Model families

Only Anima gets something different, a fixed tag prefix. The body is the same prose for every family. ComfyUI's own guidance says Krea 2 takes long plain prose well, and Anima wants tags or at least two sentences describing each named character. Nobody tells the Assistant which it is writing for.

### Recommendations

1. **A shot guide** in place of the six lines, and the same text for every task:
   - one frame is one moment;
   - order: framing, who (by @ name) with pose, expression and hands, then where;
   - 15 to 40 words;
   - light only when it differs from the Scene;
   - never: sound, time passing, absent people, what happened before, "no X";
   - never restate the look, the scene or a sheet.
2. **A note for each model family**: prose or tags, how long, whether it can draw words. Sent with "this comic draws with …".
3. **Panel shapes**: "Panel 1 (wide)", "Panel 4 (tall)", so the framing fits.
4. **A check in the app, no model needed**: on the Write and Revise cards, the orange line already there also says "this shot is 80 words", "repeats Mira's sheet", "names a sound".
5. **Show what is sent**: the card can open the whole prompt, cast lines included.

## D. Settings

Today the Assistant section has: on or off, servers, model, key, think, temperature, unload, how long to wait, and a button that opens a folder where a file named `comic-script.md` replaces the script rules. The step-by-step rules cannot be changed. Every other text is fixed in code.

Proposed, as a "Writing" group in Settings → Assistant:

| Setting | Now |
|---|---|
| Shot guide: a text box with Reset | six fixed lines |
| Notes for each image model family | none |
| Shot length: short, medium, long | "one or two sentences", not kept to |
| Panels a page: usual and most | fixed "1 to 6" |
| Words a balloon, pieces a panel | fixed 25 and 3 |
| What it is told about characters: names, who they are, whole sheet | whole sheet always |
| Private details to the model: never, or only when a page needs them | always |
| Chat memory: follow the model's loaded size; keep the last N exchanges | everything, always |
| Propose the next step by itself; check after every draw | fixed; check is told even to a model with no vision |
| Script rules and step rules: Edit… in the app, with Reset | a folder and a file name to know |
| Fix tries: script and step | fixed 2 and 1 |
| "Show it the page" ticks itself | always on |

## E. How a user meets it

- **Tasks**: "Write a new comic" sits under a Comic list showing the open comic (A3). Clearer: New comic · Add pages to this comic · Work on this comic step by step · Check a page. Revise folds into step by step.
- **Where to do what it cannot**: it needs a short map of the app (the tabs and what each is for) so "I cannot do that here" comes with "open Characters".
- **After a change to a page with no picture** it says "we're done". It should propose Generate.
- **Raw marks**: replies show `**bold**` and backticks as typed.
- **Speed**: with "unload after every answer" on, every reply reloads the model; replies took 28 to 70 seconds.
- **Import dialog**: the "Put it in" label is not tied to its list, so a screen reader does not read it (my driver could not find it either).
- **Old files**: data folders from before still hold `improve-prompt.md`, `shorten-prompt.md`, `tags-to-prose.md` in the tasks folder. They are not read.

## Suggested order

1. **Wrong pictures** (small changes): A1, A2, A4, A6, A7, B7.
2. **Flow**: A3, A5, A9, B3, A8.
3. **Prompt knowledge and Settings**: C1 to C5, section D.
4. **Characters**: B4, B5, B6, B10, then reference pictures (B14).

## Not covered

- A tag-prompt family (Anima) was not run.
- The check task and "Show it the page" with a vision model were not run this time.
- The chat was not driven past the model's memory.
- The second reader's items in A10 were not re-checked or run.
