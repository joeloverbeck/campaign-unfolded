"""Build the clip of each alternative in the dark theme: words are selected in the stream, kept, and land in the
journal. B's clip opens the book first and closes it after, since that moves the stream.

usage: build_motion.py preview|final    (run from this round's tmp/)
"""
import os
import sys

import journal
from journal import *
from artmcp import Session

mode = sys.argv[1]
M = OUT + "/motion/"
os.makedirs(M, exist_ok=True)
FPS = 30


def find(tree, name):
    if tree.get("name") == name:
        return tree["id"]
    return next((r for r in (find(c, name) for c in tree.get("children", [])) if r), None)


# ---------------------------------------------------------------- the plates, from FigCraft
s = Session("figcraft")
for f in FONT_FILES:
    s.tool("run_command", command="text.loadFont", params={"path": ROOT + "/art/fonts/" + f})
FROM, TO = {}, {}
for k, stem, fn in ALTERNATIVES:
    for stage in ("plain", "still", "kept"):
        node = build(s, fn(DARK, 1, 0, 0, False, stage))
        b = bounds(s, node)
        if stage == "still":
            FROM[k] = b["selection"]
            export_png(s, find(s.tool("get_node", id=node, depth=9, fields=["name"]), "selection"), M + k + "-words.png")
            add_pill(s, node, DARK)
        if stage == "kept":
            TO[k] = b[("line " if k == "c" else "entry ") + "The GM · beat 4"]
            if k == "b":
                BOOK = b["book page"]
        export_png(s, node, M + "%s-%s.png" % (k, stage))
        if k == "b" and stage in ("plain", "kept"):
            tree = s.tool("get_node", id=node, depth=3, fields=["name"])
            export_png(s, find(tree, "book page"), M + "b-page-%s.png" % stage)
node = build(s, journal.b_closed(DARK, 1, 0, 0))
export_png(s, node, M + "b-closed.png")
tree = s.tool("get_node", id=node, depth=3, fields=["name"])
parts = {n: find(tree, n) for n in ("stream", "top fade", "notice", "composer dock", "ribbon tab")}
COL = bounds(s, node)["stream"]
# The column that moves: everything of the closed board but its rail and ribbon, cut from its own picture.
s.tool("run_command", command="node.set", params={"ids": list(parts.values()), "opacity": 0})
export_png(s, node, M + "b-empty.png")
s.close()
from PIL import Image  # noqa: E402
Image.open(M + "b-closed.png").crop((846, 114, 2226, 1728)).save(M + "b-column.png")

# ---------------------------------------------------------------- the clips, in EffectCraft
s = Session("effectcraft")
run = lambda cid, **p: s.tool("command_run", id=cid, params=p)
run("file.newProject")
ITEM = {f[:-4]: run("file.import", paths=[M + f])["items"][0] for f in sorted(os.listdir(M)) if f.endswith(".png")}
smooth = lambda u: u * u * (3 - 2 * u)
CENTRE = [1536, 864]


class Comp:
    def __init__(self, name, seconds):
        self.id = run("comp.new", name=name, width=3072, height=1728, frameRate=FPS, duration=seconds, background="#17130F")["comp"]
        run("comp.open", comp=self.id)
        self.steps = []

    def add(self, item, pos):
        return run("layer.addItem", item=ITEM[item], position=pos)["layer"]

    def ramp(self, layer, path, t0, t1, v0, v1):
        n0, n1 = round(t0 * FPS), round(t1 * FPS)
        for n in range(n0, n1 + 1):
            k = smooth((n - n0) / (n1 - n0))
            v = [a + (b - a) * k for a, b in zip(v0, v1)] if isinstance(v0, list) else v0 + (v1 - v0) * k
            self.steps.append({"id": "prop.addKey", "params": {"layer": layer, "path": "transform/" + path, "time": round(n / FPS, 5),
                                                               "timeBase": "comp", "value": v}})

    def flush(self):
        for i in range(0, len(self.steps), 200):
            r = s.tool("command_batch", steps=self.steps[i:i + 200])
            if isinstance(r, dict) and r.get("failed"):
                raise SystemExit("batch failed: %s" % r)
        self.steps = []


def keeping(c, k, t):
    """From t: the words are selected, kept at t+1.4, and land in the journal."""
    still = c.add(k + "-still", CENTRE)
    c.ramp(still, "opacity", t, t + 0.2, 0, 100)
    kept = c.add(k + "-kept", CENTRE)
    c.ramp(kept, "opacity", t + 1.75, t + 2.05, 0, 100)
    a, b = FROM[k], TO[k]
    size = {"a": 27, "b": 32, "c": 23}[k] / 29
    left = b["x"] + {"a": 12, "b": 12 + 290 + 26, "c": 12 + 30 + 12}[k]
    top = b["y"] + {"a": 42, "b": 12, "c": 6}[k]
    p0 = [a["x"] + a["w"] / 2, a["y"] + a["h"] / 2]
    p1 = [left + a["w"] * size / 2, top + a["h"] * size / 2]
    words = c.add(k + "-words", p0)
    c.ramp(words, "opacity", t + 1.4, t + 1.45, 0, 100)
    c.ramp(words, "position", t + 1.45, t + 1.95, p0, p1)
    c.ramp(words, "scale", t + 1.45, t + 1.95, [100, 100], [size * 100] * 2)
    c.ramp(words, "opacity", t + 1.98, t + 2.15, 100, 0)


COMPS = {}
for k in ("a", "c"):
    c = Comp(k.upper() + " keeps words", 4.5)
    c.add(k + "-plain", CENTRE)
    keeping(c, k, 0.7)
    c.flush()
    COMPS[k] = c.id
c = Comp("B opens, keeps words, closes", 7.5)
c.add("b-closed", CENTRE)
shift, dy = 1596 - 846, 114 + 1614 / 2
off, home = [-BOOK["w"] / 2 - 40, BOOK["y"] + BOOK["h"] / 2], [BOOK["x"] + BOOK["w"] / 2, BOOK["y"] + BOOK["h"] / 2]


def turn(t, page, opening):
    """The page slides between the window's edge and its place, and the stream makes room for it."""
    ends = (off, home) if opening else (home, off)
    cols = ([846 + 690, dy], [846 + 690 + shift, dy])
    base, col, leaf = c.add("b-empty", CENTRE), c.add("b-column", cols[0 if opening else 1]), c.add(page, ends[0])
    for layer in (base, col, leaf):
        c.ramp(layer, "opacity", t - 1 / FPS, t, 0, 100)
        c.ramp(layer, "opacity", t + 0.5, t + 0.5 + 1 / FPS, 100, 0)
    c.ramp(col, "position", t, t + 0.5, *(cols if opening else cols[::-1]))
    c.ramp(leaf, "position", t, t + 0.5, *ends)


plain = c.add("b-plain", CENTRE)
c.ramp(plain, "opacity", 1.4 - 1 / FPS, 1.4, 0, 100)
turn(0.9, "b-page-plain", True)
keeping(c, "b", 2.0)
closed = c.add("b-closed", CENTRE)
c.ramp(closed, "opacity", 5.7 - 1 / FPS, 5.7, 0, 100)
turn(5.2, "b-page-kept", False)
c.flush()
COMPS["b"] = c.id
TIMES = {"a": [0.3, 1.2, 2.3, 2.5, 2.8, 4.2], "b": [0.5, 1.15, 2.5, 3.7, 4.6, 5.45], "c": [0.3, 1.2, 2.3, 2.5, 2.8, 4.2]}
if mode == "final":
    run("file.saveAs", path=OUT + "/keeping-words.ecproj")
for k, stem, _ in ALTERNATIVES:
    s.tool("render_frame", comp=COMPS[k], times=TIMES[k], columns=3, max_side=640 if mode == "preview" else 960, labels=False, inline=False,
           path="%s/%s-keeping-frames.png" % (OUT + ("/tmp" if mode == "preview" else ""), stem))
    if mode == "final":
        run("renderQueue.add", comp=COMPS[k], format="h264", output="%s/%s-keeping.mp4" % (OUT, stem), timeSpan="comp")
if mode == "final":
    print("render failed:", run("renderQueue.render", wait=True).get("failed"))
    run("file.save")
s.close()
print(FROM, TO)
