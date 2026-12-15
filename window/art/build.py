"""Build the window's marks from the selected direction, G, the script table.

Run from this folder: `python3 build.py`. It needs Pillow.

Most marks are the dark theme's drawn elements of round 1, `art/rounds/01-conversation/
elements/`, reduced from 480 pixels to twice the size the window draws them at. The rest are drawn here in the dark theme's
colours, for what the studies do not draw: a fourth PC's token, the marks of a withdrawal and
of an outcome, the marks of a scene that has ended and of a seat the window no longer plays,
and the broken outline of words only some seats see, as a nine-slice image.
"""

from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ELEMENTS = HERE.parent.parent / "art/rounds/01-conversation/elements"
# Drawn here at this size, then reduced, as the studies' elements were exported at 480.
BIG = 512
# Each mark's size in pixels: twice the size the window draws it at, so it stays sharp at
# a scale factor of 2.
TOKEN = 48
MARK = 32
DIE = 80
NOTICE = 48

# The dark theme's colours (art/rounds/01-conversation/build/boards.py).
INK = (0xF1, 0xE7, 0xD3)
SOFT = (0xA8, 0x9A, 0x82)
ACCENT = (0xE8, 0xA3, 0x3D)
NPC = (0xCD, 0xBF, 0xA6)
TEAL = (0xC4, 0x9B, 0xD6)

REDUCED = {
    "token-gm": ("b-token-gm", TOKEN),
    "token-you": ("b-token-ilse", TOKEN),
    "token-second": ("b-token-garrow", TOKEN),
    "token-third": ("b-token-maren", TOKEN),
    "token-npc": ("b-token-npc", TOKEN),
    "attempt": ("b-attempt", MARK),
    "pass": ("b-pass", MARK),
    "private": ("b-private", MARK),
    "said": ("b-said", MARK),
    "waiting": ("b-waiting", MARK),
    "question": ("m-question-dark", MARK),
    "answer": ("m-answer-dark", MARK),
    **{f"die-{face}": (f"b-die-{face}", DIE) for face in range(1, 7)},
}


def reduce(name: str, element: str, size: int) -> None:
    image = Image.open(ELEMENTS / f"{element}.png").convert("RGBA")
    image.resize((size, size), Image.LANCZOS).save(HERE / f"{name}.png")


def drawn(name: str, draw, size: int) -> None:
    image = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
    draw(ImageDraw.Draw(image))
    image.resize((size, size), Image.LANCZOS).save(HERE / f"{name}.png")


def token_fourth(pen) -> None:
    # A fourth PC's token: a pentagon in its own colour, as the others are filled shapes.
    import math

    centre, radius = BIG / 2, BIG * 0.42
    points = [
        (
            centre + radius * math.cos(math.radians(-90 + 72 * k)),
            centre + 18 + radius * math.sin(math.radians(-90 + 72 * k)),
        )
        for k in range(5)
    ]
    pen.polygon(points, fill=TEAL)


def withdrawal(pen) -> None:
    # The attempt's arrow, struck through: the attempt is not made.
    pen.line((70, 256, 370, 256), fill=SOFT, width=40)
    pen.polygon([(350, 166), (452, 256), (350, 346)], fill=SOFT)
    pen.line((130, 420, 382, 92), fill=INK, width=34)


def outcome(pen) -> None:
    # What happens: a filled diamond over a rule, the GM telling what follows.
    pen.polygon([(256, 70), (420, 234), (256, 398), (92, 234)], outline=INK, width=30)
    pen.polygon([(256, 160), (330, 234), (256, 308), (182, 234)], fill=ACCENT)
    pen.line((60, 450, 452, 450), fill=INK, width=30)


def ended(pen) -> None:
    # The scene has ended: a closed book's spine, two rules and a full stop.
    pen.rounded_rectangle((86, 86, 426, 426), radius=48, outline=SOFT, width=30)
    pen.line((150, 200, 362, 200), fill=SOFT, width=30)
    pen.line((150, 280, 300, 280), fill=SOFT, width=30)
    pen.ellipse((330, 262, 372, 304), fill=SOFT)


def not_yours(pen) -> None:
    # The seat is no longer played here: the open seat's outline, broken, with a door ajar.
    for start in range(0, 360, 45):
        pen.arc((70, 70, 442, 442), start, start + 28, fill=ACCENT, width=30)
    pen.line((256, 150, 256, 300), fill=ACCENT, width=36)
    pen.ellipse((232, 340, 280, 388), fill=ACCENT)


def broken_outline() -> None:
    # Words only some seats see: a dashed outline 1.5 wide, with dashes of 10 and gaps of 8
    # and corners of radius 10, as the studies draw it. It is a nine-slice image of 60
    # pixels whose corners are 12 and whose sides, 36 long, hold two dashes and two gaps,
    # so the sides repeat without a seam. Drawn at four times the size, then reduced.
    scale = 4
    side, corner = 60 * scale, 12 * scale
    radius, width = 10 * scale, 6
    image = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    pen = ImageDraw.Draw(image)
    pen.rounded_rectangle((0, 0, side - 1, side - 1), radius=radius, outline=SOFT, width=width)
    clear = (0, 0, 0, 0)
    for start in (corner + 10 * scale, corner + 28 * scale):
        end = start + 8 * scale - 1
        pen.rectangle((start, 0, end, width), fill=clear)
        pen.rectangle((start, side - width - 1, end, side - 1), fill=clear)
        pen.rectangle((0, start, width, end), fill=clear)
        pen.rectangle((side - width - 1, start, side - 1, end), fill=clear)
    image.resize((side // scale, side // scale), Image.LANCZOS).save(HERE / "broken-outline.png")


def main() -> None:
    for name, (element, size) in REDUCED.items():
        reduce(name, element, size)
    drawn("token-fourth", token_fourth, TOKEN)
    drawn("withdrawal", withdrawal, MARK)
    drawn("outcome", outcome, MARK)
    drawn("ended", ended, NOTICE)
    drawn("not-yours", not_yours, NOTICE)
    broken_outline()


if __name__ == "__main__":
    main()
