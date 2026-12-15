"""Build the three roll comps in EffectCraft. Usage: build_motion.py <preview|final> [D E F]"""
import json, os, sys
from artmcp import Session, ROOT

R = ROOT + "/art/rounds/01-conversation"
M, DICE = R + "/motion/", R + "/elements/dice/"
GEO = json.load(open("roll-geo.json"))
FPS, DUR = 30, 7.0
A_START, A_DUR, B_START, B_DUR = 1.0, 1.4, 1.15, 1.8
T_IN, T_TOTAL, T_STAMP, T_OUT = 0.4, 3.2, 3.6, 4.9
FACE = 216.0  # the die's face in a 480 px frame

mode = sys.argv[1]
which = sys.argv[2:] or ["D", "E", "F"]
s = Session("effectcraft")
run = lambda cid, **p: s.tool("command_run", id=cid, params=p)
run("file.newProject")


def imp(path, **kw):
    return run("file.import", paths=[path], **kw)["items"][0]


ITEM = {}
for n in ["d-bg", "d-stream", "d-top", "d-fade", "d-block", "d-tray", "e-bg", "e-stream", "e-top", "e-fade", "e-block", "e-panel",
          "f-bg", "f-check", "f-band", "roll-total", "roll-success"]:
    ITEM[n] = imp(M + n + ".png")
ITEM["burst"] = imp(R + "/elements/m-burst.png")
ITEM["shadow"] = imp(DICE + "die-shadow.png")
ITEM["a-rest"] = imp(DICE + "die-a-28.png")
ITEM["b-rest"] = imp(DICE + "die-b-36.png")
ITEM["a-seq"] = imp(DICE + "die-a-01.png", sequence=True, frameRate=20)
ITEM["b-seq"] = imp(DICE + "die-b-01.png", sequence=True, frameRate=20)


def ease_out(t, p=2.2):
    return 1 - (1 - t) ** p


def ease_io(t):
    return t * t * (3 - 2 * t)


def back(t, k=1.9):
    t -= 1
    return 1 + t * t * ((k + 1) * t + k)


def hop(t):
    if t < 0.45:
        return 1 - (t / 0.45) ** 2
    if t < 0.75:
        u = (t - 0.45) / 0.30
        return 0.34 * 4 * u * (1 - u)
    if t < 0.92:
        u = (t - 0.75) / 0.17
        return 0.11 * 4 * u * (1 - u)
    return 0.0


def frames(t0, t1):
    n0, n1 = round(t0 * FPS), round(t1 * FPS)
    return [(n / FPS, (n - n0) / max(1, n1 - n0)) for n in range(n0, n1 + 1)]


class Comp:
    def __init__(self, name, bg):
        self.id = run("comp.new", name=name, width=3072, height=1728, frameRate=FPS, duration=DUR, background=bg)["comp"]
        run("comp.open", comp=self.id)
        self.steps = []

    def add(self, item, pos, parent=None, **kw):
        lid = run("layer.addItem", item=ITEM[item], position=pos, **kw)["layer"]
        if parent is not None:
            run("layer.setParent", layers=[lid], parent=parent)
            self.steps.append({"id": "prop.set", "params": {"layer": lid, "path": "transform/position", "value": pos}})
        return lid

    def solid(self, name, color):
        return run("layer.newSolid", name=name, color=color, width=3072, height=1728)["layer"]

    def set(self, layer, path, value):
        self.steps.append({"id": "prop.set", "params": {"layer": layer, "path": "transform/" + path, "value": value}})

    def keys(self, layer, path, pairs):
        last = None
        for t, v in pairs:
            if (t, v) != last:
                self.steps.append({"id": "prop.addKey", "params": {"layer": layer, "path": "transform/" + path, "time": round(t, 5),
                                                                   "timeBase": "comp", "value": v}})
            last = (t, v)

    def ramp(self, layer, path, t0, t1, v0, v1, fn=ease_io):
        mix = lambda a, b, k: a + (b - a) * k
        out = []
        for t, u in frames(t0, t1):
            k = fn(u)
            out.append((t, [mix(a, b, k) for a, b in zip(v0, v1)] if isinstance(v0, list) else mix(v0, v1, k)))
        self.keys(layer, path, out)

    def flush(self):
        for i in range(0, len(self.steps), 200):
            r = s.tool("command_batch", steps=self.steps[i:i + 200])
            if isinstance(r, dict) and r.get("failed"):
                raise SystemExit("batch failed: " + json.dumps(r)[:600])
        self.steps = []


def die(c, tray, seq, rest, start, dur, p0, p1, face, bend):
    """A die thrown onto the felt: tumbling sequence, then its resting frame, with a shadow that closes in as it lands."""
    base = face / FACE * 100
    sh = c.add("shadow", p1, parent=tray, time=start)
    sq = c.add(seq, p0, parent=tray, time=start)
    rs = c.add(rest, p1, parent=tray, time=start + dur, **{"in": start + dur})
    pos, scl, spos, sscl, sop = [], [], [], [], []
    for t, u in frames(start, start + dur):
        k, h = ease_out(u), hop(u)
        import math
        x = p0[0] + (p1[0] - p0[0]) * k + bend[0] * math.sin(math.pi * k)
        y = p0[1] + (p1[1] - p0[1]) * k + bend[1] * math.sin(math.pi * k)
        z = base * (1 + 0.42 * h)
        pos.append((t, [x, y])); scl.append((t, [z, z]))
        d = face / FACE
        spos.append((t, [x + d * (20 + 120 * h), y + d * (26 + 150 * h)]))
        sscl.append((t, [base * (1 + 0.12 * h)] * 2)); sop.append((t, 62 - 34 * h))
    c.keys(sq, "position", pos); c.keys(sq, "scale", scl)
    c.keys(sq, "opacity", [(start, 0), (start + 2 / FPS, 100)])
    c.keys(sh, "position", spos); c.keys(sh, "scale", sscl); c.keys(sh, "opacity", [(start, 0)] + sop[2:])
    c.set(rs, "scale", [base, base])
    return [sh, sq, rs]


def roll(c, tray, felt, face, a0, a1, b0, b1, total, tscale, pill, pscale, fade_at):
    fx, fy, fw, fh = felt["x"], felt["y"], felt["w"], felt["h"]
    at = lambda u, v: [fx + fw * u, fy + fh * v]
    tp, pp = at(*total), at(*pill)
    big = 1.15 * fh / 480 * 100  # the flash stays inside the felt and under the dice
    burst = c.add("burst", tp, parent=tray)
    c.keys(burst, "opacity", [(0, 0), (T_STAMP - 1 / FPS, 0)])
    c.ramp(burst, "opacity", T_STAMP, T_STAMP + 0.55, 70, 0, ease_out)
    c.ramp(burst, "scale", T_STAMP, T_STAMP + 0.55, [big * 0.45] * 2, [big] * 2, ease_out)
    c.ramp(burst, "rotation", T_STAMP, T_STAMP + 0.55, 0, 30, ease_out)
    kids = die(c, tray, "a-seq", "a-rest", A_START, A_DUR, at(*a0), at(*a1), face, (0, -fh * 0.06))
    kids += die(c, tray, "b-seq", "b-rest", B_START, B_DUR, at(*b0), at(*b1), face, (0, fh * 0.06))
    tl = c.add("roll-total", tp, parent=tray)
    c.keys(tl, "opacity", [(0, 0), (T_TOTAL - 1 / FPS, 0), (T_TOTAL, 100)])
    c.ramp(tl, "scale", T_TOTAL, T_TOTAL + 0.3, [tscale * 1.7] * 2, [tscale] * 2, back)
    pl = c.add("roll-success", pp, parent=tray)
    c.keys(pl, "opacity", [(0, 0), (T_STAMP - 1 / FPS, 0), (T_STAMP, 100)])
    c.ramp(pl, "scale", T_STAMP, T_STAMP + 0.2, [pscale * 2.3] * 2, [pscale] * 2, ease_out)
    c.ramp(pl, "rotation", T_STAMP, T_STAMP + 0.2, -9, -3, ease_out)
    for k in kids[2::3] + kids[0::3] + [tl, pl]:  # resting dice, shadows, total, stamp fade as the tray settles
        base = 62 if k in kids[0::3] else 100
        c.ramp(k, "opacity", fade_at, fade_at + 0.22, base, 0)
    return kids


def thump(c, layer, pos, t=T_STAMP):
    seq = [(0, 0), (1, 9), (2, -6), (3, 4), (4, -2), (5, 0)]
    c.keys(layer, "position", [(t + n / FPS, [pos[0], pos[1] + dy]) for n, dy in seq])


def stream_layers(c, k, shift):
    g = GEO[k + "-stream"]
    cx, cy = g["x"] + g["w"] / 2, g["y"] + g["h"] / 2
    c.add(k + "-bg", [1536, 864])
    st = c.add(k + "-stream", [cx, cy])
    c.ramp(st, "position", T_IN, T_IN + 0.5, [cx, cy], [cx, cy - shift])
    c.add(k + "-top", [1536, 64])
    c.add(k + "-fade", [cx, g["y"] + 32])
    slot_top = g["y"] + g["h"] - GEO[k + "-block"]["h"]
    bl = c.add(k + "-block", [cx, slot_top + GEO[k + "-block"]["h"] / 2])
    c.keys(bl, "opacity", [(0, 0), (T_OUT + 0.15, 0)])
    c.ramp(bl, "opacity", T_OUT + 0.15, T_OUT + 0.5, 0, 100)
    return cx, slot_top


COMPS = {}
if "D" in which:
    c = Comp("D roll", "#17130F")
    cx, top = stream_layers(c, "d", GEO["d-block"]["h"] + 14)
    tray = c.add("d-tray", [cx, top], anchor=[900, 0])
    c.keys(tray, "opacity", [(0, 0), (T_IN, 0)]); c.ramp(tray, "opacity", T_IN, T_IN + 0.2, 0, 100)
    c.ramp(tray, "scale", T_IN, T_IN + 0.45, [78, 78], [100, 100], back)
    c.ramp(tray, "scale", T_OUT, T_OUT + 0.5, [100, 100], [78, 78]); c.ramp(tray, "opacity", T_OUT + 0.15, T_OUT + 0.5, 100, 0)
    thump(c, tray, [cx, top])
    roll(c, tray, GEO["d-tray"]["felt"], 170, (0.04, 0.16), (0.50, 0.44), (0.02, 0.84), (0.29, 0.60),
         (0.75, 0.46), 88, (0.75, 0.86), 66, T_OUT)
    c.flush(); COMPS["D"] = (c.id, "d-table-tightened")
if "E" in which:
    c = Comp("E roll", "#F3EBDA")
    cx, top = stream_layers(c, "e", GEO["e-block"]["h"] + 20)
    dim = c.solid("dim", "#1B140E")
    c.keys(dim, "opacity", [(0, 0), (T_IN, 0)]); c.ramp(dim, "opacity", T_IN, T_IN + 0.4, 0, 62)
    c.ramp(dim, "opacity", T_OUT, T_OUT + 0.5, 62, 0)
    panel = c.add("e-panel", [1536, 864])
    c.keys(panel, "opacity", [(0, 0), (T_IN, 0)]); c.ramp(panel, "opacity", T_IN, T_IN + 0.2, 0, 100)
    c.ramp(panel, "scale", T_IN, T_IN + 0.45, [82, 82], [100, 100], back)
    thump(c, panel, [1536, 864])
    c.ramp(panel, "position", T_OUT, T_OUT + 0.5, [1536, 864], [cx, top + 142])
    c.ramp(panel, "scale", T_OUT, T_OUT + 0.5, [100, 100], [40, 40]); c.ramp(panel, "opacity", T_OUT + 0.15, T_OUT + 0.45, 100, 0)
    roll(c, panel, GEO["e-panel"]["felt"], 230, (0.05, 0.16), (0.51, 0.44), (0.03, 0.84), (0.30, 0.60),
         (0.76, 0.45), 112, (0.76, 0.85), 82, T_OUT)
    c.flush(); COMPS["E"] = (c.id, "e-paper-table")
if "F" in which:
    c = Comp("F roll", "#17130F")
    c.add("f-bg", [1536, 864])
    g = GEO["f-check"]
    top = GEO["f-cells"]["y"] + GEO["f-cells"]["h"] + 14  # the band opens straight under the says
    chk = c.add("f-check", [1536, top + g["h"] / 2])
    c.keys(chk, "opacity", [(0, 0), (T_OUT + 0.15, 0)]); c.ramp(chk, "opacity", T_OUT + 0.15, T_OUT + 0.5, 0, 100)
    band = c.add("f-band", [1536, top], anchor=[1440, 0])
    c.keys(band, "opacity", [(0, 0), (T_IN, 0)]); c.ramp(band, "opacity", T_IN, T_IN + 0.2, 0, 100)
    c.ramp(band, "scale", T_IN, T_IN + 0.45, [94, 94], [100, 100], back)
    c.ramp(band, "scale", T_OUT, T_OUT + 0.5, [100, 100], [96, 96]); c.ramp(band, "opacity", T_OUT + 0.15, T_OUT + 0.5, 100, 0)
    thump(c, band, [1536, top])
    roll(c, band, GEO["f-band"]["felt"], 170, (0.03, 0.30), (0.55, 0.44), (0.02, 0.70), (0.41, 0.58),
         (0.74, 0.56), 76, (0.89, 0.56), 68, T_OUT)
    c.flush(); COMPS["F"] = (c.id, "f-beats-across")

os.makedirs(R + "/tmp", exist_ok=True)
if mode == "preview":
    for k, (cid, stem) in COMPS.items():
        s.tool("render_frame", comp=cid, times=[0.3, 0.75, 1.3, 1.9, 2.5, 3.0, 3.25, 3.65, 4.4, 5.1, 5.3, 6.8], columns=3, max_side=640,
               inline=False, path=R + "/tmp/prev-" + k + ".png")
        print("preview", k)
else:
    proj = R + "/roll-motion-merged.ecproj"
    run("file.saveAs", path=proj)
    for k, (cid, stem) in COMPS.items():
        s.tool("render_frame", comp=cid, times=[0.3, 1.6, 2.6, 3.3, 3.8, 6.8], columns=3, max_side=960, labels=False, inline=False,
               path=R + "/" + stem + "-roll-frames.png")
        r = run("renderQueue.add", comp=cid, format="h264", output=R + "/" + stem + "-roll.mp4", timeSpan="comp")
        print("queued", k, json.dumps(r)[:120])
    print("render", json.dumps(run("renderQueue.render", wait=True))[:300])
    q = s.tool("get_project")
    print("queue", json.dumps(q.get("renderQueue", q.get("queue", "?")))[:300])
    run("file.save")
s.close()
