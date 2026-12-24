"""Build the window's marks from the selected direction, G, the script table.

Run from this folder: `python3 build.py`. It needs Pillow.

The window has a dark and a light theme, which differ in colours and drawn marks alone. The
dark theme's marks are in this folder and the light theme's in `light/`. The dice, the stamps
of a roll's result and the flash stand on the tray, which is the same in both themes, so they
are drawn once, here: the dice in `dice/`, from every face that VectorCraft drew turning and
at rest (`gen_dice.py --every-face`), and the stamps from `gen_stamps.py`.

Most marks are the drawn elements of round 1, `art/rounds/01-conversation/elements/`: the
dark theme's are D's (`b-*`) and the light theme's E's paper (`m-*-paper`, `a-*`), as the
studies' boards pair them. They are reduced from 480 pixels to twice the size the window
draws them at. The rest are drawn here in each theme's colours, for what the studies do not
draw: a fourth PC's token, the marks of a withdrawal and of an outcome, the marks of a scene
that has ended and of a seat the window no longer plays, the mark of the entries that arrived
below the reader. An empty seat's mark, and the broken outline of its card and of words only
some seats see, as a nine-slice image, are drawn once, in white, for the window to tint.
The sitting panel's marks, ending the scene and leaving, are round 2's drawn elements
(`art/rounds/02-journal/elements/`), F's, in each theme. The marks of what is heard from
another place and of a whisper not made out are round 3's
(`art/rounds/03-perspective/elements/`).
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ELEMENTS = HERE.parent.parent / "art/rounds/01-conversation/elements"
JOURNAL = HERE.parent.parent / "art/rounds/02-journal/elements"
PERSPECTIVE = HERE.parent.parent / "art/rounds/03-perspective/elements"
# Drawn here at this size, then reduced, as the studies' elements were exported at 480.
BIG = 512
# Each mark's size in pixels: twice the size the window draws it at, so it stays sharp at
# a scale factor of 2.
TOKEN = 48
MARK = 32
NOTICE = 48
# The stamp of a roll's result, beside its words in the pill, and the flash behind a success.
STAMP = 48
FLASH = 256
# The dice's sheets (window/src/tray.rs reads the same numbers): each pose cut to the middle
# 0.8 of its artboard, where every pose of the cube stays, in a cell of 128 pixels, eight
# cells across and eight down.
CUT = 0.1
CELL = 128
COLUMNS, ROWS = 8, 8
POSES_A, POSES_B = 28, 36

# Each theme's colours (window/src/theme.rs) and its elements. `fourth` is the fourth PC's
# token, which the studies do not draw.
DARK = dict(
    folder=HERE,
    ink=(0xF1, 0xE7, 0xD3),
    soft=(0xA8, 0x9A, 0x82),
    accent=(0xE8, 0xA3, 0x3D),
    open=(0xE8, 0xA3, 0x3D),
    fourth=(0xC4, 0x9B, 0xD6),
    elements={
        "token-gm": "b-token-gm",
        "token-you": "b-token-ilse",
        "token-second": "b-token-garrow",
        "token-third": "b-token-maren",
        "token-npc": "b-token-npc",
        "attempt": "b-attempt",
        "pass": "b-pass",
        "private": "b-private",
        "said": "b-said",
        "waiting": "b-waiting",
        "question": "m-question-dark",
        "answer": "m-answer-dark",
    },
    sitting={
        "end": "end-dark",
        "leave": "leave-dark",
        "journal": "journal-dark",
        "note": "note-dark",
        "keep": "keep-dark",
        "goto": "goto-dark",
        "up": "up-dark",
        "down": "down-dark",
        "remove": "remove-dark",
    },
    perspective={"heard": "heard-dark", "whisper": "whisper-dark"},
    spine="a-spine-dark",
    ribbon="b-ribbon-dark",
)
LIGHT = dict(
    folder=HERE / "light",
    ink=(0x2B, 0x21, 0x18),
    soft=(0x6B, 0x5D, 0x4B),
    accent=(0x7B, 0x2D, 0x22),
    open=(0xA0, 0x4A, 0x17),
    # Lighter than the fourth PC's name, as the paper's other tokens are lighter than
    # theirs.
    fourth=(0x8E, 0x5E, 0xA8),
    elements={
        "token-gm": "m-token-gm-paper",
        "token-you": "m-token-ilse-paper",
        "token-second": "m-token-garrow-paper",
        "token-third": "m-token-maren-paper",
        "token-npc": "m-token-npc-paper",
        "attempt": "a-attempt",
        "pass": "a-pass",
        "private": "a-private",
        "said": "m-said-paper",
        "waiting": "m-waiting-paper",
        "question": "m-question-paper",
        "answer": "m-answer-paper",
    },
    sitting={
        "end": "end-paper",
        "leave": "leave-paper",
        "journal": "journal-paper",
        "note": "note-paper",
        "keep": "keep-paper",
        "goto": "goto-paper",
        "up": "up-paper",
        "down": "down-paper",
        "remove": "remove-paper",
    },
    perspective={"heard": "heard-paper", "whisper": "whisper-paper"},
    spine="a-spine-paper",
    ribbon="b-ribbon-paper",
)


def sitting(theme) -> None:
    """The sitting panel's marks, ending the scene and leaving, and the journal's, its book,
    a note of the owner's own, keeping, and going to a note's moment, moving it up or down
    and deleting it, from round 2's drawn elements
    (`art/rounds/02-journal/elements/`), as direction F draws them; and the journal's stitched
    spine and the ribbon it folds to, at half their drawn size."""
    for name, element in theme["sitting"].items():
        reduce_from(JOURNAL / f"{element}.png", theme["folder"] / f"{name}.png", NOTICE)
    for name in ("spine", "ribbon"):
        image = Image.open(JOURNAL / f"{theme[name]}.png").convert("RGBA")
        half = (image.width // 2, image.height // 2)
        image.resize(half, Image.LANCZOS).save(theme["folder"] / f"{name}.png")


def reduce(path: Path, element: str, size: int) -> None:
    image = Image.open(ELEMENTS / f"{element}.png").convert("RGBA")
    image.resize((size, size), Image.LANCZOS).save(path)


def drawn(path: Path, draw, size: int) -> None:
    image = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
    draw(ImageDraw.Draw(image))
    image.resize((size, size), Image.LANCZOS).save(path)


def token_fourth(theme):
    def draw(pen) -> None:
        # A fourth PC's token: a pentagon in its own colour, as the others are filled shapes.
        centre, radius = BIG / 2, BIG * 0.42
        points = [
            (
                centre + radius * math.cos(math.radians(-90 + 72 * k)),
                centre + 18 + radius * math.sin(math.radians(-90 + 72 * k)),
            )
            for k in range(5)
        ]
        pen.polygon(points, fill=theme["fourth"])

    return draw


def withdrawal(theme):
    def draw(pen) -> None:
        # The attempt's arrow, struck through: the attempt is not made.
        pen.line((70, 256, 370, 256), fill=theme["soft"], width=40)
        pen.polygon([(350, 166), (452, 256), (350, 346)], fill=theme["soft"])
        pen.line((130, 420, 382, 92), fill=theme["ink"], width=34)

    return draw


def outcome(theme):
    def draw(pen) -> None:
        # What happens: a filled diamond over a rule, the GM telling what follows.
        pen.polygon([(256, 70), (420, 234), (256, 398), (92, 234)], outline=theme["ink"], width=30)
        pen.polygon([(256, 160), (330, 234), (256, 308), (182, 234)], fill=theme["accent"])
        pen.line((60, 450, 452, 450), fill=theme["ink"], width=30)

    return draw


def ended(theme):
    def draw(pen) -> None:
        # The scene has ended: a closed book's spine, two rules and a full stop.
        soft = theme["soft"]
        pen.rounded_rectangle((86, 86, 426, 426), radius=48, outline=soft, width=30)
        pen.line((150, 200, 362, 200), fill=soft, width=30)
        pen.line((150, 280, 300, 280), fill=soft, width=30)
        pen.ellipse((330, 262, 372, 304), fill=soft)

    return draw


def not_yours(theme):
    def draw(pen) -> None:
        # The seat is no longer played here: the open seat's outline, broken, with a door ajar.
        accent = theme["accent"]
        for start in range(0, 360, 45):
            pen.arc((70, 70, 442, 442), start, start + 28, fill=accent, width=30)
        pen.line((256, 150, 256, 300), fill=accent, width=36)
        pen.ellipse((232, 340, 280, 388), fill=accent)

    return draw


def below(theme):
    def draw(pen) -> None:
        # Entries arrived below the reader: an arrow down onto a rule, the newest entry's end,
        # in the colour of what asks for the owner, as the unread mark is drawn.
        open_ = theme["open"]
        pen.line((256, 60, 256, 330), fill=open_, width=46)
        pen.polygon([(120, 250), (392, 250), (256, 400)], fill=open_)
        pen.line((80, 452, 432, 452), fill=open_, width=40)

    return draw


def vacant() -> None:
    """An empty seat, as F draws it: round 2's mark of a vacant seat, and the broken outline,
    which its card turns to and which stands round words only some seats see, both in white,
    once for both themes. The window tints each."""
    image = Image.open(JOURNAL / "vacant-dark.png").convert("RGBA")
    white = Image.new("RGBA", image.size, (255, 255, 255, 0))
    white.putalpha(image.getchannel("A"))
    white.resize((NOTICE, NOTICE), Image.LANCZOS).save(HERE / "vacant.png")
    dashed((255, 255, 255), HERE / "seat-outline.png")


def dashed(colour, path: Path) -> None:
    """The broken outline, in `colour`, at `path`: a dashed outline 1.5 wide, with dashes of 10
    and gaps of 8 and corners of radius 10, as the studies draw it. It is a nine-slice image of
    60 pixels whose corners are 12 and whose sides, 36 long, hold two dashes and two gaps, so
    the sides repeat without a seam. Drawn at four times the size, then reduced."""
    scale = 4
    side, corner = 60 * scale, 12 * scale
    radius, width = 10 * scale, 6
    image = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    pen = ImageDraw.Draw(image)
    pen.rounded_rectangle((0, 0, side - 1, side - 1), radius=radius, outline=colour, width=width)
    clear = (0, 0, 0, 0)
    for start in (corner + 10 * scale, corner + 28 * scale):
        end = start + 8 * scale - 1
        pen.rectangle((start, 0, end, width), fill=clear)
        pen.rectangle((start, side - width - 1, end, side - 1), fill=clear)
        pen.rectangle((0, start, width, end), fill=clear)
        pen.rectangle((side - width - 1, start, side - 1, end), fill=clear)
    image.resize((side // scale, side // scale), Image.LANCZOS).save(path)


def main() -> None:
    for theme in (DARK, LIGHT):
        folder = theme["folder"]
        folder.mkdir(exist_ok=True)
        for name, element in theme["elements"].items():
            size = TOKEN if name.startswith("token-") else MARK
            reduce(folder / f"{name}.png", element, size)
        drawn(folder / "token-fourth.png", token_fourth(theme), TOKEN)
        drawn(folder / "withdrawal.png", withdrawal(theme), MARK)
        drawn(folder / "outcome.png", outcome(theme), MARK)
        drawn(folder / "ended.png", ended(theme), NOTICE)
        drawn(folder / "not-yours.png", not_yours(theme), NOTICE)
        drawn(folder / "below.png", below(theme), MARK)
        for name, element in theme["perspective"].items():
            reduce_from(PERSPECTIVE / f"{element}.png", folder / f"{name}.png", NOTICE)
        sitting(theme)
    vacant()
    dice()
    for name in ("success", "failure"):
        reduce_from(ELEMENTS / "window-stamps" / f"stamp-{name}.png", HERE / f"stamp-{name}.png", STAMP)
    reduce(HERE / "flash.png", "m-burst", FLASH)


def reduce_from(source: Path, path: Path, size: int) -> None:
    image = Image.open(source).convert("RGBA")
    image.resize((size, size), Image.LANCZOS).save(path)


def cell(source: Path) -> Image.Image:
    """One pose of a die, cut to the square that every pose of the cube turns within and
    reduced to a cell of the sheet."""
    image = Image.open(source).convert("RGBA")
    side = image.width
    inset = round(side * CUT)
    return image.crop((inset, inset, side - inset, side - inset)).resize((CELL, CELL), Image.LANCZOS)


def dice() -> None:
    """The dice of every face, turning and at rest, from `elements/dice-every-face/`, which
    `gen_dice.py --every-face` draws through VectorCraft. One sheet for each face, eight cells
    across: die A's 28 poses turning to rest on it, then die B's 36. The last pose of each is
    the die at rest on that face. The shadow under a die at rest is a picture of its own."""
    folder = HERE / "dice"
    folder.mkdir(exist_ok=True)
    poses = [("a", pose) for pose in range(1, POSES_A + 1)] + [("b", pose) for pose in range(1, POSES_B + 1)]
    for face in range(1, 7):
        sheet = Image.new("RGBA", (COLUMNS * CELL, ROWS * CELL), (0, 0, 0, 0))
        for index, (die, pose) in enumerate(poses):
            source = ELEMENTS / "dice-every-face" / f"die-{die}-{face}-{pose:02d}.png"
            sheet.alpha_composite(cell(source), ((index % COLUMNS) * CELL, (index // COLUMNS) * CELL))
        sheet.save(folder / f"face-{face}.png", optimize=True)
    cell(ELEMENTS / "dice-every-face" / "die-shadow.png").save(folder / "shadow.png")


if __name__ == "__main__":
    main()
