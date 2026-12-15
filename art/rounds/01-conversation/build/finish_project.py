"""Make a saved EffectCraft project open from any checkout.

usage: finish_project.py <project file in the round> [render queue item ids...]

EffectCraft saves the absolute path of every file a project uses. This empties the named render queue
items, writes the paths relative to the round's folder, then opens the project again and fails if the
editor reports a missing file.
"""
import sys

from artmcp import ROOT, Session

R = ROOT + "/art/rounds/01-conversation"
project = R + "/" + sys.argv[1]
queue_items = [int(a) for a in sys.argv[2:]]

if queue_items:
    s = Session("effectcraft")
    s.tool("open_project", path=project)
    s.tool("command_run", id="renderQueue.remove", params={"items": queue_items})
    s.tool("command_run", id="file.save", params={})
    s.close()

text = open(project, encoding="utf-8").read()
absolute = text.count(R + "/")
if absolute:
    open(project, "w", encoding="utf-8").write(text.replace(R + "/", ""))

s = Session("effectcraft")
s.tool("open_project", path=project)
items = s.tool("get_project")["items"]
s.close()
missing = [i["name"] for i in items if i.get("missing")]
print(f"{sys.argv[1]}: {absolute} paths made relative, {len(items)} items, missing {missing}")
sys.exit(1 if missing else 0)
