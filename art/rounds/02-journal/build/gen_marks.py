"""Write the VectorCraft calls that draw this round's elements: the marks every alternative uses, in the ink of
each theme, and the one large element each alternative has of its own.

usage: gen_marks.py <calls.json>, then mcp_client.py (round 1's build) vectorcraft <calls.json>
"""
import json
import os
import sys
from pathlib import Path

OUT = str(Path(__file__).resolve().parents[1] / "elements")
W, SP = 120, 20
INKS = {"dark": dict(soft="#A89A82", accent="#E8A33D", garrow="#8FB4D6", thread="#8A6A3A", hole="#0F0C09", leather="#33261B", tab="#2D251D"),
        "paper": dict(soft="#6B5D4B", accent="#7B2D22", garrow="#2F5F8A", thread="#B08D57", hole="#C9B990", leather="#DCCCA8", tab="#FFFDF7")}


def path(pts, ink, width=8, closed=False, fill="none"):
    return dict(points=pts, stroke=ink, strokeWidth=width, closed=closed, fill=fill)


def mirrored(pts):
    return [(120 - x, y) for x, y in pts]


def marks(c):
    s, a = c["soft"], c["accent"]
    corner = lambda fx, fy: path([(fx(26), fy(50)), (fx(26), fy(26)), (fx(50), fy(26))], c["garrow"], 9)
    same, flip = (lambda v: v), (lambda v: 120 - v)
    drape = [(28, 28), (28, 98), (52, 98), (45, 62), (58, 28)]
    return {
        "keep": [path([(36, 18), (84, 18), (84, 102), (60, 80), (36, 102)], a, 9, True)],
        "kept": [path([(36, 18), (84, 18), (84, 102), (60, 80), (36, 102)], a, 9, True, a)],
        "note": [path([(28, 92), (36, 66), (78, 24), (96, 42), (54, 84)], s, 8, True), path([(66, 36), (84, 54)], s, 8)],
        "goto": [path([(26, 60), (92, 60)], s, 9), path([(66, 34), (92, 60), (66, 86)], s, 9)],
        "up": [path([(30, 76), (60, 44), (90, 76)], s, 10)],
        "down": [path([(30, 44), (60, 76), (90, 44)], s, 10)],
        "remove": [path([(36, 36), (84, 84)], s, 10), path([(84, 36), (36, 84)], s, 10)],
        "vacant": [corner(same, same), corner(flip, same), corner(same, flip), corner(flip, flip)],
        "leave": [path([(70, 20), (28, 20), (28, 100), (70, 100)], s, 9), path([(54, 60), (100, 60)], s, 9),
                  path([(80, 40), (100, 60), (80, 80)], s, 9)],
        "end": [path([(16, 24), (104, 24)], s, 9), path(drape, s, 8, True), path(mirrored(drape), s, 8, True)],
        "journal": [path([(60, 36), (22, 26), (22, 88), (60, 98), (98, 88), (98, 26)], a, 8, True), path([(60, 36), (60, 98)], a, 8)],
    }


def step(p, dx=0):
    return {"id": "draw_path", "params": {"points": [[x + dx, y] for x, y in p["points"]], "closed": p["closed"], "fill": p["fill"],
                                          "stroke": p["stroke"], "strokeWidth": p["strokeWidth"], "cap": "round", "join": "round"}}


def new(name, w, h, n=1):
    params = {"name": name, "width": w, "height": h, "units": "Pixels", "artboards": n, "backgroundContents": "transparent"}
    if n > 1:
        params["artboardLayout"] = {"layout": "gridByRow", "columns": n, "spacing": SP}
    return {"id": "file.new", "params": params}


def rect(x, y, w, h, fill):
    return {"id": "draw_shape", "params": {"shape": "rectangle", "x": x, "y": y, "width": w, "height": h, "fill": fill, "stroke": "none"}}


def spine(c, h=1556):
    """A's binding: a strip of leather, sewn."""
    steps = [rect(0, 0, 44, h, c["leather"])]
    for y in range(60, h - 60, 92):
        steps += [{"id": "draw_shape", "params": {"shape": "ellipse", "x": 17, "y": y + d, "width": 10, "height": 10, "fill": c["hole"], "stroke": "none"}}
                  for d in (0, 46)]
        steps.append(step(path([(22, y + 5), (22, y + 51)], c["thread"], 5)))
    return steps


def ribbon(c, h=250):
    """B's bookmark: a ribbon with a cut end and a fold."""
    a = c["accent"]
    return [step(path([(6, 0), (58, 0), (58, h - 4), (32, h - 34), (6, h - 4)], a, 1, True, a)),
            step(path([(18, 0), (18, h - 24)], c["leather"], 2)), step(path([(46, 0), (46, h - 24)], c["leather"], 2))]


def tab(c, w=660, h=52):
    """C's card tab."""
    return [step(path([(2, h), (2, 14), (14, 2), (w * 0.52, 2), (w * 0.52 + 46, h)], c["soft"], 2, True, c["tab"]))]


calls = []
for theme, c in INKS.items():
    drawn = marks(c)
    steps = [new("marks-" + theme, W, W, len(drawn))]
    for i, shapes in enumerate(drawn.values()):
        steps += [step(p, i * (W + SP)) for p in shapes]
    stem = "%s/marks-%s" % (OUT, theme)
    calls += [{"tool": "command_batch", "arguments": {"steps": steps}, "note": "draw marks " + theme},
              {"tool": "save_file", "arguments": {"path": stem + ".vectorcraft"}},
              {"tool": "export", "arguments": {"path": OUT + "/tmp-%s.png" % theme, "format": "png", "range": "1-%d" % len(drawn), "scale": 2,
                                               "options": {"useArtboards": True}}, "note": "export " + theme, "show": 600}]
    for name, fn, w, h in (("a-spine", spine, 44, 1556), ("b-ribbon", ribbon, 64, 250), ("c-tab", tab, 660, 52)):
        calls += [{"tool": "command_batch", "arguments": {"steps": [new(name + "-" + theme, w, h)] + fn(c)}, "note": name},
                  {"tool": "save_file", "arguments": {"path": "%s/%s-%s.vectorcraft" % (OUT, name, theme)}},
                  {"tool": "export", "arguments": {"path": "%s/%s-%s.png" % (OUT, name, theme), "format": "png", "scale": 2,
                                                   "options": {"useArtboards": True}}, "note": "export " + name, "show": 300}]
json.dump(calls, open(sys.argv[1], "w"))
os.makedirs(OUT, exist_ok=True)
print(",".join(marks(INKS["dark"])))
