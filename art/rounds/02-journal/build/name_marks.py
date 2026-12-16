"""Give each exported artboard of the marks its mark's name: `<mark>-<theme>.png`."""
from pathlib import Path

NAMES = "keep,kept,note,goto,up,down,remove,vacant,leave,end,journal".split(",")
EL = Path(__file__).resolve().parents[1] / "elements"
for theme in ("dark", "paper"):
    for i, name in enumerate(NAMES, 1):
        (EL / f"tmp-{theme}-Artboard-{i}.png").replace(EL / f"{name}-{theme}.png")
