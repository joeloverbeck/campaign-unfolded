"""Build the merged boards in the study file. Usage: build_boards.py <save|nosave> <names...> e.g. D E F D0 E0 F0"""
import os, sys, json
from artmcp import Session
from dsl import *
from boards import BUILDERS

POS = {"D": (0, 1928), "E": (3272, 1928), "F": (6544, 1928), "D0": (0, 3856), "E0": (3272, 3856), "F0": (6544, 3856)}
PREFIX = {"D": "D — ", "E": "E — ", "F": "F — ", "D0": "D before", "E0": "E before", "F0": "F before"}
STEM = {"D": "d-table-tightened", "E": "e-paper-table", "F": "f-beats-across"}
save, names = sys.argv[1] == "save", sys.argv[2:]
s = Session("figcraft")
for f in FONT_FILES:
    s.tool("run_command", command="text.loadFont", params={"path": ROOT + "/art/fonts/" + f})
s.tool("open_file", path=R + "/conversation.figcraft")
os.makedirs(R + "/tmp", exist_ok=True)
out = {}
for n in names:
    delete_named(s, [PREFIX[n]])
    x, y = POS[n]
    spec = BUILDERS[n[0]]("still" if len(n) == 1 else "before", x, y)
    rid = build(s, spec)
    b = bounds(s, rid)
    out[n] = {"id": rid, "bounds": b}
    path = (R + "/" + STEM[n] + ".png") if (save and len(n) == 1) else (R + "/tmp/" + n + ".png")
    export_png(s, rid, path)
    print(n, rid, path.split("/")[-1], {k: (round(v["y"]), round(v["h"])) for k, v in b.items() if k in ("stream", "table", "check block", "check band", "composer", "beat 3", "beat 4", "cells 3", "cells 4")})
dump(out, "bounds-" + "-".join(names) + ".json")
if save:
    s.tool("save_file", path=R + "/conversation.figcraft")
s.close()
