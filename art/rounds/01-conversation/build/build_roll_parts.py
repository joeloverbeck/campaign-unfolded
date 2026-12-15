"""Build the roll trays and export every plate the roll clips need."""
import json, os
from artmcp import Session
from dsl import *
from boards import TRAY, DARK, at
import content as C

M = R + "/motion/"


def who():
    return H("who", [IMG("b-token-ilse.png", 48, name="token"), T("Ilse Varrow", 30, "#E8A33D", KREON, "SemiBold")], gap=14)


def captions(size=19):
    return V("captions", [T(C.RECORDED + ".", size, TRAY["text"]), T("Space shows the result at once.", size, TRAY["label"])], gap=4)


def felt(need_x, need_y, **props):
    need = at(CAPS("Needs 8 or more", 21, TRAY["label"], name="need"), need_x - 112, need_y)
    return F("felt", [need], fill=TRAY["deep"], cornerRadius=20, stroke=TRAY["stroke"], strokeWeight=2, **props)


def side_tray(name, w, h, x, y, side_w, title_size, need):
    left = V("side", [V("stakes", [who(), CAPS("Check · called by the GM", 19, TRAY["label"]),
                                   T(C.CHECK_T, title_size, TRAY["ink"], KREON, "SemiBold", lh=title_size * 1.12, wrap=True),
                                   T(C.CHECK_S, 27, TRAY["text"], lh=36, wrap=True)], gap=8, sizingH="fill"),
                      captions()], w=side_w, mainAlign="spaceBetween", sizingV="fill")
    return H(name, [left, felt(*need, sizingH="fill", sizingV="fill")], x=x, y=y, w=w, h=h, gap=28, pad=28, crossAlign="min",
             fill=TRAY["fill"], stroke="#2C6B65", strokeWeight=3, cornerRadius=26, clip=True)


def centre_panel(name, w, h, x, y):
    head = V("stakes", [who(), CAPS("Check · called by the GM", 21, TRAY["label"]),
                        T(C.CHECK_T, 68, TRAY["ink"], KREON, "SemiBold"), T(C.CHECK_S, 31, TRAY["text"])], gap=8, crossAlign="center", sizingH="fill")
    foot = H("foot", [T(C.RECORDED + ".", 21, TRAY["text"]), SPACER(), T("Space shows the result at once.", 21, TRAY["label"])], sizingH="fill")
    return V(name, [head, felt(0.76 * 1562, 34, sizingH="fill", sizingV="fill"), foot], x=x, y=y, w=w, h=h, gap=22, pad=[30, 36, 26, 36],
             fill=TRAY["fill"], stroke="#2C6B65", strokeWeight=3, cornerRadius=30, clip=True)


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
delete_named(s, ["D roll", "E roll", "F roll", "Roll "])
Y = 5784
parts = {
    "d-tray": side_tray("D roll tray", 1800, 500, 0, Y, 520, 50, (0.75 * 1190, 30)),
    "e-panel": centre_panel("E roll panel", 1640, 860, 2000, Y),
    "f-band": side_tray("F roll band", 2880, 400, 3840, Y, 600, 46, (0.74 * 2190, 22)),
    "roll-total": at(T("9", 300, TRAY["ink"], KREON, "Bold", name="Roll total"), 6920, Y),
    "roll-success": at(H("Roll success", [CAPS("Success", 64, TRAY["fill"], spacing="6%")], pad=[14, 44, 14, 44], fill=TRAY["ok"], cornerRadius=60), 7300, Y),
}
geo = {}
for stem, spec in parts.items():
    rid = build(s, spec)
    b = bounds(s, rid)
    tree = s.tool("get_node", id=rid, depth=0, fields=["absoluteBounds"])
    ab = tree["absoluteBounds"]
    geo[stem] = {"w": ab["width"], "h": ab["height"], "felt": b.get("felt")}
    export_png(s, rid, M + stem + ".png")

tops = {n["name"]: n["id"] for n in top_level(s)}
board = lambda prefix: next(i for n, i in tops.items() if n.startswith(prefix))
for k, still, before in (("d", "D — ", "D before"), ("e", "E — ", "E before")):
    bid = board(before)
    tree = s.tool("get_node", id=bid, depth=3, fields=["name"])
    stream, fade_id = find(tree, "stream"), find(tree, "top fade")
    geo[k + "-stream"] = bounds(s, bid)["stream"]
    export_png(s, stream, M + k + "-stream.png")
    export_png(s, fade_id, M + k + "-fade.png")
    s.tool("run_command", command="node.set", params={"ids": [stream, fade_id], "opacity": 0})
    export_png(s, bid, M + k + "-bg.png")
    s.tool("run_command", command="node.set", params={"ids": [stream, fade_id], "opacity": 1})
    sid = board(still)
    tree = s.tool("get_node", id=sid, depth=4, fields=["name"])
    export_png(s, find(tree, "check block"), M + k + "-block.png")
    geo[k + "-block"] = bounds(s, sid)["check block"]
fid = board("F before")
export_png(s, fid, M + "f-bg.png")
geo["f-cells"] = bounds(s, fid)["cells 3"]
sid = board("F — ")
tree = s.tool("get_node", id=sid, depth=5, fields=["name"])
export_png(s, find(tree, "check band"), M + "f-check.png")
geo["f-check"] = bounds(s, sid)["check band"]
dump(geo, "roll-geo.json")
s.tool("save_file", path=R + "/conversation.figcraft")
s.close()
print(json.dumps(geo)[:1500])
