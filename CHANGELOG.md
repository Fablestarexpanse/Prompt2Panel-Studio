# Changelog

All notable changes to Prompt2Panel are documented in this file.

## [Unreleased]

### Added

- **Characters ▸ @ name fills itself**: on a new character the @ name follows the name as it is typed ("Dr Ada Quill" → `ada`) until you type one of your own; a saved character keeps its @ name when renamed.
- **Characters ▸ Make a reference picture**: a **Tries** count (1 to 8) beside Make, a **Cancel** button while tries are drawn ("Making 2 of 3…"), and a click on a try shows it full size (the View button is gone).
- **Characters ▸ From a picture…**: show the Assistant's vision model a picture of a character and it fills in the Editor with what it sees (body, body type, hair, eyes, clothing, and a woman's chest size in Genitals; no pose or expression), unsaved. A new **Body type** field (build and figure) sits beside Body and goes into every prompt. The picture is kept as a reference picture named *Your picture* unless unticked. Reference tries can **Follow its reference picture**, with a workflow that reads reference pictures (the bundled Ideogram 4.6 art workflow).
- **Assistant ▸ Change step**: "give Mira a scar from now on" makes a card with each line of the character as it was and as it will be; Go saves it in Characters. Run to the end stops on one: a character is yours to change.
- **Assistant ▸ shot guide**: one guide for how a panel's shot is written (one moment; framing, then who with pose, face and hands, then where; no sounds, time passing or "no …"; never the look, Scene or character description), sent with every task that writes shots, with each panel's shape (wide, tall, square) and the image model family that draws the comic. Script writing had six lines it did not keep to (shots of 45 to 80 words); step by step had one sentence.
- **Settings ▸ Assistant ▸ Writing**: Shot length (short, medium, long) and the Shot guide to change, with Reset.
- **Assistant step cards check the shots**: Revise and Write cards list, without a model, a shot that is too long or names a sound, time passing or something not there; a Revise card shows the whole prompt the image model would get.
- **Assistant ▸ Add pages to this comic**: a task of its own for pages of the open comic (a cover, a new page 3, a page written again). Write a new comic is no longer told about the open comic.
- **Assistant, characters.** In step by step the Assistant can make a character (`Step: character <Name>`, the fields on its card, changeable before Go): it is kept with the comic and ticked under Cast, so every page that names them sends the same description. It does this for anyone the story has on more than one page who is not a character yet. A Picture step draws a character's reference picture once. Run to the end makes these characters first (at most 6 a run), and draws their pictures when **Draw a reference picture of each new character** is ticked in its check list.
- **Assistant, Make a character.** A new entry in the Task list: describe someone and the Assistant writes them as a character, to **Save** with the open comic or **Open in Characters** unsaved. With the Characters tab open on a character, it works on that one and fills in what is empty.
- **Assistant, Run to the end.** In **Work on the comic, step by step**, a step card has a fourth button, **Run to the end…**. It runs that step and every step the Assistant proposes after it, with no Go between them. A check list comes first (ComfyUI answers, an art workflow is chosen, the comic has a look, who is ticked under Cast), with the choices for the run: lettering **By hand**, **With a model** or **None**; **Check each page**; at most how many art runs a page (3) and steps in all (80). While it runs a bar says the step it is on, with **Stop the run**; every step is still a row in the chat, and a row at the end says what was done. It stops when the Assistant says it is done, when you press Stop or write a message, when a step fails, when the Assistant asks something in place of a step, when a Write step would take lettering off a page, or at a limit. It never approves a page: that stays yours.
- **Lettering, joined balloons**: one speaker, two balloons. Choose the second balloon and press **Join** on the bar over it (or tick **Joined to the balloon before** on the right): it loses its own tail and a connector is drawn to the balloon before it in the panel. Move either balloon and the connector follows; **Tail width** sets how wide it is; **Unjoin** gives the tail back. Left to place itself, a joined balloon goes under its first one. Letter with model is told the two are joined.
- **Lettering, Title tool**: a sixth tool beside the page. It drops big, bold, outlined words with no box, for a cover title or a chapter heading; restyle, resize and turn it like any other piece.
- **Scripts and the Assistant say what a character wears on a page.** A script may have `Wears <name>: <outfit>` under a page's Page line (also `nothing`, `in the shots`, `usual`); Import script, a Write step and Apply to page put it in that page's Cast as its **Wears** choice. Step by step has a **Wears** step ("What @mira wears on page 1") that changes only the outfit and leaves the shots and lettering as they are, with Undo. The Assistant is given each character in three parts (who they are, the usual outfit, the private details) and is told to leave outfits out of the shots; the open page goes to it with its Wears lines.
- **Assistant, step by step: Go shows the tab the step works in.** A Letter step opens Lettering; Write, Wears, Layout, Revise, Undo, Generate and Redraw open Page. Asked to go to Lettering or Edit ("take me to lettering"), it proposes **Open page N in Lettering** or **in Edit**, and Go takes you there.
- **Cast, Wears**: each character on a page has a **Wears** choice: **Usual outfit** (the Clothing field), **Something else** (an outfit written for this page, in its place), **Said in the shots** (no outfit is sent; for a page where they change partway) or **Nothing**. The line under the character's name is what the image model is sent for them on this page.
- **Lettering layers**: each kind of lettering (Speech, Thought, Captions, SFX) is a layer of the page. Under **Layers** in the Lettering tab, hide a kind, lock it so it cannot be picked or moved on the page, or fade it with a slider. A hidden layer is left out of the lettered page, drawn by hand or by a model; the pieces around it keep their places.
- **Lettering**: **Front** and **Back** on the chosen piece's row put it over or under every other piece on the page.
- **Page tab, Frames**: drag the line between panels. The panels on both sides follow and the gutter keeps its width; a line can be grabbed from the gutter without choosing a panel first, and lights up under the pointer. Hold Alt to change one panel alone.
- **Assistant**: the seconds count up beside "Writing…", so a model that thinks before it answers does not look stuck.
- **For testing**: `rust/app/tests/person.mjs` drives the running app the way a person does (finds things by the words on them, scrolls, clicks, types) and notes what a person would trip on: faint words, cut-off words, small targets, a click that changes nothing.
- **Assistant, step by step**: change a step's words before Go: the new shot on a Revise card, the page's script on a Write card.
- **Assistant, step by step**: the characters ticked under Cast are written by @ name and join the cast of the pages that name them. With none ticked the model is told to describe each person in the same words in every shot.
- **Assistant, step by step**: a drawing step in a comic with no look set says so on its card, with a link to Style Lab.
- **Assistant, Revise the open page**: an Undo button beside Applied.
- **Import script**: a new comic made from a script starts on a Cover with its title, as New comic does.
- **Page tab, Frames**: a "Start from" row shows the starting layouts as small pictures; one click lays the page out.
- **Assistant, step by step, can make a comic from an empty one**: a Write step puts a whole page's shots and lettering on the page and adds the page when it is the next one; an Undo step takes a change back.
- **Assistant, step by step**: the newest step's row has Try again (after a failure), Again (after a drawing step) or Undo (after a change to the page); an error after a step has Ask again. The view goes to the Page tab when a step runs.
- **New comic starts on a Cover**: one panel with the comic's title as Title lettering; the next page added is Page 1, in the usual layout. A page named Cover no longer takes a page number: Cover, Page 1, Page 2.
- **Assistant, step by step**: a Layout step gives a page another number of panels.
- **Settings**: Text size (Small to Larger, the whole window), a Light theme, Stop a run after (ComfyUI runs), Give up an answer after (Assistant), and Move data folder (copies the library to an empty folder, checks it, and uses it; the old copy stays).
- **Reference pictures in page art**: each character drawn on a page (or in the panel, drawn panel by panel) sends their first reference picture with new art, named in the prompt, so they look as in it. A box in the Art card turns it off. Ideogram 4.6 and its family only.

### Changed

- **Assistant: characters**: the model is told of each Cast character only what they are and their usual outfit (first one written), not hair, eyes or private details, which the app sends the image model itself. Given the whole sheet it copied it into six shots of twelve. A character with nothing written is said so. Step cards flag a shot that repeats a character's description. Script writing describes an invented person the same way in every shot they are in. A field starting "none," ("none, a ridged skull") is read without the "none". The page Cast note no longer asks the model to write a page's look into the shots.
- **A character's sheet is no longer copied whole into every page.** Who they are (gender, age, body, hair, eyes, ears, tail) is always sent; the usual outfit only while the page's Cast does not say otherwise; the private details only on a page whose Cast says they wear nothing. Before, a page where the story had them in other clothes was sent two outfits, and the private details went with every page. A page you already have keeps the usual outfit and stops sending the private details until you choose **Nothing** for it. The same holds for a panel drawn alone, the Moss layout prompt, Edit's Comic style fix and finding people by words. Replace characters, a character's reference picture and what the Assistant is told still use the whole sheet.
- **Final proof**: Earlier and Later are **Move earlier** and **Move later**. They move the chosen page in the book; the short names read as previous and next page.
- **Style Lab**: while **Generate test** is grey, a line under it says what is missing (a Look, a workflow, or both); it used to say so at the foot of the panel. "Use Look as comic style" is **Use Look for comic**, beside **Use settings for comic**, so the two read as a pair.
- **Page tab, Frames**: Remove is **Remove panel**.
- **Deletes stand apart**: a gap before the bin in the Renders strip; Clear, beside Copy on a shot description, is greyer and a little apart, and turns red under the pointer.
- **Filled buttons** (Generate page, Draw as placed, Export book, New comic… and the like) are a deeper indigo, so their white words are easier to read (contrast 6.3 to 1; it was 4.47, under the usual floor of 4.5).
- **The rail**: Comic and Workflow are written at 11 px (10 before). "Workflow" did not fit its button even at 10, so the rail is 12 px wider.
- **One row of tools over the page** (from a design review of the whole app, 2026-12-17). The Assistant button sits in the tab row before undo, redo and Fit; it had a row to itself on Page, Edit and Lettering. In **Frames**, Add panel, the two Splits and Remove follow Frames, Art, Snap and Reset on the same row. The **Start from** layout pictures moved to the right panel, above Layout and format, and the chosen panel's size and place are shown beside the **Panels** buttons. The page is about 140 px taller on a 1080-high screen. In a narrow window the rows wrap as before.
- **Final proof** leads with **Export**: the format, any warning, then **Export book**. **Book details** is folded under them (the same details are open in Start); the formats used to sit below the details and off the bottom of a 1080-high window. "Bundle" is now "Export".
- **Settings** has a list of its sections down the left side; a click jumps to one. **Appearance** and **Comic** come before **Assistant**. **Text size** and **Theme** are buttons, one click each. A model server shows the chosen model and **Change model…** in place of every model it offers (all of them are listed while none is chosen).
- **Edit**: the tool box is a list, each tool with its icon, name and key (19 icons without words before). The options row over the page starts with the tool in use and a few words on how to use it. In a narrow window it folds back to icons.
- **Page tab, Art card**: the pressed half of Whole page / Panel by panel is grey, so **Generate page** is the card's one bright button. The four tools under it (Prompt and run, Replace characters, Remove text, Approve page) keep their colour on the icon and on the edge they light when pointed at or open; the tiles themselves are the card's grey.
- **Lettering**: a caption's icon is a box with lines of text in the tool list, Layers and **On this page**; the plain square read as an unticked box. The icons and bins in **On this page** are smaller, the bin turns red under the pointer, the opacity figures are grey rather than orange, and every slider in the tab is the same colour.
- **Page tab, Frames**: Add panel puts the new panel at the end of the page and the others make room; it used to land in the middle, over them. A panel is moved by dragging only once it is chosen: the first press chooses it.
- **Assistant**: the Cast list shows the characters already on the open comic's pages as ticked, and folds away when a message is sent; the conversation keeps at least a third of the panel.
- **Assistant, step by step**: the cover's script is headed "Cover", so the page written after it is Page 1.
- **Page tab**: a page with no art shows only what helps before the first render (three numbered steps on the page, Prompt and run); Art, Fit to render, Replace characters, Remove text and Approve appear with the first render.
- **Characters, Make a reference picture**: the size is picked from three tiles with their shape (Portrait, Square, Wide) instead of typed.
- **Tour**: thirteen short steps in the order a comic is made, now with Characters, Edit and the Assistant; the Generate step also finds a page drawn panel by panel.
- **Wiki**: a new page, *Your First Comic*, makes a two-page example comic step by step, and every guide page now opens with an annotated picture of its tab.

### Fixed

- **Characters, reference views**: Side came back three-quarter and Face close-up waist up. The view now leads the prompt ("Full-body picture of one person, drawn once…", "Close-up portrait of one face…"), "character reference" is gone (models read it as a sheet), and a close-up is not sent the outfit. A kept try is named by its view, and **Follow its reference picture** follows a picture of the same view and never a turnaround sheet for a single view.
- **Settings ▸ Assistant**: Panels a page, Words a balloon, Fix tries, Check after every draw and Own rules (sent last with every task); they were fixed in code.
- **Assistant names people one way**: Write a new comic and Revise now write the cast by @ name in shots and Wears lines, as step by step does (they wrote plain names before); a page that names someone by @ name joins them to its cast.
- **Assistant sees reference pictures**: it is told who has reference pictures (so it does not propose drawing one again), and with Show it the page the first reference picture of each person on the page goes with the page, for a model that can see pictures, made small (448 px): at full size three pictures overflowed a model's context and the answer was cut off.
- **Assistant: Read right to left and Delete steps**: "make it a manga" sets every page to read from the right; "no cover" moves the empty cover to the comic trash (a run deletes only an empty page).
- **Characters the model makes** leave "none" fields empty (Clothing: none for an animal).
- **Model lettering** is told one case: an upper-case lettering style gets the words in capitals; it lettered some pages in capitals and others as typed.
- **Workflow view with ComfyUI down** says so in the empty editor area, and Use for Generate / Use for Lettering are greyed.
- **Long comic names** end in "…" in the picker, with the whole name in its tooltip.
- **Small handles** (a balloon tail's tip, lettering grips, panel handles) take clicks a little way round them; Edit's Replace with character and Regions headers are 28 px tall.
- **Edit's Fix model** starts as the comic's own (a MOSS comic redraws with MOSS); Krea 2 was used for every comic.
- **Fix draws the character asked for**: an @ name in the prompt, or one picked in the new Character list, sends their name and look.
- **Cover title** is placed centred at the top and drawn larger (Title 88 px, Subtitle 36 px); it sat small at the top left.
- **Undo after a restart**: each page keeps its last 20 changes with the comic, so Undo and the Assistant's Undo step work after a restart or another page.
- **Switching comics while the Assistant answers** leaves a note under the message (press Resend), not a message with no reply.
- **A model server that stops mid-answer** is said in words, not as a Windows error number.
- **Run to the end** says what happens with nobody ticked under Cast (it makes its own characters), not a warning.
- **Long warnings** (a damaged character file) wrap inside their box.
- **Generate on a page with nothing to draw** (no shot, Scene, Look or cast) is refused with the reason; Moss drew a grid of panels for it.
- **Assistant at 1280 wide**: under 1500 px it lies over the right panel, so the page keeps its size (it shrank to about 220 px).
- **Characters**: a Find box (name or @ name); a new character is kept with the open comic; the comic picker stays on the tab.
- **Assistant's Cast list**: the comic's own characters first, then those ticked; a Find box when the list is long.
- **Assistant in a new, empty comic** starts on step by step.
- **Assistant: shots too long**: a Revise or Write step whose shot runs a quarter past the chosen length is asked for once more, shorter, before the card shows (live: 61 and 69 words where 40 was asked).
- **Assistant: a card ran on another page** when pages were moved, added or deleted before Go. Go now refuses and says so.
- **Assistant: Generate stopped with Cancel run** was told to the model as a new render.
- **Assistant: Undo after a revise and a redraw** took back the redraw's switch to panel by panel and left the shot. It now goes back past that to the shot.
- **Assistant: a page with its own Prompt sent** was drawn from those words after a step changed its shots, with no word to the model or the user. The step's row now says so.
- **Assistant: closing the Comic view while a step ran** (the Workflow view, another comic) left its card showing Running for ever, with nothing in the chat. The chat being left now gets a row saying so, and a ComfyUI run it started keeps its picture.
- **Assistant: Resend** after steps had run took their rows away and left their changes. It is now refused with the reason.
- **Assistant: Wears**: told that a script with no Wears line puts the usual outfit back, when on a written page it keeps what the page has them wear. The rule now says that.
- **Assistant: replies showed Markdown marks** (`**`, backticks, `#` headings) as typed.
- **Assistant: words changed, nothing drawn**: it said it was done after changing a page's shots. It now proposes generating or redrawing first.
- **Characters: a renamed character lost its @ name**: shots written `@pip` named nobody once Pip was renamed Pippa. A saved character keeps its @ name on rename, and its @ name box shows it after Save.
- **Write a new comic wrote its story into the open comic**: it was always told the open comic's pages, so a new story came back as `Issue: <the open comic>` with Place lines, refused as a new comic or added as a second cover. It is no longer told, and its script is offered as a new comic unless the open comic is still empty.
- **Show it the page ticked itself** on words like "look", "picture" or "start", and then turned a new comic into a revision of the open page. Only you tick it, and it shows only with Revise the open page, where it works.
- **A step the Assistant could not use vanished without a word**: the answer promised a step and left nothing to press. It now says why, with Try again.
- **The Assistant knew only ticked characters**: "Add Rosa" invented a new Rosa though Characters had one. A character the message names (@ name, whole name, or a first or last name only they have) is ticked under Cast and described to the model.
- **A long chat went past the model's memory** and came back as the server's refusal. The chat sent is cut to fit the loaded model's size, newest first and starting on your message, with a note under the chat; an answer cut off for lack of room says so.

- **Back up, Restore backup and Verify backup** did nothing, from Settings or the app menu: their work was started in the menu or window they were pressed in, which closes at once. They run again.
- **After Restore backup ▸ Reload no picture showed** (renders, thumbnails) until the app was restarted. They show again.
- **One-picture pages drawn as a page of panels.** A one-panel page (a cover, a splash) is now asked for as "One single full-page illustration: no panels, no borders, no gutters." with no "Panel 1" line, and a Style Lab test starts with "A single illustration filling the whole picture, no panels, no borders:" (left out of the Look a test gives the comic). Moss read "one full-page panel" and a comic look as a page of panels.
- **Generate all pages** that stops on a failed run says so in a message that stays until closed, where it was started, with the page and the reason; when it finishes it says so too. A run stopped in ComfyUI is said to be cancelled or interrupted there (it was "ComfyUI reported an error").
- **Ctrl+Shift+Enter** approves on the Page tab too (it worked only in Lettering), and says why when there is nothing to approve: no render yet, already approved, or another tab.
- **The Assistant beside the page under 1440 wide** takes at most a quarter of the window, and the right panel keeps 300 px: at 1280 the page was 217 px wide in Lettering and the Art tiles were cut. Lettering layer names no longer run under their sliders.

- **Trash**: why a thing was not put back now shows under its row in the Trash window (it was a message behind the window that stayed until closed). A deleted comic shows how many pages it had, and two things of one name show a closer time, so they can be told apart.
- **Page tab, Start from a layout**: a layout with fewer panels than the page has filled, or on a page with art drawn panel by panel, asks first and says what changes. Other layouts still go at once; Undo puts any back.
- **Start, Comics**: a comic with no saved page says "not started" (it said "no pages" while its Pages list showed the blank first page).
- **Import script**: a `Title:` line before Page 1 names the comic, as `Issue:` does. Lettering before any Page line says where it goes (it said "Start a Panel before adding lettering"). The preview shows chapters: where each starts in the page list, the chapter's name over its first page, and how many there are.
- **Edit**: Fix, Detail, Remove and Extend close the gear's settings, which stayed open over the Fix card while the answer was made.

- **Make a character with someone open in Characters** no longer writes over them: Open in Characters fills the open character only when the answer names them; anybody else opens as a new character.
- **Page setup**: the "Apply to every page" confirm closes if the Comic tab changes under it (the Assistant's Go opens a step's tab); confirming it then closed the app. The same holds for every confirm made inside a tab.
- **Art finished after the app closed** is kept: while ComfyUI draws a page, the comic folder keeps a note of the run (`pending-runs`); the next time the comic opens the picture is fetched from ComfyUI and put on its page, or a run that made nothing is said so.
- **Assistant in a long comic**: when the pages would take more than about 3,000 tokens, step by step lists in full only the open page and its neighbours, the pages the message names and the next page to write; the rest get one line. A 60-page comic was 25,600 tokens and no question fitted an 8,192-token model. A request that is still too long says so in words instead of the server's raw reply.
- **Edit opens on art**: when the take shown is lettered, Edit shows the newest art before lettering and says why (a Fix on a lettered take paints over its balloons). Pick the lettered take to edit it anyway.
- **Assistant's Cast list** shows characters saved after it opened, without a restart.
- **Style Lab in a new comic**: the test subject saves (the folder was not there yet).
- **Assistant characters**: Clothing is one outfit, the one worn most; an outfit for part of the story goes on its page (a summer daisy chain was drawn in the snow). A second reference picture of someone who has one is turned down (it drew the same front view again).
- **Lettering had no tools on a page without art.** The Lettering tab only said "Lettering needs page art", so on a new page nothing could be placed. It now shows the page's frames on white with the same tools (Speech, Shout, Thought, Caption, SFX): place, move, size and reword the lettering before the art exists. The words belong to the page and sit on top of the art once it is made.

- **Characters lost their description when a page named them two ways.** A page from a script or from "Write a new comic" named people plainly ("Mira"); one @ name added to it, by an Assistant step or the @ buttons under the shot box, made every plainly named person on the page be drawn alone with no description and no reference picture. Now such a page's names are turned into @ names: on import, when a step or a revision lands on it, and in the other panels when the first @ name is typed. A name counts where it starts with a capital, so "a black cat" does not name Rose Black. Pages that already mix the two are not changed; write their names with @.
- **Someone only talked about was drawn.** Import put a character on a page's cast when a balloon merely said their name, and the page prompt then described them. A character now joins a page when a shot names them or when they speak.
- **A new comic from a script had two covers.** A script's cover ("Page 1 — Cover", as the Assistant writes it) became a numbered page behind an empty Cover. A first page titled Cover, or headed `Cover` in place of a Page line, is now the comic's cover, and the page after it is Page 1. Imported into a comic that has a cover, it is set to replace that cover.
- **Assistant, step by step: a page added by a Write step took the open page's cast**, with what each wore there. It now starts with nobody; the script's own names and Wears lines fill it.
- **`Wears <name>: none` was read as no clothes.** It now means the usual outfit; `nothing` is no clothes.
- **@ names from "The" or a title.** "The Choir" was `@the`; it is `@choir`, and "Dr Mira Hale" is `@mira`. A character with an @ name of their own keeps it. A duplicated character gets an @ name of its own (`@mira2`) in place of sharing the original's.

- **Assistant, step by step: a Write step no longer loses a page's lettering.** The Assistant now sees each page's lettering under its panels, so a rewrite carries the balloons over. A script with no lettering lines at all leaves the page's lettering as it is, and the card says so; a script with fewer pieces than the page has says how many go, in orange, before Go. The step's result says what was kept or went.
- **Assistant: Stop frees the graphics card.** With "unload after every answer" on, a stopped answer left its model loaded, holding the memory ComfyUI needs; Stop now unloads it as a finished answer does.
- **Assistant, step by step**: the page form it is given named the speaker line "Name:", and a model copied that word as the speaker. The form now says "<the speaker's name>:" and shows a thought line.
- **Assistant, step by step**: an answer that was only its step line left an empty box with a Copy button in the chat.
- **Assistant**: when a model server answers with something that is not an answer, the message now shows what it said (or says the model may still be loading) in place of only "did not answer as a model server does".
- **Move data folder / Use the default folder**: the app restarts itself after either, and about one time in four the new copy failed while opening its window, so the app closed and did not come back (the library and the folder setting were right; starting it by hand worked). The new copy now waits for the old one to close first.
- **Assistant button** was missing in the tab row on Style Lab and Final proof: with the panel closed there, it could only be opened from another tab.
- **Light theme, Edit**: a tool's name under the pointer, and the chosen tool's icon and key letter, were too pale on white.
- **Settings, Assistant**: LM Studio or Ollama remembered without `/v1` at the end of its address was listed a second time under its address, with "chosen" on that copy only. It is one server, listed once.
- **Lettering**: Escape lets go of the chosen piece on the page as well as in the row above it, when a box beside the page had the keys.
- **Light theme**: words that were white or pale on a light ground are dark now: plain buttons, a toolbar button under the pointer, dialog and tour headings, error messages, the Stop button on a step, @ names, the "making art" box, the four art tiles under the pointer, the Edit tool groups' names, and the "no tools" badge in Settings.
- **Page tab, Art**: the hints on the four art tiles wrap instead of being cut off when the Assistant is open.
- **Assistant, step by step**: writing the cover without a Title line removed the title from it.
- **Final proof**: page cards read "1 · Cover", "2 · Page 1". A cover and a "Page N" now show their name alone.
- **Assistant, step by step**: when the model wrote two steps in one answer ("revise…", then "redraw…") only the last ran, so the panel was redrawn from its old shot. The first step runs now and the rest is dropped.
- **Assistant, step by step**: a Redraw that failed (ComfyUI not running) left the page switched to Panel by panel.
- **Assistant, step by step**: with "unload after every answer" on, the request after a quick step could reach the server while it was still unloading and the chat stopped on "Model is unloaded". It waits and asks again.
- **Assistant**: in a comic just made (nothing written or drawn yet), a script it writes is put in that comic by default instead of a second comic of the same name.
- **Assistant, Revise the open page**: asking for another number of panels ("make this a 3-panel page") was sent back to the model until it wrote the page's old count. It is now accepted, and the page is laid out again for it when applied.
- **Assistant**: a message with "picture", "image" or "render" in it ticked Show it the page, and on a page with nothing drawn yet the message was refused. It now goes without a picture.
- **Characters** opened from Style Lab showed a blank page: Style Lab's layout stayed on and hid it.
- **Tour**: Next on the Characters, Edit and Final proof steps now opens that tab; before, Characters stayed blank until another tab was opened.
- **Characters, Make a reference picture**: shown for a new character too (it is saved when Make tries is pressed); tries can be viewed full size and deleted; the picture's size can be picked; a saved style can be used instead of the comic's.
- **Style Lab**: the Test subject box is one line high again; it had grown to fill the column.
- **Approve** on a page drawn panel by panel approves the lettered take you have open. Before, it approved the page made from the panels, which has no words, so the book had none on that page.
- **Assistant**: an answer with a line in Japanese, Russian or other non-Latin script no longer crashes the step-by-step reader.
- **update.bat**: an update that changes `update.bat` itself no longer runs pieces of the new file after the pull.

### 1.0.0, the first version

- **Comic tabs**, left to right: Start (comics, page size, book details, export), Style Lab, Characters, Page, Edit, Lettering, Final proof. A short tour points at each part of the window.
- **Start**: new comic, import a script, rename, delete (to the comic trash); page size tiles and a custom size for every page; book details written into EPUB, CBZ and PDF.
- **Style Lab**: try a ComfyUI workflow (built-in Ideogram 4.6 or Moss, any model family ComfyUI has, or your own) with its settings and LoRAs on a test subject; compare tests side by side or with a slider; save, browse, rename, import and export styles as PNG; **Use settings for comic**.
- **Characters**: this comic's cast first, with @ names and pages; up to five named reference pictures each; **Make a reference picture** draws a character in the comic's look (front, side, back, face, turnaround).
- **Page**: panels from a layout or drawn by hand, snap guides, side grips, Reset panels and Fit to render; shots with @ names for who is drawn; art for the whole page or panel by panel; Remove text and balloons; Replace with character.
- **Edit**: select by box, lasso, object or words (SAM 3), paint and masks; Fix, Detail, Remove, Extend, Live, Regions, Guide (Krea 2 depth) and Reference; any model family ComfyUI has or your own edit workflow; answers kept as layers; **Use this one** for Lettering.
- **Lettering**: balloons, captions and sound effects placed by hand and styled (font, outline, opacity, blend), a lettering style per comic; drawn as placed or lettered by an image-edit model, compared side by side.
- **Final proof**: order, note and approve pages; export EPUB, CBZ, PDF (with bookmarks) or a folder of pictures; chapters; right-to-left books.
- **Assistant** (off until turned on): writes scripts with a model on your own computer, looks at a rendered page with a vision model, and works on a comic step by step (Go, Skip, Stop); per-comic chats.
- **Workflow** view: ComfyUI's editor inside the window, to use the workflow open there for the art or the lettering.
- **Settings**: ComfyUI address, the Assistant, the page format of a new comic, the data folder, backup, restore and verify; status lights for ComfyUI and the model server.
- **ComfyUI nodes**: Prompt2Panel Prompt (an optional prompt box for your own workflows), Prompt2Panel Krea 2 Guide and Prompt2Panel Depth (for Guide), installed with `install-comfyui-node.bat`. The built-in workflows need only ComfyUI's own nodes. The README shows where each node goes.
- Data in `%APPDATA%\prompt2panel\data` as plain JSON; backups as `Prompt2Panel_Backup_<date>.zip`. No account, no telemetry, no updater.
