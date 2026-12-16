"""Build the alternatives in `journal.figcraft` and export each as a still.

usage: build_boards.py save|nosave [a b c d e f]    (nosave writes previews to tmp/ and leaves the study file alone)
"""
import os
import sys

from journal import *
from artmcp import Session

save = sys.argv[1] == "save"
wanted = sys.argv[2:] or ["a", "b", "c", "d", "e", "f"]
study = OUT + "/journal.figcraft"
os.makedirs(OUT + "/tmp", exist_ok=True)
s = Session("figcraft")
for f in FONT_FILES:
    s.tool("run_command", command="text.loadFont", params={"path": ROOT + "/art/fonts/" + f})
if save and os.path.exists(study):
    s.tool("open_file", path=study)
    delete_named(s, ["%s — " % k.upper() for k in wanted])
for col, (key, stem, fn) in enumerate(ALTERNATIVES + MERGES):
    col += col > 2  # B's closed book stands in the fourth column
    if key not in wanted:
        continue
    for row, (th, theme, sw) in enumerate(((DARK, "dark", 1), (PAPER, "light", 0))):
        for small in (False, True):
            x, y = col * 3272, row * 3500 + (1900 if small else 0)
            node = build(s, fn(th, sw, x, y, small))
            name = "%s%s-%s.png" % (stem, "-smallest" if small else "", theme)
            out = (OUT + "/" if save else OUT + "/tmp/") + name
            if small:
                export_png(s, node, out)
                continue
            sel = add_pill(s, node, th)
            export_png(s, node, out)
            print(name, {k: round(v) for k, v in sel.items()})
    # Further states: B with its book closed; F with nobody missing, a seat arriving, the end asked again, the end.
    more = {"b": [("closed", b_closed)], "f": F_STATES}.get(key, [])
    for n, (state, made) in enumerate(more):
        for row, (th, theme, sw) in enumerate(((DARK, "dark", 1), (PAPER, "light", 0))):
            node = build(s, made(th, sw, (col + 1 + n) * 3272, row * 3500))
            export_png(s, node, (OUT + "/" if save else OUT + "/tmp/") + "%s-%s-%s.png" % (stem, state, theme))
if save:
    s.tool("save_file", path=study)
s.close()
