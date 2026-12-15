"""A small layout vocabulary over FigCraft's node.create, and helpers to build and measure a board."""
import json

from artmcp import ROOT

R = ROOT + "/art/rounds/01-conversation"
EL = R + "/elements/"
FONT_FILES = ["Alegreya[wght].ttf", "Alegreya-Italic[wght].ttf", "AlegreyaSans-Regular.ttf", "AlegreyaSans-Medium.ttf",
              "AlegreyaSans-Bold.ttf", "Kreon-wght.ttf", "AtkinsonHyperlegibleNext-wght.ttf"]

KREON, ATK, ALG, ALGS = "Kreon", "Atkinson Hyperlegible Next", "Alegreya", "Alegreya Sans"


def F(name, children=None, x=None, y=None, w=None, h=None, **props):
    """A frame. Transparent and unclipped unless told otherwise."""
    props.setdefault("fill", "none")
    props.setdefault("clip", False)
    node = {"type": "frame", "name": name, "props": props, "children": [c for c in (children or []) if c]}
    for k, v in (("x", x), ("y", y), ("width", w), ("height", h)):
        if v is not None:
            node[k] = v
    if "layout" in props:
        props.setdefault("sizingH", "fixed" if w is not None else "hug")
        props.setdefault("sizingV", "fixed" if h is not None else "hug")
    return node


def H(name, children, gap=0, pad=0, **props):
    props.setdefault("crossAlign", "center")
    return F(name, children, layout="horizontal", gap=gap, padding=pad, **props)


def V(name, children, gap=0, pad=0, **props):
    return F(name, children, layout="vertical", gap=gap, padding=pad, **props)


def T(chars, size, color, family=ATK, style="Regular", lh=None, wrap=False, name=None, **props):
    p = {"fontFamily": family, "fontStyle": style, "fontSize": size, "fill": color}
    if lh:
        p["lineHeight"] = lh
    if wrap:
        p["sizingH"] = "fill"
        p["textAutoResize"] = "height"
    p.update(props)
    return {"type": "text", "characters": chars, "name": name or chars[:36], "props": p}


def CAPS(chars, size, color, family=ATK, style="Bold", spacing="8%", **props):
    return T(chars, size, color, family, style, textCase="upper", letterSpacing=spacing, **props)


def RECT(name, w, h, fill, **props):
    return {"type": "rectangle", "name": name, "width": w, "height": h, "props": dict(fill=fill, **props)}


def IMG(file, w, h=None, face=None, name="slot", **props):
    """A fixed slot that an image is placed into. face: the picture's inner square as a share of its side,
    for pictures whose subject sits inside a wider transparent field (the dice)."""
    h = h or w
    node = F(name, [], w=w, h=h, sizingH="fixed", sizingV="fixed", **props)
    node["_img"] = (EL + file, w, h, face)
    return node


def SPACER(w=None):
    if w is None:
        return F("spacer", [], h=1, sizingH="fill", sizingV="fixed")
    return F("spacer", [], w=w, h=1, sizingH="fixed", sizingV="fixed")


def strip(node):
    out = {k: v for k, v in node.items() if not k.startswith("_")}
    if "children" in node:
        out["children"] = [strip(c) for c in node["children"]]
    return out


def collect_images(spec, result, found):
    if "_img" in spec:
        found.append((result["id"],) + spec["_img"])
    for cs, cr in zip(spec.get("children", []), result.get("children", [])):
        collect_images(cs, cr, found)


def build(s, spec):
    """Create the tree, then place its images. Returns the root id."""
    result = s.tool("run_command", command="node.create", params=dict(strip(spec), select=False))
    found = []
    collect_images(spec, result, found)
    commands = []
    for node_id, path, w, h, face in found:
        if face:
            bw, bh = w / face, h / face
            commands.append({"command": "file.placeImage", "params": {
                "path": path, "parent": node_id, "x": -(bw - w) / 2, "y": -(bh - h) / 2, "width": bw, "height": bh}})
        else:
            commands.append({"command": "file.placeImage", "params": {
                "path": path, "parent": node_id, "x": 0, "y": 0, "width": w, "height": h}})
    for i in range(0, len(commands), 60):
        s.tool("batch", commands=commands[i:i + 60], label="Place images")
    return result["id"]


def bounds(s, root_id):
    """name -> absolute bounds relative to the root, for every uniquely named node under it."""
    tree = s.tool("get_node", id=root_id, depth=12, fields=["name", "absoluteBounds"])
    base = tree["absoluteBounds"]
    out, seen = {}, {}

    def walk(n):
        name = n.get("name")
        b = n.get("absoluteBounds")
        if name and b:
            seen[name] = seen.get(name, 0) + 1
            out[name] = {"x": b["x"] - base["x"], "y": b["y"] - base["y"], "w": b["width"], "h": b["height"]}
        for c in n.get("children", []):
            walk(c)

    walk(tree)
    return {k: v for k, v in out.items() if seen[k] == 1}


def top_level(s):
    doc = s.tool("inspect_document", depth=1, fields=["name", "absoluteBounds"])
    return doc["pages"][0]["children"]


def delete_named(s, prefixes):
    ids = [n["id"] for n in top_level(s) if any(n["name"].startswith(p) for p in prefixes)]
    if ids:
        s.tool("run_command", command="edit.delete", params={"ids": ids})
    return ids


def export_png(s, node_id, path):
    return s.tool("export", ids=[node_id], path=path, format="png", includeBoundingBox=True)


def dump(obj, path):
    json.dump(obj, open(path, "w"), indent=1)
