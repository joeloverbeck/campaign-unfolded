"""Write the VectorCraft calls that draw this round's two marks, in the ink of each theme: words heard from another
place, and a whisper seen but not heard.

usage: gen_marks.py <calls.json>, then mcp_client.py (round 1's build) vectorcraft <calls.json>, then name_marks.py
"""
import json
import math
import os
import sys
from pathlib import Path

OUT = str(Path(__file__).resolve().parents[1] / "elements")
W, SP = 120, 20
INKS = {"dark": "#A89A82", "paper": "#6B5D4B"}


def arc(cx, cy, r, start, end, n=14):
    turn = [math.radians(start + (end - start) * i / n) for i in range(n + 1)]
    return [[round(cx + r * math.cos(a), 2), round(cy + r * math.sin(a), 2)] for a in turn]


def marks():
    bubble = (arc(34, 38, 16, 180, 270, 6) + arc(86, 38, 16, 270, 360, 6) + arc(86, 66, 16, 0, 90, 6)
              + [[58, 82], [38, 102], [40, 82]] + arc(34, 66, 16, 90, 180, 6))
    wave = [[34 + 52 * i / 24, round(52 + 7 * math.sin(i / 24 * 4 * math.pi), 2)] for i in range(25)]
    return {
        # A sound that reaches you: a small source at the left, and three waves going out from it.
        "heard": [(arc(26, 60, 5, 0, 360, 12), True, 10), (arc(26, 60, 28, -48, 48), False, 9), (arc(26, 60, 50, -48, 48), False, 9),
                  (arc(26, 60, 72, -48, 48), False, 9)],
        # Speech without its words: a bubble with a wavering line in it.
        "whisper": [(bubble, True, 8), (wave, False, 7)],
    }


calls = []
for theme, ink in INKS.items():
    drawn = marks()
    steps = [{"id": "file.new", "params": {"name": "marks-" + theme, "width": W, "height": W, "units": "Pixels", "artboards": len(drawn),
                                           "backgroundContents": "transparent",
                                           "artboardLayout": {"layout": "gridByRow", "columns": len(drawn), "spacing": SP}}}]
    for i, shapes in enumerate(drawn.values()):
        steps += [{"id": "draw_path", "params": {"points": [[x + i * (W + SP), y] for x, y in points], "closed": closed, "fill": "none",
                                                 "stroke": ink, "strokeWidth": width, "cap": "round", "join": "round"}}
                  for points, closed, width in shapes]
    calls += [{"tool": "command_batch", "arguments": {"steps": steps}, "note": "draw " + theme},
              {"tool": "save_file", "arguments": {"path": "%s/marks-%s.vectorcraft" % (OUT, theme)}},
              {"tool": "export", "arguments": {"path": "%s/tmp-%s.png" % (OUT, theme), "format": "png", "range": "1-%d" % len(drawn),
                                               "scale": 2, "options": {"useArtboards": True}}, "note": "export " + theme}]
json.dump(calls, open(sys.argv[1], "w"))
os.makedirs(OUT, exist_ok=True)
print(",".join(marks()))
