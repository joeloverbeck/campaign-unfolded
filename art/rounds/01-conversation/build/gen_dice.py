"""Compute the path data of two tumbling dice and write the VectorCraft calls that draw them.

Each artboard holds one pose of a cube, projected flat: a hull in the edge colour,
the visible faces shaded by their angle to the light, and the pips of those faces.

usage: gen_dice.py <calls.json>                 the study's dice, resting on 5 and on 4
       gen_dice.py --every-face <calls.json>    the window's dice, both turning to rest on each face
"""
import json
import math
import os
import sys

import numpy as np

from artmcp import ROOT

OUT_DIR = ROOT + "/art/rounds/01-conversation/elements"
W, SP, COLS = 120, 20, 8
H = 27.0
CEN = 60.0
K = 0.5522847498

FACES = {
    1: ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
    6: ((0, 0, -1), (1, 0, 0), (0, -1, 0)),
    2: ((1, 0, 0), (0, 1, 0), (0, 0, 1)),
    5: ((-1, 0, 0), (0, 1, 0), (0, 0, -1)),
    3: ((0, 1, 0), (0, 0, 1), (1, 0, 0)),
    4: ((0, -1, 0), (0, 0, 1), (-1, 0, 0)),
}
D = 0.5
CORNERS = [(-D, -D), (D, -D), (D, D), (-D, D)]
PIPS = {
    1: [(0, 0)],
    2: [(-D, -D), (D, D)],
    3: [(-D, -D), (0, 0), (D, D)],
    4: CORNERS,
    5: CORNERS + [(0, 0)],
    6: CORNERS + [(-D, 0), (D, 0)],
}
LIGHT = np.array([-0.45, -0.55, 0.70])
LIGHT /= np.linalg.norm(LIGHT)
DARK, BASE, BRIGHT = (0x8E, 0x82, 0x6A), (0xF1, 0xE7, 0xD3), (0xFF, 0xF8, 0xE8)
EDGE, PIP, SHADOW = "#8C8068", "#1B1512", "#0B0906"


def rot(axis, ang):
    a = np.array(axis, float)
    a /= np.linalg.norm(a)
    x, y, z = a
    c, s = math.cos(ang), math.sin(ang)
    cc = 1 - c
    return np.array([
        [c + x * x * cc, x * y * cc - z * s, x * z * cc + y * s],
        [y * x * cc + z * s, c + y * y * cc, y * z * cc - x * s],
        [z * x * cc - y * s, z * y * cc + x * s, c + z * z * cc],
    ])


def to_top(value):
    n = np.array(FACES[value][0], float)
    z = np.array([0, 0, 1.0])
    if np.allclose(n, z):
        return np.eye(3)
    if np.allclose(n, -z):
        return rot((1, 0, 0), math.pi)
    return rot(np.cross(n, z), math.acos(float(np.clip(n @ z, -1, 1))))


def shade(b):
    if b <= 0.70:
        t = b / 0.70
        c = [DARK[i] + (BASE[i] - DARK[i]) * t for i in range(3)]
    else:
        t = (b - 0.70) / 0.30
        c = [BASE[i] + (BRIGHT[i] - BASE[i]) * t for i in range(3)]
    return "#%02X%02X%02X" % tuple(int(round(v)) for v in c)


def fmt(p, off):
    return "%.2f %.2f" % (p[0] + off[0], p[1] + off[1])


def rounded(points, radius, off):
    """Closed path through 2D points with each corner replaced by a curve."""
    n = len(points)
    d = []
    for i in range(n):
        p, prev, nxt = points[i], points[i - 1], points[(i + 1) % n]
        to_prev, to_next = prev - p, nxt - p
        lp, ln = np.linalg.norm(to_prev), np.linalg.norm(to_next)
        r = min(radius, 0.45 * lp, 0.45 * ln)
        a = p + to_prev / lp * r
        b = p + to_next / ln * r
        c1 = a + (p - a) * (2 / 3)
        c2 = b + (p - b) * (2 / 3)
        d.append(("M " if i == 0 else "L ") + fmt(a, off))
        d.append("C %s %s %s" % (fmt(c1, off), fmt(c2, off), fmt(b, off)))
    return " ".join(d) + " Z"


def hull(points):
    pts = sorted(set((round(float(p[0]), 3), round(float(p[1]), 3)) for p in points))

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in pts:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(pts):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    out = [np.array(p) for p in lower[:-1] + upper[:-1]]
    keep = []
    for p in out:
        if not keep or np.linalg.norm(p - keep[-1]) > 0.8:
            keep.append(p)
    if len(keep) > 1 and np.linalg.norm(keep[0] - keep[-1]) <= 0.8:
        keep.pop()
    return keep


def pose_paths(r, off, with_shadow=False):
    """The draw steps of one pose: hull, faces, pips."""
    steps = []
    verts = [r @ (np.array([sx, sy, sz], float) * H) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    hull_pts = hull([np.array([CEN + v[0], CEN + v[1]]) for v in verts])
    if with_shadow:
        steps.append({"d": rounded([p + np.array([3.0, 5.0]) for p in hull_pts], 0.30 * H, off), "fill": SHADOW})
    steps.append({"d": rounded(hull_pts, 0.30 * H, off), "fill": EDGE})
    pips = []
    for value, (n, u, v) in FACES.items():
        n3, u3, v3 = r @ np.array(n, float), r @ np.array(u, float), r @ np.array(v, float)
        if n3[2] <= 0.03:
            continue
        centre = n3 * H
        quad = [centre + 0.93 * H * (a * 2 * u3 + b * 2 * v3) for a, b in CORNERS]
        quad2 = [np.array([CEN + q[0], CEN + q[1]]) for q in quad]
        steps.append({"d": rounded(quad2, 0.30 * H * max(0.25, n3[2]), off), "fill": shade(max(0.0, float(n3 @ LIGHT)))})
        pr = 0.20 * H
        for a, b in PIPS[value]:
            q = centre + H * (a * 2 * u3 + b * 2 * v3) * 0.5
            ring = [q + pr * u3, q + pr * v3, q - pr * u3, q - pr * v3]
            tang = [v3, -u3, -v3, u3]
            seg = ["M " + fmt((CEN + ring[0][0], CEN + ring[0][1]), off)]
            for i in range(4):
                p0, p1 = ring[i], ring[(i + 1) % 4]
                c1 = p0 + K * pr * tang[i]
                c2 = p1 - K * pr * tang[(i + 1) % 4]
                seg.append("C %s %s %s" % (
                    fmt((CEN + c1[0], CEN + c1[1]), off),
                    fmt((CEN + c2[0], CEN + c2[1]), off),
                    fmt((CEN + p1[0], CEN + p1[1]), off)))
            pips.append(" ".join(seg) + " Z")
    if pips:
        steps.append({"d": " ".join(pips), "fill": PIP})
    return steps


def tumble(value, frames, turns1, axis1, turns2, axis2):
    final = to_top(value)
    out = []
    for i in range(frames):
        t = i / (frames - 1)
        a1 = 2 * math.pi * turns1 * (1 - t) ** 2
        a2 = 2 * math.pi * turns2 * max(0.0, 1 - t / 0.72) ** 2
        out.append(rot(axis1, a1) @ rot(axis2, a2) @ final)
    return out


def every_face(path):
    """The window's dice (#55): for each face, die A and die B turning to rest on it, as the
    study's two dice turn to rest on 5 and on 4, and the shadow. A tumble's last pose is the
    die at rest on its face. Each artboard is named for its die, face and pose, so the export
    writes `die-a-3-07.png` for the seventh pose of die A turning to rest on 3."""
    poses = []
    for value in range(1, 7):
        poses += [("a-%d-%02d" % (value, k + 1), r) for k, r in
                  enumerate(tumble(value, 28, 2.0, (0.8, 0.6, 0.0), 1.25, (0.3, -0.5, 0.8)))]
        poses += [("b-%d-%02d" % (value, k + 1), r) for k, r in
                  enumerate(tumble(value, 36, 2.5, (-0.55, 0.83, 0.0), 1.5, (0.6, 0.2, -0.77)))]
    count = len(poses) + 1
    steps = [{"id": "file.new", "params": {
        "name": "dice-every-face", "width": W, "height": W, "units": "Pixels", "artboards": count,
        "artboardLayout": {"layout": "gridByRow", "columns": COLS, "spacing": SP},
        "backgroundContents": "transparent"}}]
    names = []
    for i, (name, r) in enumerate(poses):
        off = ((i % COLS) * (W + SP), (i // COLS) * (W + SP))
        for s in pose_paths(r, off):
            steps.append({"id": "draw_path", "params": dict(s, stroke="none")})
        names.append({"index": i, "name": name})
    i = len(poses)
    off = ((i % COLS) * (W + SP), (i // COLS) * (W + SP))
    flat = [np.array([CEN + sx * H, CEN + sy * H]) for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    steps.append({"id": "draw_path", "params": {"d": rounded(flat, 0.30 * H, off), "fill": SHADOW, "stroke": "none"}})
    names.append({"index": i, "name": "shadow"})
    steps.append({"id": "artboard.setProps", "params": {"artboards": names}})
    calls = [{"tool": "command_batch", "arguments": {"steps": steps[k:k + 240]}, "note": "draw %d steps" % len(steps[k:k + 240])}
             for k in range(0, len(steps), 240)]
    calls += [
        {"tool": "save_file", "arguments": {"path": OUT_DIR + "/dice-every-face.vectorcraft"}, "note": "save"},
        {"tool": "export", "arguments": {"path": OUT_DIR + "/dice-every-face/die.png", "format": "png", "range": "1-%d" % count,
                                         "scale": 2, "options": {"useArtboards": True}}, "note": "export"},
    ]
    json.dump(calls, open(path, "w"))
    # VectorCraft exports into a folder that exists.
    os.makedirs(OUT_DIR + "/dice-every-face", exist_ok=True)
    print("steps", len(steps), "artboards", count)


def main():
    if sys.argv[1] == "--every-face":
        every_face(sys.argv[2])
        return
    poses = []
    poses += [(r, False) for r in tumble(5, 28, 2.0, (0.8, 0.6, 0.0), 1.25, (0.3, -0.5, 0.8))]
    poses += [(r, False) for r in tumble(4, 36, 2.5, (-0.55, 0.83, 0.0), 1.5, (0.6, 0.2, -0.77))]
    poses += [(to_top(5), True), (to_top(4), True)]
    steps = [{"id": "file.new", "params": {
        "name": "dice-tumble", "width": W, "height": W, "units": "Pixels", "artboards": len(poses) + 1,
        "artboardLayout": {"layout": "gridByRow", "columns": COLS, "spacing": SP},
        "backgroundContents": "transparent"}}]
    for i, (r, shadow) in enumerate(poses):
        off = ((i % COLS) * (W + SP), (i // COLS) * (W + SP))
        for s in pose_paths(r, off, shadow):
            steps.append({"id": "draw_path", "params": dict(s, stroke="none")})
    i = len(poses)
    off = ((i % COLS) * (W + SP), (i // COLS) * (W + SP))
    flat = [np.array([CEN + sx * H, CEN + sy * H]) for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    steps.append({"id": "draw_path", "params": {"d": rounded(flat, 0.30 * H, off), "fill": SHADOW, "stroke": "none"}})
    count = len(poses) + 1
    calls = [{"tool": "command_batch", "arguments": {"steps": steps[k:k + 240]}, "note": "draw %d steps" % len(steps[k:k + 240])}
             for k in range(0, len(steps), 240)]
    calls += [
        {"tool": "save_file", "arguments": {"path": OUT_DIR + "/dice-tumble.vectorcraft"}, "note": "save"},
        {"tool": "export", "arguments": {"path": OUT_DIR + "/dice/dice.png", "format": "png", "range": "1-%d" % count,
                                         "scale": 4, "options": {"useArtboards": True}}, "note": "export"},
    ]
    json.dump(calls, open(sys.argv[1], "w"))
    print("steps", len(steps), "artboards", count)


main()
