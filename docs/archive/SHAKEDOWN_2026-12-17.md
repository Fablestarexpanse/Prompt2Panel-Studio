NEXT: owner said "Fix biggest issues": fixed on branch shakedown-2026-12-17 are items 1-5 and 7-10 of the summary (see docs/LOG.md 2026-12-17). Still open: 6 (Moss grids), 11 (empty balloon), 12 (@ names), 13 (1280 wide), the rough items.

# Shakedown, 2026-12-17

Owner: "Begin then with all of these" (shakedowns 1-6 offered that day). Everything in the test copy (`--user-data-dir`), never his real data. Each finding: what was done, what happened, how bad (**break** = lost work, crash or a dead end; **wrong** = does the wrong thing; **rough** = works, but unclear or slow), and an idea for the fix.

## Summary, worst first

**Break**
1. Make a character with another character open in Characters puts the new one's fields into the open one's editor; Save overwrites it (section 1). Live on main and in the test mule.
2. Crash: the Page setup confirm ("Apply to every page") kills the app if the Comic tab changes while it is open (section 2).

**Wrong**
3. The Assistant cannot work in a long comic: 60 pages made one question 25,627 tokens against 8,192, and the chat shows the server's raw JSON (section 5; audit A8).
4. App closed during an art run: ComfyUI finished the picture, the comic never gets it, nothing says so (section 2).
5. A character's Clothing that lists several outfits goes whole into every shot: the summer daisy chain drawn in the snow (section 3).
6. Moss draws a grid when one picture is asked for (Style Lab test, one-panel cover). Check each page caught and fixed it once (sections 1, 3).
7. Edit opens on the lettered take; a Fix there bakes the balloons in (section 1).
8. The Assistant's Cast list misses characters made after it opened, until a restart (section 1).
9. Style Lab in a brand-new comic: "Could not save the test subject" (section 1).
10. Run to the end drew one reference picture twice (section 3).
11. An empty thought balloon on a model-lettered page (section 3, not traced).
12. A blank @ name is the first name, with no warning when it is taken: ten "Ada …" characters are all `@ada` (section 5; audit B7).
13. Assistant open at 1280 wide: the page shrinks to about 220 px and Lettering's layer names are covered (section 4).

**Rough**: about 25, in the sections: search for Characters and the Cast list, defaults in Characters and Edit (Project folder, Fix model), the cover title, markdown shown as typed, small handles, technical error tails, the run check list inside the chat, right to left only by hand, no way for the Assistant to drop the empty Cover.

**Works**: Check each page with a model that can see pictures (first real run); right-to-left pages, art and lettering; crowds; characters keep their look across pages; clear messages for ComfyUI not answering, a missing node, damaged files; export of 60 pages in about 3 s a format; a 60-page comic opens in 0.2 s.

**For the owner's own data**: the test copy's art workflow saves ComfyUI files under the old app's SaveImage prefix (old data); his own saved workflow may too.

## 1. A new user, start to finish

Walked with `rust/app/tests/person.mjs` (finds things by their words, real pointer). New comic "The Lighthouse Cat" from Start, Style Lab test with Moss, one character by hand, one with the Assistant, Run to the end, then Edit, Lettering, Final proof and export.

- **break** Make a character, with another character open in Characters: asked for a new cat (Marmalade) while Silas Wren (just saved) was open. The answer offered only Open in Characters, which put Marmalade's fields into Silas's editor with Save changes: saving would have overwritten Silas. Cause: the open character is always taken as the one being worked on. Fix: work on the open character only when the answer's Name is that character's (or the user says so); otherwise treat it as new (Save shown, Open in Characters opens a new one).
- **wrong** Assistant's Cast list is stale: characters made after the panel first opened (by hand or by Make a character) are not in it, also after hiding and showing the panel; only a restart showed them. Cause: the list's memo depends on the data folder and panel-open only. Fix: read it again when the library changes (the builder's list, or a counter bumped on save).
- **wrong** Style Lab in a brand-new comic: typing a Test subject shows "Could not save the test subject: the file or folder could not be found." Cause: `std::fs::write` to `style-lab/` before the folder exists (`comic.rs` ~4901). Fix: create the folder first.
- **rough** Characters tab opens with Library folder "All characters" and Project folder "Shared characters", even with a comic open: a character made by hand there is not kept with the comic unless the user changes Project folder. Fix idea: default Project folder to the open comic.
- **rough** Characters saved with the comic are not ticked or listed first in the Assistant's Cast (20+ names, alphabetical, a box five rows high, no search). Fix idea: the comic's own characters first and ticked; a filter box.
- **rough** Assistant task stays "Write a new comic" inside a comic just made; its text says nothing is added until Create comic, which reads oddly in an open comic. Fix idea: in an open comic with no pages, start on step by step.
- **rough** The comic picker at top left is gone on the Characters tab (it is there on the others).
- **rough** Model's character answers write "Clothing: none" for animals; harmless (the preview drops it) but shows in the field.
- **wrong** Moss draws grids where one picture was asked for: the Style Lab test of one subject came back as a 6-panel page, and the 1-panel cover as 3 frames (the cat twice). Fix idea: for a one-panel page and for Style Lab tests, tell the art prompt "one single picture, no panels" (or use the Prose prompt, not the Moss layout).
- **wrong** Edit opens on the newest render, which was the lettered take: a Fix there paints over balloons and bakes them in. Fix idea: open on the newest unlettered art, or warn on a lettered take.
- **rough** Edit's Fix model is Krea 2 by default while the comic is drawn in Moss: the redrawn cat was in another style, larger, with stray orange shapes above it. Fix idea: default Fix to the comic's own art family where it has an edit model, and say which Fix will use.
- **rough** Fix does not send the character's description: the cat it drew is not Marmalade's reference. "Replace with character" does this, folded away under the Fix card. Fix idea: when the selection's panel has an @ name, offer "as @marmalade" beside Fix.
- **rough** The cover's title lettering is small and pale (top left of the cover), nothing like a cover title. The Title tool exists; the run letters the cover with an ordinary caption.
- **rough** The Assistant's last message shows markdown as typed (`**The Lighthouse Cat**`).
- **rough** Run to the end's check list sits inside the chat, which is a short box between "Earlier chats" and the message box: Start the run had to be scrolled to.
- **rough** Lettering tail handles are 10×10 px; Edit's "Replace with character" and "Regions" headers are 15 px high (person.mjs flags small targets).
- **rough** The comic name at top left is cut off ("The Lighthouse") at 1904 wide.
- **ok** Run to the end with two hand-picked characters: 9 steps, 7.5 min; Silas and Marmalade alike on every page. Edit Panel select, Fix, Keep, Make take, Use this one, Lettering Draw as placed, Approve, Final proof all worked. Export (EPUB, CBZ, PDF, image folder) checked through `comic_book::export` (the Save window could not be driven over Remote Control): about 1 s each, 3 pages, page 1 is the edited lettered take, EPUB has its mimetype first and stored.

## 2. Breaking things on purpose

Comic "Break Test"; the model was the stand-in server (scripted answers, set delays). ComfyUI was never stopped or restarted (it is the owner's); "ComfyUI gone" was an address nobody answers at.

- **wrong** App closed during an art run: ComfyUI finished the picture (in its history), but after a restart the comic has no render and nothing says one was lost. The chat shows "Now drawing it." with no step and no row saying the run was cut off. Fix idea: keep the prompt id of a run in flight in the comic's folder; on start, fetch it from ComfyUI's history if it finished, else say it was lost. Also a row "The run stopped when the app closed".
- **rough** Undo after a restart (or after switching comics) is greyed: the page's history lives only in memory. The Assistant row's own Undo button is the way back then; nothing says so.
- **rough** Switching comics while the Assistant answers drops the answer cleanly (it lands in neither comic), but the asked message stays with no reply and no note.
- **rough** Model server gone mid-answer: "Could not reach a model server at …: io: An existing connection was forcibly closed by the remote host. (os error 10054)". Clear enough, but the tail is technical. Fix idea: "The model server stopped answering (it may have closed or run out of memory). Try again."
- **rough** The warning for a damaged character file runs past the right edge of its box (the file name and the parser message are long).
- **info** The test copy's saved art workflow writes ComfyUI files under the old app's SaveImage prefix (carried over in old data). Not in the repo; the owner's own saved workflow may have it too.
- **ok** Missing node in the workflow: Generate shows ComfyUI's "Node 'NoSuchNodeXYZ' not found. The custom node may not be installed." ComfyUI not answering: Run to the end's check list says so and Start is greyed; a Generate step fails with "Could not reach ComfyUI at …" and a Try again button. Damaged page file: "1 file could not be read and is not shown here: pages/Cover.json. Nothing was deleted". Damaged character file: listed by name, the rest load. Switching comics mid-answer stops the request; no answer goes to the wrong comic.
- **break** Crash: Start tab → Page setup → "Apply to every page" opens a confirm; if the Comic tab changes while that confirm is open, confirming kills the app (`dialogs.rs:66` unwraps a dropped handler made in the Start tab's scope, `comic.rs:947`). Reached by a script clicking a tab under the dialog; a person gets there if anything switches the tab while the confirm is open (the Assistant's Go opens a step's tab). Other `Pending::Run` confirms made inside a tab have the same shape. Fix: close the confirm when its tab goes, or keep the handler in a scope that outlives the tab.
- **not run** Data folder moved with a comic open (fixed and tested in PR #15); ComfyUI dying mid-run (it is the owner's: not stopped).

## 3. Assistant variety

Real model (the test model in LM Studio, which LM Studio lists as able to see pictures), Moss art, Ideogram 4.6 lettering.

**V2 "Market Day"**: 2-page manga, a crowded night market, nobody under Cast, lettering By hand, no checks, no reference pictures. 8 steps, under 7 min. Crowds drawn well; Hana and Mr Tanaka the same on every page; Japanese sound effects (ザワザワ, カカカ) placed by hand. ok.

**V3 right to left**: Market Day set to read right to left (Start → Page setup), then "add page 3". Panel 1 is drawn top right, 2 top left, 3 bottom right, 4 bottom left, and the lettering follows. ok.

- **rough** Right to left is only on Start → Page setup, after the comic is made; the Assistant cannot set it ("a manga, read right to left" in the request changed nothing).

**V1 "Fox Lantern"**: 3 pages + cover, an animal lead, an outfit change (a summer flashback on page 2), nobody under Cast, lettering With a model, Check each page on, reference pictures on. 32 steps, 36 min: 2 characters made, 3 reference pictures, 8 art runs, 7 checks, 4 pages lettered. Finished on its own.

- **ok, first real run of Check each page**: the model saw the pictures. It caught Moss drawing 8 panels on the one-panel cover, revised the shot ("a single full-bleed illustration, no borders or sub-panels") and redrew it; the second check passed. It revised panels on pages 2 and 3 too. Each check took 1.5-3 min.
- **ok** Ember and Bramble look the same on every page; the summer flashback dropped the winter cloak (page 2's Cast got a Wears line).
- **wrong** Ember wears the summer daisy chain in the snow on the cover and page 1. The model wrote her Clothing as "a knitted winter scarf and a hooded cloak; in summer she wears only a daisy chain", and that whole line goes into every shot. Fix: the character step's rule says Clothing is the usual outfit only, one look; other outfits go in a page's Wears.
- **wrong** The run drew Bramble's reference picture twice (a second picture step for a character it had drawn already that run). Fix: turn down a picture of somebody who has one drawn this run.
- **wrong** Page 1 panel 4 has an empty thought balloon (with the model lettering). Not traced yet: an empty lettering piece in the script, or the model drew one.
- **rough** Model lettering is all capitals on page 2 and mixed case on the others: the lettering style is per comic but the model does not keep to it.
- **rough** Run to the end's check list says "Nobody is ticked under Cast: people are described in words in every shot", but the run then makes the characters itself. Fix: say "The run will make characters for anyone on more than one page."
- **rough** The cover title is again a small caption at top left.
- **rough** 36 minutes for 3 pages and a cover with checks; the checks and the model's replies (unload after every answer) are most of it.

## 4. Small window

Window set to 1280×720 (page area 1264×681) and 1366×768, every Comic tab walked by the person driver with the Assistant open and closed.

- **wrong** Assistant open at 1280 wide: the Comic page shrinks to about 220 px wide, the tool row wraps to three rows, the Page tab's art tiles cut their names ("Pro… and run", "Repl… char…"), and in Lettering the layer sliders sit over the layer names (Speech, Thought, Captions, SFX unreadable) and the "With a model" card is cut at the right. Fix idea: under about 1500 wide the Assistant overlays the right panel (or the right panel folds) instead of all three sharing the width.
- **rough** With the Assistant closed, 1280×720 works on every tab: nothing needed is out of reach. Cut-offs left: the Look line in the Page tab's right panel, long lettering names in "On this page", the comic name at top left ("Market Da"), the Assistant's model line. The tool row wraps to two rows on Page, Edit and Lettering (Assistant drops to row two).
- **rough** 1366×768: the same cut names, nothing else.
- **rough** Small targets at every size: balloon tail handles 10×10 px, lettering pieces on the page 12-15 px tall, "Other model jobs" 15 px.
- **rough** Market Day was asked for "no cover"; the empty Cover page stays and Final proof warns "Cover is without a picture" before export. The Assistant has no step to delete a page.

## 5. Big comic and library

A copy of the test data with a 60-page comic (each page 4 panels with art and a lettered take) and 223 characters (200 added: 20 first names × 10 last names, 20 of them with that comic).

- **wrong** The Assistant cannot work in the 60-page comic: one short question was 25,627 tokens against the model's 8,192, and the chat shows the server's raw reply: `0: {"error":{"code":400,"message":"request (25627 tokens) exceeds the available context size (8192 tokens)…`. This is audit A8 seen for real. Fix: send pages near the open page in full and the rest as one line each; read the loaded size; when it is still too big, say so in words ("This comic is too long for the model's memory (8,192 tokens). Load it with a larger context in LM Studio, or …").
- **wrong** Ten characters named "Ada …" all show `@ada`: a blank @ name is the first name, and nothing warns that it is taken. With a big library, shots naming `@ada` are ambiguous. Audit B7, confirmed at scale. Fix: give a free @ name when saving (`@ada-ash`), and warn on a taken one.
- **rough** Characters has no search: 223 characters is one long list (about 107 px a row, about 24,000 px to scroll), the Library folder list is the only filter. The Assistant's Cast list has the same problem.
- **ok** Opening the 60-page comic: 207 ms. Final proof: 69 ms, pictures load as they scroll into view. Characters tab with 223: 0.9 s. App memory 109-125 MB through all of it.
- **ok** Export of 60 pages (core, release build): EPUB 3.1 s and CBZ 3.1 s (201 MB each), PDF 2.9 s (38 MB), image folder 0.1 s. A debug build takes about 22 s each.

## 6. Assistant audit batches 2-4

From `docs/archive/AUDIT_ASSISTANT_2026-12-17.md` ("Suggested order"); batch 1 is on main. Status checked against main 2b82b3e. This is a build list, not tested here.

**Batch 2, flow** (not built):
- A3: "Write a new comic" is told about the open comic and writes into it. Split into New comic / Add pages to this comic. Seen again today: the task list still starts on "Write a new comic" inside a comic just made (section 1).
- A5: a step the app cannot use leaves a reply with nothing to press. Still so for a reply with no step line; a character block with no step line is now sent back (PR #21).
- A9: "Show it the page" ticks itself on words like "art " and "picture" (`assistant.rs` ~2466). Still there.
- B3: the model knows only ticked characters; "Add Rosa" made a new Rosa. Partly eased: characters saved with the comic now count (PR #22), and a name clash is refused; the rest of the library is still not listed by name.
- A8: nothing keeps the chat inside the model's memory. Run to the end sends a window (PR #21); ordinary chats still send everything.

**Batch 3, image prompts and Settings** (not built): C1-C5 (a shot guide in place of the six fixed lines, a note per model family, panel shapes in the script, an in-app check of shot length and sheet repeats, show the whole prompt sent) and section D (a "Writing" group in Settings → Assistant: shot guide, family notes, lengths, characters sent, private details, chat memory, rules editable in the app).

**Batch 4, characters**: 
- B4 (change a character): new characters can be made (PR #21); changing an existing one ("give Mira a scar from now on") is still not a step.
- B5 (sheet copied into shots), B6 (private details sent every request): not built.
- B10 (invented characters described once): eased by the Character step in step by step and Run to the end; script writing ("Write a new comic") still has no rule.
- B14 (reference pictures): the Picture step draws them; the model still cannot look at them.
