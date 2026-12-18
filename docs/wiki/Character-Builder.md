# Characters

![Characters](images/characters.png)

**In short:** press **New character**, describe what the model should draw every time, and save. Write its @ name (`@june`) in a panel's shot, and that panel is sent the description.

The **Characters** tab, after Style Lab, is where the cast is made. The list starts with **In this comic**: the characters on the open comic's pages, each with its @ name and the pages it is on ("@dex · pages 2–4, 6"), then those kept in the comic's folder; **Other characters** follow. Adding someone to a page from its Cast opens the tab, and **Save and add to page** or **Cancel** goes back to the page.

1. Fill in the fields (name, gender, age, hair, eyes, body, ears, tail, clothing, style, personality, genitals, tags). **Body** is skin, build and height ("dark brown skin, tall, wiry"). **Ears** and **Tail** are for animal people and fantasy races ("fox ears", "fluffy orange cat tail"). Only what you fill in goes into the prompt, except Personality and a "none" or "human" value, which never do. **Clothing** is the usual outfit: a page sends it unless its **Cast** says the character wears something else there. The private details are sent only on a page whose Cast says they wear nothing. **@ name (in shots)** is how a comic shot names the character, such as `@dex`; left blank it is the first name in lower case. Rename a saved character and it keeps the @ name its shots use (Pip renamed Pippa stays `@pip`; the box shows it, and you can change it there). Two characters cannot have the same @ name, and a copy starts with its own first name's.
2. Add pictures if you have them: a **Profile picture**, shown in the library and the cast, and up to four **Reference pictures** for model edits, one look each: a character sheet, a winter outfit, armour for the battle pages. Give each a name in the box under its title; that name is how it is listed wherever a picture is picked (Replace with character and Reference in the Edit tab, Replace characters on the Page tab, Give to a character). When nothing says which, the first reference picture is used. A new empty slot shows once the ones before it are filled. **Project folder** keeps the character with one comic, or leave it under **Shared characters**.
3. Save. The character is kept in the library on the left. You can sort characters into folders of their own (one per comic or per character, with their notes); they stay characters everywhere: in this tab, Cast, Give to a character and the Edit tab.

From here you can also duplicate or delete a character, copy its prompt, and export it as Markdown.

From **Comic → Page → Cast**, **New character** opens this tab. Choose **Save and add to page** to save the character and add them to that page’s cast.

## Ask the Assistant

In the Assistant panel, choose **Make a character** in the **Task** list and describe who you want. Its answer can be saved with the open comic, or put in this editor unsaved with **Open in Characters**. With a character open here, the Assistant works on that one: ask it to fill in what is empty, or to change a field. An answer about somebody else (a new character) opens as a new character, so the open one is never written over. See [Assistant](Assistant).

## Make a reference picture

A character can be drawn in the open comic's look, so it looks the same in every panel. Under **Character images**, pick a view (**Front**, **Side**, **Back**, **Face close-up** or **Turnaround sheet**) and press **Make 4 tries**. A new or changed character is saved first, since the tries are drawn from what is saved.

- **Style**: *This comic's style (Style Lab)* draws with the comic's Style Lab settings (pick a test in Style Lab and press **Use settings for comic** first). Any saved style can be picked instead; its workflow and look are used for these tries only.
- **Size**: **Portrait** (832 × 1216), **Square** (1024 × 1024) or **Wide** (1536 × 1024). Each view starts at its own: Portrait for a full body, Square for a face, Wide for a turnaround.

The tries are drawn one after another, each with its own seed. Click a try, then **Keep as reference N** (the next free reference slot), **Use as profile picture**, **View** (full size; double-clicking a try does the same) or **Delete**. Tries are kept per character and view in the comic's `character-references` folder, never among its pages.
