# Character Builder

The builder is the Comic view's **Characters** tab, after Style Lab. The list starts with **In this comic**: the characters on the open comic's pages, each with its @ name and the pages it is on ("@dex · pages 2–4, 6"), then those kept in the comic's folder; **Other characters** follow. Adding someone to a page from its Cast opens the tab, and **Save and add to page** or **Cancel** goes back to the page.

1. Fill in the fields (name, gender, age, hair, eyes, body, ears, tail, clothing, style, personality, tags). **Body** is skin, build and height ("dark brown skin, tall, wiry"). **Ears** and **Tail** are for animal people and fantasy races ("fox ears", "fluffy orange cat tail"). Only what you fill in goes into the prompt, except Personality and a "none" or "human" value, which never do. **@ name (in shots)** is how a comic shot names the character, such as `@dex`; left blank it is the first name in lower case. Two characters cannot have the same @ name, and a copy starts with its own first name's.
2. Add pictures if you have them: a **Display image** for the card, and up to four **Reference pictures** for model edits, one look each: a character sheet, a winter outfit, armour for the battle pages. Give each a name in the box under its title; that name is how it is listed wherever a picture is picked (Replace with character and Reference in the Edit tab, Replace characters on the Page tab, Give to a character). When nothing says which, the first reference picture is used. A new empty slot shows once the ones before it are filled. **Project folder** keeps the character with one comic, or leave it under **Shared characters**.
3. Save. The character is kept in the library on the left of the builder and appears in the main library under the `characters` folder as a snippet. You can sort characters into folders of their own inside `characters` (one per comic or per character, with their notes); they stay characters everywhere: in the builder, Cast, Give to a character and the Edit tab.
4. **Add to board** puts the character on the open board as a card. If the character has a picture, the card shows its first picture at the left edge.

From the builder you can also duplicate or delete a character, copy its prompt, and export it as Markdown.

From **Comic → Page → Cast**, **New character** opens the same builder. Choose **Save and add to page** to save the character and add them to that page’s cast.

## Make a reference picture

A saved character can be drawn in the open comic's look, so it looks the same in every panel. Under **Character images**, pick a view (**Front**, **Side**, **Back**, **Face close-up** or **Turnaround sheet**) and press **Make 4 tries**. The tries are drawn one after another with the comic's Style Lab settings (pick a test in Style Lab and press **Use settings for comic** first), from the character's fields and the comic's look, each with its own seed. Click a try, then **Keep as reference N** (the next free reference slot) or **Use as profile picture**. Tries are kept per character and view in the comic's `character-references` folder, never among its pages.
