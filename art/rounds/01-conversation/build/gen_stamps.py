"""Write the VectorCraft calls that draw the window's two stamps of a roll (#55).

A success is stamped with the study's mark, a check in a double ring (`m-stamp-*` in
`merge-elements.vectorcraft`); a failure with the same rings and a cross, so the two are told
apart by their marks as well as their words, and not by colour alone. Both are drawn in white
on artboards of 120, so the window tints each to its pill's ink.

usage: gen_stamps.py <calls.json>, then mcp_client.py vectorcraft <calls.json>
"""
import json
import os
import sys

from artmcp import ROOT

OUT_DIR = ROOT + "/art/rounds/01-conversation/elements"
W, SP = 120, 20
INK = "#FFFFFF"


def rings(x):
    return [
        {"id": "draw_shape", "params": {"shape": "ellipse", "x": x + 8, "y": 8, "width": 104, "height": 104,
                                        "fill": "none", "stroke": INK, "strokeWidth": 9}},
        {"id": "draw_shape", "params": {"shape": "ellipse", "x": x + 22, "y": 22, "width": 76, "height": 76,
                                        "fill": "none", "stroke": INK, "strokeWidth": 3.5}},
    ]


def stroke(x, points):
    return {"id": "draw_path", "params": {"points": [[x + px, py] for px, py in points], "fill": "none", "stroke": INK,
                                          "strokeWidth": 11, "cap": "round", "join": "round"}}


def main():
    steps = [{"id": "file.new", "params": {
        "name": "window-stamps", "width": W, "height": W, "units": "Pixels", "artboards": 2,
        "artboardLayout": {"layout": "gridByRow", "columns": 2, "spacing": SP},
        "backgroundContents": "transparent"}}]
    steps += rings(0) + [stroke(0, [(39, 61), (53, 75), (81, 45)])]
    x = W + SP
    steps += rings(x) + [stroke(x, [(45, 45), (75, 75)]), stroke(x, [(75, 45), (45, 75)])]
    steps.append({"id": "artboard.setProps", "params": {"artboards": [{"index": 0, "name": "success"},
                                                                      {"index": 1, "name": "failure"}]}})
    calls = [
        {"tool": "command_batch", "arguments": {"steps": steps}, "note": "draw %d steps" % len(steps)},
        {"tool": "save_file", "arguments": {"path": OUT_DIR + "/window-stamps.vectorcraft"}, "note": "save"},
        {"tool": "export", "arguments": {"path": OUT_DIR + "/window-stamps/stamp.png", "format": "png", "range": "1-2",
                                         "scale": 4, "options": {"useArtboards": True}}, "note": "export"},
    ]
    json.dump(calls, open(sys.argv[1], "w"))
    # VectorCraft exports into a folder that exists.
    os.makedirs(OUT_DIR + "/window-stamps", exist_ok=True)
    print("steps", len(steps))


main()
