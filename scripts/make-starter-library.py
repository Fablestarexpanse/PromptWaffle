"""Writes the starter library a new user gets on first run: the bundled
snippets/, boards/ and wildcards/ folders at the repository root, which
seed_data_dir copies into an empty data folder. Run from the repo root:

    python scripts/make-starter-library.py

Edit the lists below and run again; ids and file names come from the text,
so a rerun rewrites the same files."""
import json, os, re, shutil

AT = 1796500000000  # fixed, so a rerun changes nothing
ISO = "2026-12-05T00:00:00.000Z"

SNIPPETS = {
    "Subjects": [
        ("lighthouse keeper", "weathered lighthouse keeper, grey beard, yellow oilskin coat", ["person", "portrait"]),
        ("violinist", "young violinist, eyes closed, lost in the music", ["person", "music"]),
        ("sleeping fox", "red fox curled up asleep in fallen leaves", ["animal", "autumn"]),
        ("vintage motorcycle", "vintage motorcycle, chrome details, worn leather seat", ["object", "vehicle"]),
        ("bowl of ramen", "steaming bowl of ramen, soft-boiled egg, chopsticks resting on the rim", ["food"]),
    ],
    "Places": [
        ("rainy city street", "rain-soaked city street at night, neon signs reflected in puddles", ["city", "night"]),
        ("ancient forest", "ancient forest, moss-covered trees, shafts of light through mist", ["nature", "forest"]),
        ("harbour town", "quiet harbour town, whitewashed houses, fishing boats at anchor", ["town", "sea"]),
        ("desert canyon", "desert canyon, layered red rock, long shadows", ["nature", "desert"]),
        ("old bookshop", "cosy old bookshop, crowded shelves, a single reading lamp", ["interior"]),
        ("derelict space station", "derelict space station, flickering lights, floating debris", ["sci-fi", "interior"]),
    ],
    "Lighting": [
        ("golden hour", "golden hour, warm low sun, long soft shadows", ["light", "warm"]),
        ("window light", "soft window light from the left, gentle falloff", ["light", "soft"]),
        ("rim light", "dramatic rim light, deep shadows, high contrast", ["light", "dramatic"]),
        ("overcast", "overcast sky, even diffused light, muted colours", ["light", "soft"]),
        ("neon glow", "neon glow, magenta and cyan, wet reflections", ["light", "night"]),
    ],
    "Camera": [
        ("close-up portrait", "close-up portrait, 85mm lens, shallow depth of field", ["camera", "portrait"]),
        ("wide shot", "wide establishing shot, 24mm lens, deep focus", ["camera", "wide"]),
        ("low angle", "low angle, looking up at the subject", ["camera", "angle"]),
        ("top-down", "top-down view, flat lay, neatly arranged", ["camera", "angle"]),
        ("macro", "macro shot, extreme detail, creamy background blur", ["camera", "detail"]),
    ],
    "Style": [
        ("35mm film", "35mm film photo, natural grain, slightly faded colours", ["style", "photo"]),
        ("watercolour", "watercolour illustration, loose brushwork, paper texture", ["style", "painting"]),
        ("oil painting", "oil painting, visible brushstrokes, rich colour", ["style", "painting"]),
        ("flat vector", "clean vector illustration, flat colours, bold shapes", ["style", "illustration"]),
        ("film noir", "black and white, film noir, hard shadows", ["style", "photo"]),
        ("storybook", "children's storybook illustration, soft colours, gentle detail", ["style", "illustration"]),
    ],
    "Finishing": [
        ("sharp and detailed", "highly detailed, sharp focus", ["quality"]),
        ("cinematic", "cinematic composition, rule of thirds", ["composition"]),
        ("teal and amber", "muted palette, teal and amber", ["colour"]),
        ("weighted detail", "(intricate texture:1.2), (soft background:0.8)", ["quality", "weights"]),
    ],
}

# name, gender, age, hair, eyes, clothing, style, personality, tags
CHARACTERS = [
    ("Mara", "woman", "early thirties", "short copper hair", "grey eyes", "red wool coat, scarf", "film noir", "watchful, dry humour", "detective, portrait"),
    ("Tobias", "man", "late sixties", "grey beard, white hair under a knit cap", "pale blue eyes", "yellow oilskin coat, heavy boots", "35mm film photo", "quiet, patient", "lighthouse keeper, sea"),
    ("Kaelen", "elf", "ageless, young adult look", "long silver braid", "amber eyes", "green hooded cloak, leather bracers, longbow", "fantasy oil painting", "calm, alert", "ranger, fantasy"),
    ("Juno", "android", "adult", "smooth white shell, no hair", "glowing teal eyes", "orange courier jacket, messenger bag", "clean sci-fi concept art", "curious, cheerful", "courier, sci-fi"),
]

# board: (id, name, file, rows). A row is cards left to right; "+" before a
# name snaps that card onto the one before it (one phrase, no comma).
C = {"Subjects": "#E74C3C", "Places": "#3498DB", "Lighting": "#F39C12", "Camera": "#2ECC71", "Style": "#9B59B6", "Finishing": "#1ABC9C"}
BOARDS = [
    ("board-default", "Night portrait", "night_portrait.json", [
        ["Subjects/lighthouse keeper", "+Places/rainy city street"],
        ["Lighting/neon glow", "Camera/close-up portrait"],
        ["Style/35mm film", "+Finishing/teal and amber"],
    ]),
    ("board-starter-forest", "Forest landscape", "forest_landscape.json", [
        ["Places/ancient forest", "Lighting/golden hour"],
        ["Camera/wide shot", "Style/oil painting"],
        ["Finishing/cinematic"],
    ]),
    ("board-starter-fox", "Storybook fox", "storybook_fox.json", [
        ["Subjects/sleeping fox", "+Places/ancient forest"],
        ["Lighting/overcast", "Style/storybook"],
    ]),
    ("board-starter-ramen", "Food photo", "food_photo.json", [
        ["Subjects/bowl of ramen", "Camera/top-down"],
        ["Lighting/window light", "Finishing/sharp and detailed"],
    ]),
]

WILDCARDS = {
    "character/age.txt": ["child", "teenager", "young adult", "in their thirties", "middle-aged", "in their sixties", "elderly"],
    "character/gender.txt": ["man", "woman", "non-binary person"],
    "character/hair_color.txt": ["blonde", "light brown", "dark brown", "black", "auburn", "copper red", "grey", "white", "silver", "pastel pink", "deep blue"],
    "character/hair_style.txt": ["long straight hair", "long wavy hair", "short cropped hair", "curly hair", "shoulder-length bob", "ponytail", "braided hair", "messy bun", "shaved sides", "afro", "blunt bob", "classic bob", "lob (long bob)", "asymmetrical bob", "A-line bob", "stacked bob", "shaggy bob", "bixie (bob + pixie)", "pixie cut", "long pixie", "mixie (mullet + pixie)", "modern shag", "70s shag", "wolf cut", "butterfly cut", "octopus cut", "hime cut", "pageboy", "wedge cut", "feathered layers", "choppy layers", "long face-framing layers", "straight blunt cut", "curtain bangs", "micro bangs", "wispy bangs", "side-swept bangs", "curly shag", "tapered afro", "tapered cut", "classic fade", "low fade", "mid fade", "high fade", "skin fade", "burst fade", "drop fade", "temple fade", "undercut", "disconnected undercut", "slick back", "pompadour", "quiff", "French crop", "Caesar cut", "crew cut", "buzz cut", "flat top", "mohawk"],
    "character/eye_color.txt": ["blue eyes", "brown eyes", "green eyes", "grey eyes", "hazel eyes", "amber eyes", "dark eyes", "light blue eyes", "ice blue eyes", "sky blue eyes", "steel blue eyes", "midnight blue eyes", "navy blue eyes", "teal eyes", "turquoise eyes", "aqua eyes", "sea green eyes", "mint green eyes", "lime green eyes", "emerald green eyes", "forest green eyes", "olive green eyes", "moss green eyes", "golden hazel eyes", "honey eyes", "light brown eyes", "golden brown eyes", "medium brown eyes", "dark brown eyes", "chestnut eyes", "chocolate brown eyes", "coffee brown eyes", "espresso brown eyes", "walnut brown eyes", "copper brown eyes", "light gray eyes", "slate gray eyes", "steel gray eyes", "gunmetal gray eyes", "silver eyes", "gold eyes", "violet eyes", "lavender eyes", "amethyst eyes", "lilac eyes", "indigo eyes", "ruby red eyes", "topaz eyes", "citrine eyes", "black eyes", "heterochromia (odd eyes)", "sectoral heterochromia", "central heterochromia (gold ring)"],
    "clothing/style.txt": ["casual", "formal", "streetwear", "workwear", "vintage 1950s", "bohemian", "military", "fantasy adventurer", "sci-fi", "sportswear"],
    "clothing/type.txt": ["linen shirt", "wool coat", "leather jacket", "summer dress", "tailored suit", "knitted jumper", "hooded cloak", "denim jacket", "raincoat", "kimono"],
    "scene/lighting.txt": ["golden hour", "soft window light", "overcast daylight", "dramatic rim light", "candlelight", "neon glow", "moonlight", "harsh midday sun", "foggy dawn", "studio softbox"],
    "scene/setting.txt": ["city street", "ancient forest", "mountain lake", "desert canyon", "harbour town", "old library", "rooftop garden", "night market", "snowy village", "space station", "underwater reef"],
}

def slug(name):
    return re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")

def write(path, value):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(value, f, indent=2, ensure_ascii=False)

shutil.rmtree("snippets/Start Here", ignore_errors=True)
paths, n = {}, 0
for folder, items in SNIPPETS.items():
    for name, text, tags in items:
        n += 1
        rel = f"{folder}/{slug(name)}.json"
        paths[f"{folder}/{name}"] = rel
        write(f"snippets/{rel}", {
            "id": f"starter_{slug(name)}", "text": text, "tags": tags,
            "created": AT + n, "modified": AT + n, "title": text,
            "description": "", "category": folder, "version": "1.0",
        })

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

W, H, GAP = 300, 150, 60
listed = []
for b, (bid, name, file, rows) in enumerate(BOARDS):
    cards = []
    for r, row in enumerate(rows):
        x = 40
        for key in row:
            snap = key.startswith("+")
            key = key.lstrip("+")
            if cards and not snap and x > 40:
                x += GAP
            card = {
                "id": f"card-starter-{b + 1}-{len(cards) + 1}", "snippetPath": paths[key],
                "x": x, "y": 40 + r * (H + 52), "width": W, "height": H,
                "locked": False, "color": C[key.split("/")[0]],
            }
            if snap:
                card["linkedTo"] = cards[-1]["id"]
                card["linkLocked"] = True
            cards.append(card)
            x += W
    board = {"id": bid, "name": name, "tags": [], "cards": cards, "groups": [],
             "images": [], "createdAt": ISO, "modifiedAt": ISO}
    write(f"snippets/{file}", board)
    listed.append({**board, "filePath": file})
    if bid == "board-default":
        # Its presence is what tells Store::startup this is not a first run.
        write("boards/Default Board.json", board)
write("boards/boards.json", listed)

for rel, lines in WILDCARDS.items():
    with open(f"wildcards/{rel}", "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
print(f"{n} snippets, {len(CHARACTERS)} characters, {len(BOARDS)} boards, {len(WILDCARDS)} wildcard lists")
