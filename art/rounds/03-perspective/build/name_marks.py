"""Give each exported artboard of the marks its mark's name: `<mark>-<theme>.png`."""
from pathlib import Path

EL = Path(__file__).resolve().parents[1] / "elements"
for theme in ("dark", "paper"):
    for i, name in enumerate(("heard", "whisper"), 1):
        (EL / f"tmp-{theme}-Artboard-{i}.png").replace(EL / f"{name}-{theme}.png")
