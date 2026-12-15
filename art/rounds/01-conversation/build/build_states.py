"""Build the three further states of G in light and dark, and export each as a still."""
from artmcp import Session
from dsl import *
from boards import PAPER, DARK
from states import board_state

KINDS = [("asking", "Asking the GM", "g-asking-the-gm"), ("clarification", "The GM asks you", "g-the-gm-asks-you"),
         ("tray", "The tray waits", "g-the-tray-waits")]
s = Session("figcraft")
for f in FONT_FILES:
    s.tool("run_command", command="text.loadFont", params={"path": ROOT + "/art/fonts/" + f})
s.tool("open_file", path=R + "/conversation.figcraft")
print("deleted", len(delete_named(s, ["G state"])))
for row, (th, label, sw) in enumerate(((PAPER, "light", 0), (DARK, "dark", 1))):
    for col, (kind, title, stem) in enumerate(KINDS):
        node = build(s, board_state(kind, col * 3272, 10856 + row * 1928, th, "G state — %s, %s" % (title, label), sw))
        export_png(s, node, R + "/%s-%s.png" % (stem, label))
        print(stem, label, node)
s.tool("save_file", path=R + "/conversation.figcraft")
s.close()
