"""Writes the starter characters a new user gets on first run: the bundled
snippets/characters folder at the repository root, which seed_data_dir
copies into an empty data folder. Run from the repo root:

    python scripts/make-starter-characters.py

Edit the list below and run again; ids and file names come from the names,
so a rerun rewrites the same files. Portraits in snippets/characters/images
are kept (made once, in the repo)."""
import json, os, re

AT = 1796500000000  # fixed, so a rerun changes nothing

CHARACTERS = [
    ("Mara", "woman", "early thirties", "short copper hair", "grey eyes", "red wool coat, scarf", "film noir", "watchful, dry humour", "detective, portrait"),
    ("Tobias", "man", "late sixties", "grey beard, white hair under a knit cap", "pale blue eyes", "yellow oilskin coat, heavy boots", "35mm film photo", "quiet, patient", "lighthouse keeper, sea"),
    ("Kaelen", "elf", "ageless, young adult look", "long silver braid", "amber eyes", "green hooded cloak, leather bracers, longbow", "fantasy oil painting", "calm, alert", "ranger, fantasy"),
    ("Juno", "android", "adult", "smooth white shell, no hair", "glowing teal eyes", "orange courier jacket, messenger bag", "clean sci-fi concept art", "curious, cheerful", "courier, sci-fi"),
]

def write(path, value):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(value, f, indent=2, ensure_ascii=False)

for i, (name, gender, age, hair, eyes, clothing, style, personality, tags) in enumerate(CHARACTERS):
    at = AT + 1000 + i
    cid = f"char_{at}_starter{i + 1}"
    file = f"snippets/characters/{name}_{cid}.json"
    tag_list = [t.strip() for t in tags.split(",")]
    # The portrait, if one has been made (generated once, kept in the repo).
    image = f"snippets/characters/images/{cid}_1.jpg"
    portrait = {"imagePath1": image} if os.path.exists(image) else {}
    write(file, {
        "name": name,
        "text": ", ".join([gender, age, hair, eyes, clothing, style, personality, tags]),
        "tags": ["character", name] + tag_list,
        "type": "character", "created": at, "modified": at,
        "characterData": {
            "id": cid, "name": name, "gender": gender, "age": age, "hair": hair,
            "eyes": eyes, "clothing": clothing, "style": style,
            "personality": personality, "tags": tags, "created": at,
            "modified": at, "genitals": "", "filePath": file, **portrait,
        },
    })

print(f"{len(CHARACTERS)} characters")
