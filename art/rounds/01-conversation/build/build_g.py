"""Build G, the script table, in its light and dark themes, with the plates its roll clips need."""
import json, os
from artmcp import Session
from dsl import *
from boards import board_e, PAPER, DARK
from PIL import Image

M = R + "/motion/"


def find(tree, name):
    if tree.get("name") == name:
        return tree["id"]
    for c in tree.get("children", []):
        r = find(c, name)
        if r:
            return r
    return None


s = Session("figcraft")
for f in FONT_FILES:
    s.tool("run_command", command="text.loadFont", params={"path": ROOT + "/art/fonts/" + f})
s.tool("open_file", path=R + "/conversation.figcraft")
delete_named(s, ["G — ", "G light", "G dark"])
geo = json.load(open("roll-geo.json"))
for k, th, label, x, sw in (("gl", PAPER, "light", 0, 0), ("gd", DARK, "dark", 3272, 1)):
    still = build(s, board_e("still", x, 7000, th, "G — The script table, " + label, sw))
    before = build(s, board_e("before", x, 8928, th, "G " + label + " before the roll", sw))
    export_png(s, still, R + "/g-script-table-" + label + ".png")
    tree = s.tool("get_node", id=before, depth=3, fields=["name"])
    stream, fade_id = find(tree, "stream"), find(tree, "top fade")
    geo[k + "-stream"] = bounds(s, before)["stream"]
    export_png(s, stream, M + k + "-stream.png")
    export_png(s, fade_id, M + k + "-fade.png")
    s.tool("run_command", command="node.set", params={"ids": [stream, fade_id], "opacity": 0})
    export_png(s, before, M + k + "-bg.png")
    s.tool("run_command", command="node.set", params={"ids": [stream, fade_id], "opacity": 1})
    tree = s.tool("get_node", id=still, depth=4, fields=["name"])
    export_png(s, find(tree, "check block"), M + k + "-block.png")
    geo[k + "-block"] = bounds(s, still)["check block"]
    Image.open(M + k + "-bg.png").crop((0, 0, 3072, 128)).save(M + k + "-top.png")
    print(k, geo[k + "-stream"], geo[k + "-block"])
dump(geo, "roll-geo.json")
s.tool("save_file", path=R + "/conversation.figcraft")
s.close()
