"""Round 1's `finish_project.py`, run on this round's folder: the saved project opens from any checkout.

usage: finish_project.py <project file in this round> [render queue item ids...]
"""
import runpy
import sys
from pathlib import Path

ROUND = Path(__file__).resolve().parents[1]
FIRST = ROUND.parent / "01-conversation" / "build"
sys.path.insert(1, str(FIRST))
import dsl  # noqa: E402

dsl.R = str(ROUND)
runpy.run_path(str(FIRST / "finish_project.py"), run_name="__main__")
