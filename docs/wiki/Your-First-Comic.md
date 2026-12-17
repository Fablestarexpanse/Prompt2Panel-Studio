# Your First Comic

This page makes a two-page comic, **The Last Lamp**, from start to finish. Every picture on it comes from that comic. Follow along with your own story, or paste the script below and make the same one.

![The finished comic: two pages](images/the-last-lamp.jpg)

You need Prompt2Panel running ([Getting Started](Getting-Started)) and ComfyUI open with a model that draws pictures ([ComfyUI](ComfyUI)). The whole comic takes about half an hour, most of it waiting for pictures.

![The steps, from idea to book](images/flow.png)

## 1. Start: bring in the script

![Start](images/start.png)

1. Open **Comic** on the rail. It opens on **Start**.
2. Press **Import script…**.
3. Paste the script below into the box, or write your own. The preview on the right shows each page's panels as you type.
4. Leave **Put it in** on **A new comic** and press **Create comic**. The comic opens on a **Cover** with its title (the script's own, if its first page is a cover); the script's pages follow as Page 1, Page 2.

![Import a script](images/import.png)

```text
Issue: The Last Lamp
Style: Warm storybook comic art, soft confident ink lines, painterly colour, deep night blues and lamplight gold
Genre: Adventure
Rating: Everyone
Page 1 — The Storm
Scene: A tall white lighthouse on a rocky island at night, in a howling storm
Layout: 1 / 2
Panel 1: Wide shot of the lighthouse on its rock, huge waves crashing below, its great lamp flickering out.
Caption: The lamp had burned for a hundred years.
Panel 2: Inside the lamp room, @june holds a small lantern up to the dark lamp, rain streaming down the tall windows.
June [left]: Not tonight. Not with a ship out there.
Panel 3: @bolt perches on the lamp's brass frame, peering into a broken gear with its glowing eyes.
Bolt [right]: Beep-hoo! Found it!
SFX: CLICK
Page 2 — The Ship
Scene: The lamp room at the top of the lighthouse, the storm outside the windows
Layout: 1 / 2
Panel 1: The great lamp blazes back to life, a golden beam sweeping over the dark sea toward a small fishing boat.
SFX: VWOOM
Panel 2: Close on @june laughing, hair blown loose, holding @bolt up in both hands.
June: You clever little kettle!
Panel 3: Morning on a calm sea: @june and @bolt share a cup of tea on the lighthouse balcony, the fishing boat safe in the harbour below.
Caption: The lamp still burns.
```

How to read it: `Layout: 1 / 2` means one wide panel on top and two below. `Panel 1:` is what the panel shows (its *shot*). The lines under a panel are its words: `June [left]:` is a speech balloon on the left, `Caption:` a box, `SFX:` a sound effect. `@june` and `@bolt` name characters, made in step 3. To have a language model write a script for you, see [Assistant](Assistant).

## 2. Style Lab: find the look

![Style Lab](images/stylelab.png)

1. Open **Style Lab**.
2. Pick a **Workflow**: one that comes with Prompt2Panel, such as **Ideogram 4.6** (its model must be in ComfyUI), or any workflow of your own. [ComfyUI](ComfyUI) says what each needs.
3. Write a **Test subject**, for example *a young woman lighthouse keeper with a lantern and a small brass robot owl*. The **Look** is already there from the script's `Style:` line.
4. Press **Generate test**. Change the look or workflow and test again until you like it. **Compare** shows two tests side by side.
5. Press **Use settings for comic**. Every page now draws with this workflow and look.

## 3. Characters: the cast

![Characters](images/characters.png)

1. Open **Characters** and press **New character**.
2. Fill in what the model should draw every time: *June Marlow, female, late 20s, wind-tossed copper hair in a loose braid, green eyes, freckles, yellow oilskin raincoat over a cream knit sweater*. Leave **@ name** blank and it is `@june`.
3. Press **Save character**. Make **Bolt** the same way: *a small brass robot owl the size of a teapot, riveted copper feathers, round glowing amber lens eyes*.
4. Optional: under **Make a reference picture**, press **Front** and **Make 4 tries**, then keep the one you like as a reference or profile picture.

Now any shot that says `@june` sends June's description with it, and only that panel gets it.

## 4. Page: draw the art

![The window, on the Page tab](images/window.png)

1. Open **Page** and pick **Page 1** in the Pages list.
2. Click a panel to see its shot on the right. Change the words if you like.
3. In the **Art** card, keep **Whole page** and press **Generate page**. The new picture shows on the page and joins the **Renders** strip.
4. Not right? Press **Generate page** again, or change a shot first. Every try is kept.

**Panel by panel** draws each panel alone, at its own shape, which often gives cleaner panels. Page 2 of this comic was made that way:

![Drawing panel by panel](images/page-panels.png)

1. In **Art**, press **Panel by panel**.
2. Press **All panels (3)**, or choose a panel and press **Generate panel**. Each panel's pictures are kept under **Tries**.
3. Press **Make page →** to join the panels into one page.

## 5. Edit: fix part of a picture (optional)

![Edit](images/edit.png)

1. Open **Edit**.
2. Drag a box round what you want to change. Here: Bolt on the rocks.
3. Type what it should become: *a small brass robot owl wearing a tiny knitted red scarf*.
4. Set **Strength** to about 60% to keep the shapes, and press **Refine**.
5. Drag the line across the selection to compare. Press **Keep** to keep it, **Again** for another try.

[Comic Edit](Comic-Edit) has every tool.

## 6. Lettering: put the words on

![Lettering](images/lettering.png)

1. Open **Lettering**. The script's words are already on the page.
2. Drag a balloon to move it; drag its dot to point the tail at the speaker.
3. Press **Draw as placed**. A lettered copy of the page is made; the art stays as it was.
4. Press **Approve page**. Do the same for page 2.

**Letter with model** asks an image-edit model to letter the page instead, shown beside yours to compare.

## 7. Final proof: export the book

![Final proof](images/proof.png)

1. Open **Final proof**. Both pages show a tick: approved.
2. Fill in **Book details** if you like: title, writer, genre.
3. Choose a format under **Export book** (CBZ for comic reader apps, EPUB for e-readers and phones, PDF for print, or a folder of numbered pictures) and press **Export book**.

That is the whole comic. To change anything later, open its tab again: nothing is thrown away.

## Ask the Assistant

![The Assistant](images/assistant.png)

With a language model running on your computer (LM Studio, Ollama), the **Assistant** can write the script and do these steps for you, one at a time. Here it was asked to make Bolt look proud in page 1 panel 3: it proposes a redraw and waits. **Go** runs it, **Skip** asks for something else, **Stop** ends. See [Assistant](Assistant).
