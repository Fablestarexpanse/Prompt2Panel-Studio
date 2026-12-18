# Assistant

The **Assistant** is a chat with a language model that runs on your own computer, or on another one on your network. It writes comic scripts, revises a page, checks a page's picture against its script, and works on a comic step by step. It changes nothing in your library by itself: you look at what it wrote and press the button that uses it.

Prompt2Panel does not start a model server. Start one first, such as LM Studio or Ollama, and load a model in it.

![The Assistant, step by step](images/assistant.png)

**In short:** start LM Studio or Ollama with a model, tick **LLM assist**, pick a **Task**, and say what you want. In **Work on the comic, step by step** it proposes one step at a time; nothing runs until you press **Go**.

## Turning it on

1. Press **Assistant** (top right in Comic), and tick **LLM assist** in its panel (or **Use a language model** in **☰ ▸ Settings…**). Off, Prompt2Panel contacts no model server at all.
2. Open the settings (the gear in the panel, or **☰ ▸ Settings…**). Prompt2Panel looks at LM Studio and Ollama on this computer, and at every server you add under **Add a server** with a name and an address (anything with an OpenAI-style API, such as llama.cpp; for example `http://192.168.1.20:1234/v1`). **Look again** asks them all again.
3. Each server that answers lists its models. Press **Use** beside one to talk to it. LM Studio also says what each model can do: **tools**, **sees pictures**, how long a conversation it holds (**up to 128k**), and whether it is **loaded** now.

The light on the **Assistant** button is green when the chosen server answers and red when it does not. A server on this computer is checked every ten seconds; a server on another computer only while the Assistant panel is open, and its light is grey while the panel is closed.

## Settings

- **Let the model think first**: for a reasoning model. Ticked, the model can think before it writes; unticked, it is asked to answer at once, which is much faster.
- **Temperature**: 0 to 2. Empty leaves it to the server.
- **API key**: only if the server asks for one. Type it and press **Save key**. It is kept in your system's credential store (Windows Credential Manager, macOS Keychain) for that server only, never in the data folder, and it is sent only over https or to this computer. **Remove key** forgets it.
- **Free the graphics card**: ticked, LM Studio or Ollama is asked to unload the model as soon as it has finished an answer, and again each time you press **Generate**, so ComfyUI has the graphics card to itself. The next question to the model loads it again. If the model server does not answer within a few seconds, the picture is made anyway. **Unload now** does it at once, and waits up to a minute for a big model to leave.
- **Script rules**: **Open script rules folder** opens `assistant/tasks` in your data folder. A file there named `comic-script.md` replaces the built-in rules for writing a script.

## Using it

- **A new comic**: under **Cast**, tick the library characters the story is about; working in a comic, what a page's **Cast** says of a character (what they wear there, and the note) is given to the Assistant as that character's description on that page; Working in a comic, the Assistant is given that comic's look from **Style Lab** and writes to suit it; with no look set yet, the model picks a style, which becomes the new comic's look in Style Lab, to change there. Then describe the comic: who, where, what happens, how many pages. The script is checked, and a script the checker refuses is sent back to the model to fix. Nothing is added to your library until you press **Review and import**, look over the pages, and press **Create comic**. To put the pages into the comic that is open instead, choose it under **Put it in** and pick, for each page, where it goes or the page it replaces. With a comic open, the Assistant is told its pages and writes a `Place:` line on each page (for example `Place: replaces Page 1 — Cover`), so asking it to redo the cover replaces the cover. A cover comes as one splash panel with `Title:`, `Subtitle:` and `Credits:` lettering, and it never makes up names for the credits.
- **Revise the open page** (in the **Task** list): in the Comic view, rewrites the open page's script. It keeps the page's number of panels unless you ask for another ("make this a 3-panel page"); the page is then laid out again for that many when you press **Apply to page**, and Undo puts it back: the **Undo** button that shows beside **Applied** does the same as Undo over the page. Words that name another page ("on page 2…" with page 4 open) stop with a note to open that page first.
- **Check the page's render (vision model)**: sends the open page's picture and script to a model that can see pictures. The model first describes the picture without the script, then compares that description with the script, so it reports what is drawn rather than what the script says. It lists what does not match (a missing panel or character, wrong lettering) and changes nothing. Two passes take about twice as long.
- **Work on the comic, step by step** (in the **Task** list, in the Comic view): say what you want done in the open comic, for example "on page 2 panel 3, make the frozen face scream", or a whole run. The Assistant answers with one step at a time on a card: **Write** (a whole page's shots and lettering; a page that is not there yet is added, so a comic can be made from an empty one by asking for it), **Wears** (what a character wears on one page, in place of their usual outfit; the shots stay), **Undo** (takes the last change to a page's words or layout back), **Layout** (another number of panels for the page), **Revise** (a panel's new shot), **Generate** (the whole page), **Redraw** (one panel, from its shot), **Letter** (by hand, or with the model), **Check**, **Approve**, or **Open** a page (in Lettering or Edit when you ask to go there: "take me to lettering"). It calls pages by their own numbers, and a cover "the cover". Nothing runs until you press **Go**; **Skip** tells it you do not want that step, and it proposes another; **Stop** ends it (while a step runs, Stop also takes the ComfyUI run back). After each step it is told what happened and proposes the next: after a redraw it checks the page, and when the check finds the panel still wrong it rewrites the shot and redraws again. Type at any time to change the plan. A Write step on a page that has lettering: the Assistant sees the page's balloons and writes them again, so they stay, in their places. A script with no lettering lines leaves the page's lettering alone; one with fewer pieces than the page has says on the card how many go. Before **Go** you can change the words yourself: a Revise card has the new shot in a box, and a Write card has **Change the words before Go** with the page as a script. Words that cannot go on a page (an @ name nobody has) are refused with the reason and the card waits.

Tick the people of the comic under **Cast** first. They are written by @ name and drawn from their Characters description, so they look the same in every panel, and each joins the cast of the pages that name them. The Assistant leaves outfits out of the shots: a character is drawn in the usual outfit from Characters unless the page's Cast says otherwise, and when the story has them in something else ("on page 3 she is in pyjamas") it sets that page's **Wears** for you, with a Wears step or a `Wears @name:` line in the page it writes. With nobody ticked, people are only described in words and can change from panel to panel. A drawing step in a comic with no look says so on its card, with a link to Style Lab; the step waits while you set one. The newest step's row has a button for what you most likely want next: **Try again** after a step that failed, **Again** after a drawing step (another result; the one before stays under Renders), **Undo** after a change to the page's words or layout. If the model server cannot be reached after a step, **Ask again** on the error goes on from there. **Go** shows the tab the step works in: Lettering for a Letter step, Page for words, layout and art, and the tab named on an Open step. Check and Approve stay on the tab you are on (from Start, Style Lab, Characters or Final proof they go to Page). Each step runs the same way as its button: a revised shot is undone with Ctrl+Z, and every drawing step makes a new render, so the earlier ones stay. It cannot delete anything. Redraw makes the page a **Panel by panel** page, with its earlier art under the other panels. It works with any model, as each step is one line at the end of the answer (`Step: redraw page 2 panel 3`). A chat with steps in it opens on this task again after the app restarts. It is told the comic's cast by @ name and writes shots with them (`@rosa`, `@dex`); a revised shot with an @ name nobody has is sent back to it.

### Run to the end

A step card has a fourth button, **Run to the end…**. It runs that step and every step the Assistant proposes after it, with no Go between them: ask for "write, draw and letter every page" and press it on the first card.

A check list opens on the card first:

- **ComfyUI answers** and **an art workflow is chosen**: without these the run cannot start.
- **The comic has a look** and **who is ticked under Cast**: a warning only. Without a look, pages are drawn in the image model's plain style; with nobody ticked, people are described in words and can change from panel to panel.
- **Lettering**: **By hand** (your placed lettering, or the script's, drawn as placed), **With a model** (needs a lettering model chosen in the Lettering tab), or **None** (the pages are left for you to letter).
- **Check each page**: after a page is drawn the Assistant looks at it and may redraw a panel, once. It needs an Assistant model that can see pictures.
- **Art runs a page, at most** (3) and **Steps in all, at most** (80): the run stops at either, so a model that keeps redrawing cannot go on all night.

**Start the run** begins. A bar over the message box says which step it is on, with **Stop the run**; every step is still a row in the chat, with its result. At the end a row says what was done.

The run stops, and steps wait for your Go again, when:

- the Assistant says it is done;
- you press **Stop the run** (a ComfyUI run in progress is taken back), or write a message;
- a step fails (ComfyUI gone, a workflow error): the Assistant is asked what to do, and its next card waits for you;
- the Assistant asks you something in place of proposing a step;
- a Write step would take lettering off a page: the card waits, as it would by hand;
- a limit is reached.

It never approves a page: approving stays yours, in Final proof or on the page. Nothing is deleted by a run: every drawing step makes a new render and the earlier ones stay.
- **Show it the page** (beside **Send**, in the Comic view): sends the picture on screen in Page, Edit or Lettering (the render you have open, not only the preferred one) with your message, so a model that can see pictures looks at the page. Say what you want, for example "look at the page and fix anything that does not match the prompt": it lists what is off, then gives the page back with its shots rewritten so the next render gets them right, with **Apply to page**. It ticks itself when your message says look, picture, image, render or drawn; untick it to write a new comic. On a page with nothing drawn yet, your message goes without a picture. A model that cannot see pictures says so. The model's thinking is never shown, only its answer.

**Comic** at the top of the panel says which comic the Assistant works in: it sees that comic's pages, puts new pages there and keeps its chat with it. Choosing another comic opens it. It cannot be changed while an answer is being written.

**Each comic keeps its own chat.** In the Comic view the conversation is saved with the open comic (in its `comics/assistant-chat.json`), so after closing the app, or after the model server stops, opening that comic brings the chat back, and the model is sent it again with your next question: it remembers the pages it already wrote. Switching comics shows that comic's chat. **New chat** starts afresh; in a comic the chat you leave is kept under **Earlier chats** (above the conversation, with its first words and how many messages), and choosing one opens it again, keeping the one shown in its place. Changing the **Task** starts a new chat the same way. Earlier chats are kept in the comic's `comics/assistant-chats` folder. The bin beside an earlier chat deletes it: it goes to the comic's trash, and **Start ▸ Trash** puts it back. Switching comics while an answer is being written stops that answer.

**Resend** sends your last message again: its answer (or what went wrong) is taken off and a new one is written in its place. Use it after a failed request or for another try at the same question.

**Stop** ends an answer at once, and with **Unload after every answer** on, frees the graphics card as a finished answer does. A long answer is read to the end however long it takes, as long as the model keeps writing; a model that says nothing for ten minutes is given up on.

Your words, and the page you work on, go only to the server you chose. See also [Comic Pages](Comic-Pages) and [ComfyUI](ComfyUI).
