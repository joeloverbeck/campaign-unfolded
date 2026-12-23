"""Build the three states in `perspective.figcraft` and export each as a still, in both themes.

usage: build_boards.py save|nosave [together apart alone]    (nosave writes previews to tmp/ and no study file)
"""
import os
import sys

from perspective import *
from artmcp import Session

save = sys.argv[1] == "save"
wanted = sys.argv[2:] or [key for key, *_ in STATES]
os.makedirs(OUT + "/tmp", exist_ok=True)
s = Session("figcraft")
for f in FONT_FILES:
    s.tool("run_command", command="text.loadFont", params={"path": ROOT + "/art/fonts/" + f})
for col, (key, title, made, dock_h) in enumerate(STATES):
    if key not in wanted:
        continue
    for row, (th, theme, sw) in enumerate(((DARK, "dark", 1), (PAPER, "light", 0))):
        node = build(s, board_state(made, title, dock_h, th, sw, col * 3272, row * 1928))
        name = "%s-%s.png" % (key, theme)
        export_png(s, node, (OUT + "/" if save else OUT + "/tmp/") + name)
        print(name)
if save:
    s.tool("save_file", path=OUT + "/perspective.figcraft")
s.close()
