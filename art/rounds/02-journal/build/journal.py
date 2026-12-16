"""The three alternatives for the journal, A, B and C, on the script table the first round selected.

Each draws the same moment at 3072x1728, and again at the window's smallest size, 1280x720, which is 2454x1380 at
the boards' scale. The stream, the dice and the composer are the first round's own pieces."""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(1, str(HERE.parents[1] / "01-conversation" / "build"))
from dsl import *          # noqa: E402,F403
from boards import *       # noqa: E402,F403
import boards              # noqa: E402
import journal_content as J  # noqa: E402

C = boards.C
HELD = next(i for i, e in enumerate(J.ENTRIES) if e[2])  # the note the pointer is on: Garrow's, said privately
OUT = str(HERE.parent)
BIG, SMALL = (3072, 1728), (2454, 1380)
PAPER = dict(PAPER, ink_name="paper", page="#FBF6EA", sel="#E9C9A0", own="#4A3B2C", notice="#F8EED9")
DARK = dict(DARK, ink_name="dark", page="#1E1913", sel="#5A4320", own="#D9CBB0", notice="#2D251D")
NAMES["gm"] = "The GM"


def mark(th, name, size):
    return IMG("../../02-journal/elements/%s-%s.png" % (name, th["ink_name"]), size, name="mark " + name)


def button(th, icon, text, size=19, key=None, strong=False):
    col = th["btnink"] if strong else th["ink"]
    return H("button " + (text or icon), [mark(th, icon, size + 7) if icon and not strong else None,
                                          T(text, size, col, ATK, "Bold") if text else None,
                                          T(key, size - 3, th["btnink"] if strong else th["soft"]) if key else None],
             gap=8, pad=[8, 14, 8, 12], cornerRadius=10, fill=th["btn"] if strong else th["card"],
             **({} if strong else dict(stroke=th["line"], strokeWeight=2)))


def shown(stage):
    """The journal's entries at a stage, and the one the pointer is on or that was just kept."""
    return (J.ENTRIES + [J.KEPT], len(J.ENTRIES)) if stage == "kept" else (J.ENTRIES, HELD)


# ---------------------------------------------------------------- the stream, with words selected in it

def selected_row(th, selected):
    words = lambda text: T(text, 29, th["ink"], ALG, lh=44)
    line = H("line", [H("selection", [words(J.SELECTED)], fill=th["sel"] if selected else "none"), words(J.REST_1)])
    return e_row(th, "gm 4", NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [V("sel words", [line, words(J.REST_2)])], meta="narrates")


def stream(th, sx, top, h, selected=True, skip=2):
    rows = rows_beat3_e(th)[skip:] + [check_block(th), beat_sep(th, 4), selected_row(th, selected),
                                   e_say(th, "maren", C.MAREN4, attempt=C.MAREN4_ATT, order="said first", key="maren 4")]
    return at(V("stream", rows, w=1380, h=h, gap=20, mainAlign="max", clip=True), sx, top)


def keep_pill(th, x, y):
    """What shows over selected words: keep them, or keep the whole entry, or copy."""
    cut = lambda: RECT("cut", 2, 26, th["line"])
    return at(H("keep pill", [mark(th, "kept", 28), T("Keep these words", 20, th["ink"], ATK, "Bold"), T("Ctrl+J", 17, th["soft"]), cut(),
                              T("Keep it all", 20, th["ink"]), cut(), T("Copy", 20, th["ink"])],
                gap=14, pad=[10, 20, 10, 14], cornerRadius=14, fill=th["card"], stroke=th["open"], strokeWeight=2), x, y)


def add_pill(s, node, th):
    """Stand the pill over the selected words of a board already built. Returns the words' bounds."""
    sel = bounds(s, node)["selection"]
    spec = keep_pill(th, sel["x"], sel["y"] - 58)
    made = s.tool("run_command", command="node.create", params=dict(strip(spec), select=False, parent=node))
    found = []
    collect_images(spec, made, found)
    for node_id, path, w, h, _ in found:
        s.tool("run_command", command="file.placeImage", params={"path": path, "parent": node_id, "x": 0, "y": 0, "width": w, "height": h})
    return sel


# ---------------------------------------------------------------- the rail

def seat_card(th, who, kind, text, you=False, action=None):
    token = mark(th, "vacant", 48) if kind == "vacant" else tok(th, who, 48)
    label = NAMES[who] + (" · you" if you else "")
    col = th["names"]["garrow"] if kind == "vacant" else th["ink"]
    stat = T(text, 18, th["names"]["garrow"], ATK, "Bold") if kind == "vacant" else status(th, kind, text)
    edge = dict(stroke=th["open"], strokeWeight=2) if kind == "open" else \
        dict(stroke=th["names"]["garrow"], strokeWeight=2, dashes=[10, 8]) if kind == "vacant" else {}
    return H("seat " + who, [token, V("who", [T(label, 23, col, KREON, "SemiBold"), stat], gap=2), action],
             gap=14, pad=[12, 18, 12, 14], fill=th["card"], cornerRadius=14, **edge)


def seats4(th, vacant_text="seat is empty", action=None, everyone=False):
    garrow = seat_card(th, "garrow", "waiting", "say owed") if everyone else seat_card(th, "garrow", "vacant", vacant_text, action=action)
    return [seat_card(th, "gm", "gm", "opened beat 4"), seat_card(th, "ilse", "open", "say owed", you=True),
            garrow, seat_card(th, "maren", "said", "has had their say")]


def top_rail(th, w, seats, right, switch, side, small=False, look=True):
    left = H("rail left", [T(C.SCENE, 26 if small else 30, th["ink"], KREON, "SemiBold"), chip(th, "Beat 4")], gap=14, w=side)
    sizes = H("text size", [H("key", [T(k, 18, th["ink"], ATK, "Bold")], pad=[4, 10, 4, 10], cornerRadius=8, stroke=th["line"], strokeWeight=2)
                            for k in ("A−", "A+")], gap=8)
    return at(H("rail", [left, SPACER(), *seats, SPACER(),
                         H("rail right", [*right, *([sizes, None if small else theme_switch(th, switch)] if look else [])], w=side, mainAlign="max", gap=16)],
                w=w, h=112, gap=14, pad=[0, 36, 0, 36], fill=th["rail"]), 0, 0)


# ---------------------------------------------------------------- the journal's entries

def tools(th):
    return H("tools", [mark(th, n, 30) for n in ("goto", "up", "down", "remove")], gap=12)


def label_row(th, who, label, private, size=17, tooled=False):
    return H("label", [tok(th, who, 28) if who else mark(th, "note", 28), T(label, size, th["soft"], ATK, "Bold"),
                       H("p", [mark_private(th), T("privately to you", size, th["soft"])], gap=6) if private else None,
                       SPACER(), tools(th) if tooled else None], gap=10, sizingH="fill")


def mark_private(th):
    return IMG(th["private"], 20)


def entry_text(th, text, own, size, lh):
    out = []
    if text:
        out.append(T(text, size, th["ink"], ALG, lh=lh, wrap=True))
    if own:
        out.append(T(own, size, th["own"], ALG, "Italic", lh=lh, wrap=True))
    return out


def heading(th, sub=True, size=30, close=None):
    return H("journal head", [mark(th, "journal", 36), V("jt", [T("Your journal", size, th["ink"], KREON, "SemiBold"),
                              T("Ilse Varrow · only you can read this", 18, th["soft"]) if sub else None], gap=0), SPACER(), close],
             gap=12, sizingH="fill")


def caret(th, h=32):
    return RECT("caret", 3, h, th["open"])


def writing_line(th, compact=False):
    return H("write", [mark(th, "note", 30), T("Write a note…", 23, th["soft"], ALG, "Italic"), SPACER(), None if compact else T("Ctrl+N", 17, th["soft"])],
             gap=12, pad=[14, 18, 14, 14], cornerRadius=12, fill=th["field"], stroke=th["line"], strokeWeight=2, sizingH="fill")


def bar(th, h, at_=0.45, length=0.5):
    """The panel's own scroll bar."""
    return F("scroll", [at(RECT("thumb", 8, h * length, th["line"], cornerRadius=4), 0, h * at_)], w=8, h=h, sizingH="fixed", sizingV="fixed")


def board(name, th, size, children, x, y):
    return F(name, children, x=x, y=y, w=size[0], h=size[1], fill=th["bg"], clip=True)


# ---------------------------------------------------------------- A: the margin notebook

def a_entry(th, e, size, lh, tooled=False, editing=False):
    who, label, private, text, own = e
    body = [label_row(th, who, label, private, tooled=tooled)]
    if editing:
        body += [T(J.EDITING, size, th["own"], ALG, "Italic", lh=lh, wrap=True),
                 H("last", [T(J.EDITING_LAST, size, th["own"], ALG, "Italic", lh=lh), caret(th)], gap=2)]
    else:
        body += entry_text(th, text, own, size, lh)
    extra = dict(fill=th["field"], stroke=th["open"], strokeWeight=2, cornerRadius=10) if editing else \
        dict(fill=th["strip"], cornerRadius=10) if tooled else {}
    return V("entry " + label, body, gap=4, pad=[10, 12, 12, 12], sizingH="fill", **extra)


def a_panel(th, x, y, w, h, es, held, small=False):
    size, lh = (25, 35) if small else (27, 39)
    entries = []
    for i, e in enumerate(es):
        if i:
            entries.append(RECT("rule %d" % i, 10, 2, th["line"], sizingH="fill"))
        entries.append(a_entry(th, e, size, lh, tooled=(not small and i == held), editing=(small and i == held + 1)))
    list_h = h - (124 if small else 132) - 84
    scroll = H("list", [V("entries", entries, gap=6, h=list_h, sizingH="fill", mainAlign="max", clip=True), bar(th, list_h)], gap=10, sizingH="fill", crossAlign="min")
    page = V("page", [heading(th, size=27 if small else 30), scroll, writing_line(th, small)], gap=16, pad=[18, 14, 16, 16] if small else [20, 20, 20, 22],
             sizingH="fill", h=h, mainAlign="spaceBetween")
    spine = None if small else IMG("../../02-journal/elements/a-spine-%s.png" % th["ink_name"], 44, 1556, name="spine")
    return at(H("notebook", [spine, page], w=w, h=h, gap=0, crossAlign="min", fill=th["page"], stroke=th["line"], strokeWeight=2, cornerRadius=14, clip=True), x, y)


def board_a(th, sw, x, y, small=False, stage="still"):
    W, HH = SMALL if small else BIG
    sx = 537 if small else 846
    top, dock_h = 128, 392
    sh = HH - top - dock_h - 36 - 12
    back = H("bring back", [T("Bring back", 18, th["btnink"], ATK, "Bold")], pad=[8, 14, 8, 14], cornerRadius=10, fill=th["btn"])
    right = [button(th, "leave", None), button(th, "end", None)] if small else [button(th, "leave", "Leave"), button(th, "end", "End the scene")]
    es, held = shown(stage)
    kids = [stream(th, sx, top, sh, not small and stage == "still"), fade(th, sx, top, 1380), top_rail(th, W, seats4(th, action=back), right, sw, 470 if small else 700, small),
            a_panel(th, 20 if small else 64, top + 8, 497 if small else 718, HH - top - 8 - 36, es, held, small), dock(sx, HH - 36 - dock_h, 1380, dock_h, composer(th))]
    return board("A — The margin notebook%s, %s" % (", smallest window" if small else "", th["ink_name"]), th, (W, HH), kids, x, y)


# ---------------------------------------------------------------- B: the open book

def b_entry(th, e, gutter, size, lh, tooled=False):
    who, label, private, text, own = e
    name, beat = label.split(" · ")
    col = th["names"][who] if who else th["soft"]
    meta = [T(beat, 18, th["soft"], textAlign="right")]
    if private:
        meta.append(H("p", [mark_private(th), T("privately", 18, th["soft"])], gap=6))
    gn = V("gn", [T(name, 24, col, KREON, "SemiBold", textAlign="right"), *meta], gap=0, crossAlign="max")
    left = H("gutter", [gn, tok(th, who, 40) if who else mark(th, "note", 40)], gap=14, w=gutter, mainAlign="max", crossAlign="min")
    body = entry_text(th, text, own, size, lh) + ([tools(th)] if tooled else [])
    return H("entry " + label, [left, V("words", body, gap=6, sizingH="fill")], gap=26, pad=[12, 18, 14, 12], crossAlign="min", sizingH="fill",
             **(dict(fill=th["strip"], cornerRadius=12) if tooled else {}))


def b_page(th, x, y, w, h, es, held, small=False):
    size, lh = (28, 41) if small else (32, 47)
    gutter = 230 if small else 290
    entries = [b_entry(th, e, gutter, size, lh, tooled=(i == held)) for i, e in enumerate(es)]
    close = H("close", [T("Close the book", 19, th["soft"], ATK, "Bold"), T("Ctrl+B", 17, th["soft"])], gap=8, pad=[8, 14, 8, 14], cornerRadius=10,
              stroke=th["line"], strokeWeight=2)
    write = H("write", [F("g", [], w=gutter - 8, h=1), mark(th, "note", 34), T("Write a note…", size, th["soft"], ALG, "Italic")], gap=20,
              pad=[14, 18, 14, 12], sizingH="fill")
    list_h = h - 250
    return at(V("book page", [heading(th, size=34, close=close), RECT("head rule", 10, 2, th["line"], sizingH="fill"),
                              H("list", [V("entries", entries, gap=14, h=list_h, sizingH="fill", mainAlign="max", clip=True), bar(th, list_h)], gap=10, sizingH="fill", crossAlign="min"),
                              RECT("foot rule", 10, 2, th["line"], sizingH="fill"), write],
                gap=14, pad=[26, 26, 10, 110 if not small else 34], w=w, h=h, fill=th["page"], stroke=th["line"], strokeWeight=2, cornerRadius=[16, 4, 4, 16], clip=True), x, y)


def b_notice(th, x, y):
    back = H("bring back", [T("Bring Garrow back", 19, th["btnink"], ATK, "Bold")], pad=[9, 18, 9, 18], cornerRadius=10, fill=th["btn"])
    return at(H("notice", [mark(th, "vacant", 40), T("Garrow Teague’s seat is empty.", 22, th["ink"], ATK, "Bold"),
                           T("Nothing is lost, and the table waits. Only you see this.", 20, th["soft"]), SPACER(), back],
                gap=14, pad=[12, 14, 12, 18], w=1380, h=72, cornerRadius=14, fill=th["notice"], stroke=th["names"]["garrow"], strokeWeight=2, dashes=[10, 8]), x, y)


def b_choice(th, x, y):
    def option(icon, title, text, strong):
        return H("option " + title, [mark(th, icon, 44), V("t", [T(title, 25, th["ink"], KREON, "SemiBold"), T(text, 20, th["soft"], lh=28, wrap=True)], gap=2, sizingH="fill")],
                 gap=16, pad=[16, 20, 18, 18], cornerRadius=12, crossAlign="min", sizingH="fill", fill=th["field"], stroke=th["open"] if strong else th["line"], strokeWeight=2)
    return at(V("choice", [option("leave", "Leave for now", "Saves here, in the middle of the beat, and closes the table. Start it again to go on.", True),
                           option("end", "End the scene", "Ends it for the whole party. Nothing more can happen in this scene. You will be asked once more.", False)],
                gap=12, pad=16, w=640, cornerRadius=16, fill=th["card"], stroke=th["open"], strokeWeight=2), x, y)


def board_b(th, sw, x, y, small=False, stage="still"):
    W, HH = SMALL if small else BIG
    top, dock_h = 128, 392
    sx = W - 1380 - (24 if small else 96)
    px, pw = (20, sx - 44) if small else (64, sx - 64 - 60)
    sh = HH - top - 80 - dock_h - 36 - 12
    right = [button(th, "leave", "Leave" if small else "Leave the table")]
    ribbon = None if small else at(IMG("../../02-journal/elements/b-ribbon-%s.png" % th["ink_name"], 52, 203, name="ribbon"), px + 34, top)
    es, held = shown(stage)
    kids = [stream(th, sx, top + 84, sh, not small and stage == "still"), fade(th, sx, top + 84, 1380), top_rail(th, W, seats4(th), right, sw, 560 if small else 700, small),
            b_page(th, px, top + 8, pw, HH - top - 8 - 36, es, held, small), ribbon, b_notice(th, sx, top + 8),
            dock(sx, HH - 36 - dock_h, 1380, dock_h, composer(th)), b_choice(th, W - 640 - 150, 104) if small else None]
    return board("B — The open book%s, %s" % (", smallest window" if small else "", th["ink_name"]), th, (W, HH), [k for k in kids if k], x, y)


# ---------------------------------------------------------------- C: the index and the card

def shorten(words, limit):
    return words if len(words) <= limit else words[:limit].rsplit(" ", 1)[0].rstrip(".,;:”") + "…"


def c_line(th, e, chosen):
    who, label, private, text, own = e
    words = (own or text) if who is None else text
    limit = 46
    short = shorten(words, limit)
    return H("line " + label, [tok(th, who, 30) if who else mark(th, "note", 30),
                               T(short, 23, th["ink"], ALG, "Italic" if who is None else "Regular"), SPACER(),
                               mark_private(th) if private else None, T(label.rsplit(" ", 1)[1], 18, th["soft"])],
             gap=12, pad=[9, 14, 9, 12], sizingH="fill", cornerRadius=10, **(dict(fill=th["strip"], stroke=th["accent"], strokeWeight=2) if chosen else {}))


def c_panel(th, x, y, w, h, es, held, small=False):
    chosen = held
    lines = [c_line(th, e, i == chosen) for i, e in enumerate(es)]
    if small:
        for node, e in zip(lines, es):
            short = (e[3] or e[4])
            node["children"][1]["characters"] = shorten(short, 27)
    who, label, private, text, own = es[chosen]
    size, lh = (29, 42) if small else (34, 50)
    tw = 459 if small else 600
    note = [T(text, size, th["ink"], ALG, lh=lh, wrap=True)]
    if small:
        note.append(H("w", [T("He has not told Maren.", size, th["own"], ALG, "Italic", lh=lh), caret(th, 38)], gap=3))
    elif private:
        note.append(T("He has not told Maren. Why only me?", size, th["own"], ALG, "Italic", lh=lh, wrap=True))
    card = V("card", [*note, SPACER(), tools(th)], gap=14, pad=[22, 24, 22, 24], sizingH="fill", sizingV="fill",
             fill=th["field"] if th["ink_name"] == "paper" else "#2D251D", stroke=th["soft"], strokeWeight=2, cornerRadius=[0, 14, 14, 14])
    tab = F("tabrow", [IMG("../../02-journal/elements/c-tab-%s.png" % th["ink_name"], tw, tw * 52 / 660, name="tab"),
                       at(label_row(th, who, label, False, size=17), 16, 5 if small else 10)], w=tw, h=tw * 52 / 660 - 1)
    tab["children"][1]["width"] = tw - 110
    tab["children"][1]["props"]["sizingH"] = "fixed"
    if private:
        card["children"].insert(0, H("p", [mark_private(th), T("said privately to you", 18, th["soft"])], gap=6))
    new = button(th, "note", "New", key=None if small else "Ctrl+N")
    return at(V("card box", [heading(th, sub=not small, size=27 if small else 30, close=new), V("index", lines, gap=4, pad=[6, 0, 6, 0], sizingH="fill"),
                             V("open card", [tab, card], gap=0, sizingH="fill", sizingV="fill")],
                w=w, h=h, gap=16, pad=[20, 18, 18, 18], fill=th["page"], stroke=th["line"], strokeWeight=2, cornerRadius=14, clip=True), x, y)


def c_sitting(th, x, y, w):
    def who(key, text, vacant=False, you=False):
        back = H("bring back", [T("Bring back", 19, th["btnink"], ATK, "Bold")], pad=[8, 16, 8, 16], cornerRadius=10, fill=th["btn"]) if vacant else None
        return H("row " + key, [mark(th, "vacant", 38) if vacant else tok(th, key, 38), T(NAMES[key] + (" · you" if you else ""), 23, th["ink"], KREON, "SemiBold"),
                                SPACER(), T(text, 19, th["names"]["garrow"] if vacant else th["soft"], ATK, "Bold" if vacant else "Regular"), back],
                 gap=12, pad=[6, 0, 6, 0], sizingH="fill")

    def act(icon, title, text):
        return H("act " + title, [mark(th, icon, 40), V("t", [T(title, 24, th["ink"], KREON, "SemiBold"), T(text, 19, th["soft"], lh=27, wrap=True)], gap=2, sizingH="fill")],
                 gap=14, pad=[14, 18, 16, 16], cornerRadius=12, crossAlign="min", sizingH="fill", fill=th["card"], stroke=th["line"], strokeWeight=2)
    return at(V("sitting", [V("sh", [T("This sitting", 30, th["ink"], KREON, "SemiBold"), T("Only you see this", 18, th["soft"])], gap=0),
                            V("rows", [who("gm", "at the table"), who("ilse", "at the table", you=True), who("garrow", "seat is empty", vacant=True), who("maren", "at the table")], gap=2, sizingH="fill"),
                            act("leave", "Leave for now", "Saves here, in the middle of the beat, and closes the table. Start it again to go on."),
                            act("end", "End the scene", "Ends it for the whole party. Nothing more can happen in this scene.")],
                w=w, gap=18, pad=[20, 22, 22, 22], fill=th["page"], stroke=th["line"], strokeWeight=2, cornerRadius=14), x, y)


def board_c(th, sw, x, y, small=False, stage="still"):
    W, HH = SMALL if small else BIG
    sx = 537 if small else 846
    top, dock_h = 128, 392
    sh = HH - top - dock_h - 36 - 12
    right = [button(th, "vacant", "This sitting")] if small else []
    es, held = shown(stage)
    kids = [stream(th, sx, top, sh, not small and stage == "still"), fade(th, sx, top, 1380), top_rail(th, W, seats4(th), right, sw, 470 if small else 700, small),
            c_panel(th, 20 if small else 64, top + 8, 497 if small else 718, HH - top - 8 - 36, es, held, small),
            None if small else c_sitting(th, 2290, top + 8, 718), dock(sx, HH - 36 - dock_h, 1380, dock_h, composer(th))]
    return board("C — The index and the card%s, %s" % (", smallest window" if small else "", th["ink_name"]), th, (W, HH), [k for k in kids if k], x, y)


def b_closed(th, sw, x, y):
    """B with the book closed: the stream stands in the middle again, and the ribbon opens the book."""
    W, HH = BIG
    top, dock_h, sx = 128, 392, 846
    ribbon = at(V("ribbon tab", [IMG("../../02-journal/elements/b-ribbon-%s.png" % th["ink_name"], 52, 203, name="ribbon"),
                                 T("Your journal", 22, th["ink"], KREON, "SemiBold"), T("%d notes" % len(J.ENTRIES), 18, th["soft"]), T("Ctrl+B", 17, th["soft"])],
                  gap=4, crossAlign="min"), 98, top - 16)
    kids = [stream(th, sx, top + 84, HH - top - 80 - dock_h - 48, False), fade(th, sx, top + 84, 1380),
            top_rail(th, W, seats4(th), [button(th, "leave", "Leave the table")], sw, 700), ribbon, b_notice(th, sx, top + 8),
            dock(sx, HH - 36 - dock_h, 1380, dock_h, composer(th))]
    return board("B — The open book, closed, %s" % th["ink_name"], th, BIG, kids, x, y)


# ---------------------------------------------------------------- the merges: A's notebook, and the sitting at the right

def act(th, icon, title, text):
    return H("act " + title, [mark(th, icon, 40), V("t", [T(title, 24, th["ink"], KREON, "SemiBold"), T(text, 19, th["soft"], lh=27, wrap=True)], gap=2, sizingH="fill")],
             gap=14, pad=[14, 18, 16, 16], cornerRadius=12, crossAlign="min", sizingH="fill", fill=th["card"], stroke=th["line"], strokeWeight=2)


LEAVE = "Saves here, in the middle of the beat, and closes the table. Start it again to go on."
END = "Ends it for the whole party. Nothing more can happen in this scene."


def act_end_asked(th):
    """`End the scene`, once pressed: it asks again where it stood."""
    yes = H("end it", [T("End it for everyone", 19, th["ink"], ATK, "Bold")], pad=[9, 14, 9, 14], cornerRadius=10, stroke=th["accent"], strokeWeight=2)
    no = H("go on", [T("Go on playing", 19, th["btnink"], ATK, "Bold")], pad=[9, 14, 9, 14], cornerRadius=10, fill=th["btn"])
    return V("act end asked", [H("h", [mark(th, "end", 40), T("End the scene?", 24, th["ink"], KREON, "SemiBold")], gap=14),
                               T("Nothing more can happen in this scene once it ends. Your journal stays.", 19, th["soft"], lh=27, wrap=True),
                               H("answers", [no, yes], gap=10)],
             gap=12, pad=[14, 16, 18, 16], cornerRadius=12, sizingH="fill", fill=th["card"], stroke=th["accent"], strokeWeight=2)


def bring_back(th, text="Bring back"):
    return H("bring back", [T(text, 19, th["btnink"], ATK, "Bold")], pad=[9, 16, 9, 16], cornerRadius=10, fill=th["btn"])


def d_sitting(th, x, y, w, small=False):
    def who(key, you=False, vacant=False):
        return H("row " + key, [mark(th, "vacant", 38) if vacant else tok(th, key, 38), T(NAMES[key] + (" · you" if you else ""), 23, th["ink"], KREON, "SemiBold"), SPACER(),
                                T("seat is empty" if vacant else "at the table", 19, th["names"]["garrow"] if vacant else th["soft"], ATK, "Bold" if vacant else "Regular") if not (small and vacant) else None,
                                bring_back(th) if vacant else None], gap=12, pad=[6, 0, 6, 0], sizingH="fill")
    return at(V("sitting", [V("sh", [T("This sitting", 30, th["ink"], KREON, "SemiBold"), T("Only you see this", 18, th["soft"])], gap=0),
                            V("rows", [who("gm"), who("ilse", you=True), who("garrow", vacant=True), who("maren")], gap=2, sizingH="fill"),
                            act(th, "leave", "Leave for now", LEAVE), act_end_asked(th) if small else act(th, "end", "End the scene", END)],
                w=w, gap=16, pad=[20, 20, 20, 20], fill=th["page"], stroke=th["line"], strokeWeight=2, cornerRadius=14), x, y)


def e_sitting(th, sw, w, everyone, small=False, letter="E"):
    """The quiet corner: nothing about seats while everyone is here, and the window's own settings with the rest."""
    keys = [H("key", [T(k, 19, th["ink"], ATK, "Bold")], pad=[6, 13, 6, 13], cornerRadius=8, stroke=th["line"], strokeWeight=2) for k in ("A−", "A+")]
    look = H("look", [T("Text", 19, th["soft"]), *keys, SPACER(), theme_switch(th, sw)], gap=8, sizingH="fill")
    if everyone:
        here = None if letter == "F" else H("here", [IMG(th["said"], 24), T("Everyone is at the table.", 20, th["soft"])], gap=10, sizingH="fill")
    else:
        here = V("empty seat", [H("eh", [mark(th, "vacant", 44), V("et", [T("Garrow Teague’s seat is empty", 24, th["ink"], KREON, "SemiBold"),
                                 T("Nothing is lost, and the table waits.", 19, th["soft"])], gap=2, sizingH="fill"), None if small else bring_back(th)], gap=14, sizingH="fill"),
                                bring_back(th) if small else None],
                 gap=10, pad=[14, 16, 14, 16], cornerRadius=12, sizingH="fill", fill=th["notice"], stroke=th["names"]["garrow"], strokeWeight=2, dashes=[10, 8])
    return V("sitting", [H("sh", [T("This sitting", 27, th["ink"], KREON, "SemiBold"), SPACER(), T("only you see this", 18, th["soft"])], gap=10, sizingH="fill"),
                         here, act(th, "leave", "Leave for now", LEAVE), act(th, "end", "End the scene", END), look],
             w=w, gap=14, pad=[18, 20, 18, 20], fill=th["page"], stroke=th["line"], strokeWeight=2, cornerRadius=14)


def board_merge(letter, title, th, sw, x, y, small, everyone=None):
    W, HH = SMALL if small else BIG
    sx = 537 if small else 846
    top, dock_h = 128, 392
    sh = HH - top - dock_h - 36 - 12
    es, held = shown("still")
    everyone = (letter != "D" and small) if everyone is None else everyone
    rx, rw = (sx + 1380 + 20, 497) if small else (2290, 718)
    if letter == "D":
        right = d_sitting(th, rx, top + 8, rw, small)
    elif letter == "F":
        right = at(e_sitting(th, sw, rw, everyone, small, "F"), rx, top + 8)
    else:
        right = at(V("corner", [e_sitting(th, sw, rw, everyone, small)], w=rw, h=HH - top - 8 - 36, mainAlign="max"), rx, top + 8)
    kids = [stream(th, sx, top, sh, not small), fade(th, sx, top, 1380),
            top_rail(th, W, seats4(th, everyone=everyone), [], sw, 470 if small else 700, small, look=letter == "D"),
            a_panel(th, 20 if small else 64, top + 8, 497 if small else 718, HH - top - 8 - 36, es, held, small), right,
            dock(sx, HH - 36 - dock_h, 1380, dock_h, composer(th))]
    return board("%s — %s%s%s, %s" % (letter, title, ", everyone here" if everyone and letter == "F" and not small else "", ", smallest window" if small else "", th["ink_name"]), th, (W, HH), kids, x, y)


def board_d(th, sw, x, y, small=False, stage="still"):
    return board_merge("D", "The notebook and the table", th, sw, x, y, small)


def board_e2(th, sw, x, y, small=False, stage="still"):
    return board_merge("E", "The notebook and the quiet corner", th, sw, x, y, small)


def board_f(th, sw, x, y, small=False, stage="still"):
    return board_merge("F", "The notebook and the sitting", th, sw, x, y, small)


def f_everyone(th, sw, x, y):
    return board_merge("F", "The notebook and the sitting", th, sw, x, y, False, True)


def f_state(state, th, sw, x, y):
    """F at three further moments: a seat still arriving, the scene's end asked once more, and the scene ended."""
    W, HH = BIG
    sx, top = 846, 128
    ended = state == "ended"
    dock_h = 132 if ended else 392
    es, held = shown("kept" if ended else "still")
    cards = [seat_card(th, "gm", "gm", "opened beat 4"), seat_card(th, "ilse", "open", "say owed", you=True),
             seat_card(th, "garrow", "waiting", "taking their seat" if state == "arriving" else "say owed"), seat_card(th, "maren", "said", "has had their say")]
    if ended:
        cards = [seat_card(th, k, "gm", "scene ended", you=k == "ilse") for k in ("gm", "ilse", "garrow", "maren")]
    if state == "arriving":
        note = H("arriving", [tok(th, "garrow", 40), V("at", [T("Garrow Teague is taking their seat", 24, th["ink"], KREON, "SemiBold"),
                                                              T("You can read and write meanwhile.", 19, th["soft"])], gap=2, sizingH="fill")],
                 gap=14, pad=[14, 16, 14, 16], cornerRadius=12, sizingH="fill", fill=th["notice"])
        acts = [note, act(th, "leave", "Leave for now", LEAVE), act(th, "end", "End the scene", END)]
    elif state == "asked":
        acts = [act(th, "leave", "Leave for now", LEAVE), act_end_asked(th)]
    else:
        acts = [act(th, "leave", "Close the window", "Everyone has been told that the scene is over. Your journal is kept for the next one.")]
    keys = [H("key", [T(k, 19, th["ink"], ATK, "Bold")], pad=[6, 13, 6, 13], cornerRadius=8, stroke=th["line"], strokeWeight=2) for k in ("A−", "A+")]
    panel = at(V("sitting", [H("sh", [T("This sitting", 27, th["ink"], KREON, "SemiBold"), SPACER(), T("only you see this", 18, th["soft"])], gap=10, sizingH="fill"),
                             *acts, H("look", [T("Text", 19, th["soft"]), *keys, SPACER(), theme_switch(th, sw)], gap=8, sizingH="fill")],
                 w=718, gap=14, pad=[18, 20, 18, 20], fill=th["page"], stroke=th["line"], strokeWeight=2, cornerRadius=14), 2290, top + 8)
    if ended:
        foot = H("ended", [mark(th, "end", 52), V("et", [T("The scene has ended", 28, th["ink"], KREON, "SemiBold"),
                                                       T("You can still read it, and keep notes from it.", 21, th["soft"])], gap=4, sizingH="fill")],
                 gap=20, pad=[22, 28, 22, 28], w=1380, h=dock_h, fill=th["card"], stroke=th["line"], strokeWeight=2, cornerRadius=16)
    else:
        foot = composer(th)
    kids = [stream(th, sx, top, HH - top - dock_h - 48, False, 0), fade(th, sx, top, 1380), top_rail(th, W, cards, [], sw, 700, look=False),
            a_panel(th, 64, top + 8, 718, HH - top - 44, es, held, False), panel, dock(sx, HH - 36 - dock_h, 1380, dock_h, foot)]
    names = {"arriving": "a seat arriving", "asked": "ending asked again", "ended": "the scene ended"}
    return board("F — The notebook and the sitting, %s, %s" % (names[state], th["ink_name"]), th, BIG, kids, x, y)


F_STATES = [("everyone", f_everyone)] + [(k, (lambda k: lambda *a: f_state(k, *a))(k)) for k in ("arriving", "asked", "ended")]
MERGES = [("d", "d-notebook-and-table", board_d), ("e", "e-notebook-and-corner", board_e2),
          ("f", "f-notebook-and-sitting", board_f)]
ALTERNATIVES = [("a", "a-margin-notebook", board_a), ("b", "b-open-book", board_b), ("c", "c-index-and-card", board_c)]
