"""The three merged boards (D, E, F), each in a still state and in the state just before the roll."""
from dsl import *
import content as C

TRAY = dict(fill="#12302F", stroke="#1F4B48", label="#8FD0C6", text="#B9D6D0", ink="#F1E7D3", deep="#0D2423", ok="#9CC08A")
NAMES = dict(gm="Game master", ilse="Ilse Varrow", garrow="Garrow Teague", maren="Maren Esk", npc="The ferryman")

DARK = dict(
    bg="#17130F", rail="#1D1813", card="#231D17", strip="#2D251D", line="#3A3027", ink="#F1E7D3", soft="#A89A82",
    accent="#E8A33D", open="#E8A33D", q="#9DB4C0", qfill="#192126", field="#1A1511", btn="#E8A33D", btnink="#17130F", segink="#17130F",
    outfill="#172523", names=dict(gm="#F1E7D3", ilse="#E8A33D", garrow="#8FB4D6", maren="#A6CA94", npc="#CDBFA6"),
    tokens=dict(gm="b-token-gm.png", ilse="b-token-ilse.png", garrow="b-token-garrow.png", maren="b-token-maren.png",
                npc="b-token-npc.png"),
    attempt="b-attempt.png", private="b-private.png", passimg="b-pass.png", said="b-said.png", waiting="b-waiting.png",
    question="m-question-dark.png", answer="m-answer-dark.png")
PAPER = dict(
    bg="#F3EBDA", rail="#E9DEC6", card="#FBF6EA", strip="#F8EED9", line="#D3C5A8", ink="#2B2118", soft="#6B5D4B",
    accent="#7B2D22", open="#B4541A", q="#3F5E6E", qfill="#E8EDEA", field="#FFFDF7", btn="#2B2118", btnink="#FBF6EA", segink="#FBF6EA",
    outfill="#FBF6EA", names=dict(gm="#2B2118", ilse="#8F5A08", garrow="#2F5F8A", maren="#3F6F33", npc="#6B5D4B"),
    tokens=dict(gm="m-token-gm-paper.png", ilse="m-token-ilse-paper.png", garrow="m-token-garrow-paper.png",
                maren="m-token-maren-paper.png", npc="m-token-npc-paper.png"),
    attempt="a-attempt.png", private="a-private.png", passimg="a-pass.png", said="m-said-paper.png",
    waiting="m-waiting-paper.png", question="m-question-paper.png", answer="m-answer-paper.png")


def at(node, x, y):
    node["x"], node["y"] = x, y
    return node


def tok(th, who, size):
    return IMG(th["tokens"][who], size, name="token")


def chip(th, text):
    return H("chip", [CAPS(text, 17, th["soft"])], pad=[6, 12, 6, 12], cornerRadius=10, stroke=th["line"], strokeWeight=2)


def status(th, kind, text):
    mark = {"said": th["said"], "waiting": th["waiting"]}.get(kind)
    col = th["open"] if kind == "open" else th["soft"]
    return H("status", [IMG(mark, 22) if mark else None, T(text, 18, col, style="Bold" if kind == "open" else "Regular")], gap=8)


def seat(th, who, kind, text, you=False, w=None):
    label = NAMES[who] + (" · you" if you else "")
    extra = dict(stroke=th["open"], strokeWeight=2) if kind == "open" else {}
    return H("seat " + who, [tok(th, who, 48), V("who", [T(label, 23, th["ink"], KREON, "SemiBold"), status(th, kind, text)], gap=2)],
             gap=14, pad=[12, 20, 12, 14], fill=th["card"], cornerRadius=14, w=w, **extra)


def text_size(th):
    key = lambda label: H("key", [T(label, 18, th["ink"], ATK, "Bold")], pad=[4, 10, 4, 10], cornerRadius=8, stroke=th["line"], strokeWeight=2)
    return H("text size", [T("Text size", 18, th["soft"]), key("A−"), key("A+")], gap=8)


def unread(th):
    return H("unread", [RECT("l", 10, 2, th["open"], sizingH="fill"), CAPS("New since you last read", 15, th["open"]),
                        RECT("r", 10, 2, th["open"], sizingH="fill")], gap=18, pad=[2, 0, 2, 0], sizingH="fill")


def theme_switch(th, active):
    opts = [H("opt", [T(o, 18, th["segink"] if i == active else th["soft"], ATK, "Bold" if i == active else "Regular")],
              pad=[5, 14, 5, 14], cornerRadius=8, fill=(th["accent"] if i == active else "none")) for i, o in enumerate(["Light", "Dark"])]
    return H("theme", opts, gap=2, pad=3, cornerRadius=11, fill=th["field"], stroke=th["line"], strokeWeight=2)


def rail(th, beat, seats, note, h=112, switch=None):
    left = H("rail left", [T(C.SCENE, 30, th["ink"], KREON, "SemiBold"), chip(th, "Beat %d" % beat)], gap=18, w=700)
    right = H("rail right", [T(note, 20, th["soft"]), text_size(th), theme_switch(th, switch) if switch is not None else None],
              w=700, mainAlign="max", gap=24)
    return at(H("rail", [left, SPACER(), *seats, SPACER(), right], w=3072, h=h, gap=16, pad=[0, 64, 0, 64], fill=th["rail"]), 0, 0)


def attempt_strip(th, text, serif=False, size=25, lh=36):
    fam, sty = (ALG, "Italic") if serif else (ATK, "Regular")
    return H("attempt", [IMG(th["attempt"], 28),
                         V("a", [CAPS("Attempts", 16, th["accent"]), T(text, size, th["ink"], fam, sty, lh=lh, wrap=True)], gap=2, sizingH="fill")],
             gap=14, pad=[10, 18, 12, 18], crossAlign="min", fill=th["strip"], cornerRadius=10, stroke=th["accent"],
             strokeWeight=5, strokeSides=[0, 0, 0, 5], strokeAlign="inside", clip=True, sizingH="fill")


def pass_chip(th):
    return H("pass", [IMG(th["passimg"], 24), T("Passes: attempts nothing this beat", 20, th["soft"])], gap=10)


def private_tag(th):
    return H("private", [IMG(th["private"], 22), T("privately, to you", 19, th["soft"])], gap=8)


def question(th, serif=False, pad=None):
    fam, sty, size, lh = (ALG, "Regular", 27, 38) if serif else (ATK, "Regular", 24, 34)
    return H("question", [IMG(th["question"], 36),
                          V("qa", [H("qh", [T("Ilse asks the GM", 20, th["q"], ATK, "Bold"), T("a question, not her say", 18, th["soft"])], gap=12),
                                   T("“" + C.Q_ASK + "”", size, th["ink"], fam, sty, lh=lh, wrap=True),
                                   H("ans", [IMG(th["answer"], 24), T(C.Q_ANS, size, th["ink"], ALG, "Italic", lh=lh, wrap=True)],
                                     gap=10, crossAlign="min", sizingH="fill")], gap=4, sizingH="fill")],
             gap=16, pad=pad or [10, 18, 12, 18], crossAlign="min", cornerRadius=12, fill=th["qfill"], stroke=th["q"], strokeWeight=2, sizingH="fill")


def tray_record(w=None, die=84, radius=(18, 18, 0, 0), **extra):
    result = V("result", [H("pill", [CAPS("Success", 20, TRAY["fill"], spacing="6%")], pad=[6, 16, 6, 16], fill=TRAY["ok"], cornerRadius=20),
                          T("Rolled before\nanyone saw it", 17, TRAY["text"], lh=22)], gap=8)
    what = V("what", [CAPS("Check · called by the GM", 16, TRAY["label"]), T(C.CHECK_T, 31, TRAY["ink"], KREON, "SemiBold"),
                      T(C.CHECK_S, 21, TRAY["text"])], gap=2, sizingH="fill")
    props = dict(sizingH="fill") if w is None else {}
    props.update(extra)
    return H("check tray", [what, IMG("dice/die-5.png", die, face=0.45, name="die a"), IMG("dice/die-4.png", die, face=0.45, name="die b"),
                            T("9", 72, TRAY["ink"], KREON, "Bold", name="total"), result],
             gap=26, pad=[20, 30, 20, 30], fill=TRAY["fill"], stroke=TRAY["stroke"], strokeWeight=2, cornerRadius=list(radius), w=w, **props)


def outcome(th, radius=(0, 0, 18, 18), size=28, lh=42, pad=None, w=None):
    props = dict(sizingH="fill") if w is None else {}
    return H("outcome", [tok(th, "gm", 40),
                         V("o", [CAPS("What happens", 16, th["soft"]), T(C.OUTCOME, size, th["ink"], ALG, lh=lh, wrap=True)], gap=4, sizingH="fill")],
             gap=16, pad=pad or [16, 26, 20, 22], crossAlign="min", fill=th["outfill"], stroke=TRAY["stroke"], strokeWeight=2,
             cornerRadius=list(radius), w=w, **props)


def check_block(th):
    return V("check block", [tray_record(), outcome(th)], gap=0, sizingH="fill")


def seg(th, options, active=0):
    return H("seg", [H("opt", [T(o, 20, th["segink"] if i == active else th["soft"], ATK, "Bold" if i == active else "Regular")],
                       pad=[8, 18, 8, 18], cornerRadius=10, fill=(th["accent"] if i == active else "none")) for i, o in enumerate(options)],
             gap=4, pad=4, cornerRadius=14, fill=th["field"], stroke=th["line"], strokeWeight=2)


def field(th, label, text):
    return V("field", [CAPS(label, 15, th["soft"]), T(text, 25, th["ink"], lh=36, wrap=True)], gap=4, pad=[12, 18, 14, 18],
             fill=th["field"], stroke=th["line"], strokeWeight=2, cornerRadius=12, sizingH="fill")


def ask_button(th):
    return H("ask", [IMG(th["question"], 26), T("Ask the GM a question", 20, th["q"], ATK, "Bold")], gap=10, pad=[8, 16, 8, 12],
             cornerRadius=12, stroke=th["q"], strokeWeight=2)


def send_button(th):
    return H("send", [T("Have your say", 22, th["btnink"], ATK, "Bold")], pad=[12, 26, 12, 26], cornerRadius=12, fill=th["btn"])


def composer(th):
    return V("composer", [
        H("head", [tok(th, "ilse", 40), T("Your say", 27, th["ink"], KREON, "SemiBold"), T("Ilse Varrow · beat 4", 20, th["soft"]),
                   SPACER(), seg(th, ["Aloud", "Privately to…"])], gap=14, sizingH="fill"),
        field(th, "Words · optional", C.DRAFT_W),
        H("attempt row", [seg(th, ["Attempt", "Pass"]), field(th, "What Ilse attempts", C.DRAFT_A)], gap=14, crossAlign="min", sizingH="fill"),
        H("foot", [ask_button(th), T("A question does not use your say.", 18, th["soft"]), SPACER(),
                   T("One say each beat. Nothing times out.", 18, th["soft"]), send_button(th)], gap=16, sizingH="fill")],
        gap=14, pad=[18, 22, 18, 22], fill=th["card"], stroke=th["open"], strokeWeight=2, cornerRadius=18, sizingH="fill")


def queue_item(th, n, text, now):
    col = th["ink"] if now else th["soft"]
    return H("q%d" % n, [T(str(n), 18, th["soft"], ATK, "Bold"), T(text, 21, col), T("now" if now else "done", 18, th["open"] if now else th["soft"], ATK, "Bold")],
             gap=12, pad=[8, 16, 8, 16], cornerRadius=10, **(dict(stroke=th["open"], strokeWeight=2) if now else dict(stroke=th["line"], strokeWeight=2)))


def composer_waiting(th):
    return V("composer", [
        H("head", [tok(th, "ilse", 40), T("You have had your say", 27, th["ink"], KREON, "SemiBold"), T("Ilse Varrow · beat 3", 20, th["soft"])], gap=14),
        T("The GM is resolving the attempts in the order they were declared.", 22, th["soft"]),
        H("queue", [queue_item(th, 1, "Garrow tests the guide rope", False), queue_item(th, 2, "Ilse reads the ferryman", True)], gap=14)],
        gap=14, pad=[18, 22, 20, 22], fill=th["card"], stroke=th["line"], strokeWeight=2, cornerRadius=18, sizingH="fill")


def dock(x, y, w, h, child):
    return at(V("composer dock", [child], w=w, h=h, mainAlign="max"), x, y)


def beat_sep(th, n):
    return H("beat sep %d" % n, [RECT("l", 10, 2, th["line"], sizingH="fill"), CAPS("Beat %d" % n, 17, th["soft"]),
                                 RECT("r", 10, 2, th["line"], sizingH="fill")], gap=18, pad=[6, 0, 6, 0], sizingH="fill")


def fade(th, x, y, w, h=64):
    return at(RECT("top fade", w, h, None, fills=[{"type": "linearGradient", "stops": [th["bg"], th["bg"] + "00"],
                                                   "from": [0.5, 0.0], "to": [0.5, 1.0]}]), x, y)


def rail_seats(th, state):
    if state == "still":
        return [seat(th, "gm", "gm", "has spoken"), seat(th, "ilse", "open", "your say is open", you=True),
                seat(th, "garrow", "waiting", "still to have his say"), seat(th, "maren", "said", "has had her say"),
                seat(th, "npc", "npc", "here, played by the GM")]
    return [seat(th, "gm", "open", "resolving the attempts"), seat(th, "ilse", "said", "has had her say", you=True),
            seat(th, "garrow", "said", "has had his say"), seat(th, "maren", "said", "has had her say"),
            seat(th, "npc", "npc", "here, played by the GM")]


# ---------------------------------------------------------------- D: the table, tightened

def d_say(th, who, words, attempt=None, passes=False, private=False, you=False, order=None):
    head = H("head", [tok(th, who, 44), T(NAMES[who], 25, th["names"][who], KREON, "SemiBold"),
                      chip(th, "you") if you else None, private_tag(th) if private else None, SPACER(),
                      T(order, 18, th["soft"]) if order else None], gap=12, sizingH="fill")
    body = [head, T(words, 25, th["ink"], lh=38, wrap=True)]
    if attempt:
        body.append(attempt_strip(th, attempt))
    if passes:
        body.append(pass_chip(th))
    props = dict(fill=th["card"], cornerRadius=14)
    if private:
        props.update(stroke=th["soft"], strokeWeight=2, dashes=[10, 8])
    return V("say " + who, body, gap=10, pad=[14, 22, 16, 22], sizingH="fill", **props)


def d_gm(th, text, name="gm"):
    return H(name, [tok(th, "gm", 44), V("g", [CAPS("Game master", 16, th["soft"]), T(text, 29, th["ink"], ALG, lh=44, wrap=True)], gap=4, sizingH="fill")],
             gap=14, pad=[6, 22, 6, 22], crossAlign="min", sizingH="fill")


def d_npc(th, text):
    return V("npc", [H("head", [tok(th, "npc", 40), T(NAMES["npc"], 24, th["names"]["npc"], KREON, "SemiBold"), T("played by the GM", 18, th["soft"])], gap=12),
                     T(text, 25, th["ink"], lh=38, wrap=True)], gap=8, pad=[14, 22, 16, 22], cornerRadius=14, stroke=th["line"], strokeWeight=2, sizingH="fill")


def rows_beat3_d(th):
    return [d_gm(th, C.NARR3, "gm 3"), d_npc(th, C.FERRY),
            d_say(th, "maren", C.MAREN3, passes=True, order="said first"),
            d_say(th, "garrow", C.GARROW3, attempt=C.GARROW3_ATT, private=True, order="said second"),
            question(th),
            d_say(th, "ilse", C.ILSE3, attempt=C.ILSE3_ATT, you=True, order="said third")]


def board_d(state, x, y):
    th = DARK
    sx, sw = 836, 1400
    rows = rows_beat3_d(th)
    if state == "still":
        rows += [unread(th), check_block(th), beat_sep(th, 4), d_gm(th, C.NARR4, "gm 4"),
                 d_say(th, "maren", C.MAREN4, attempt=C.MAREN4_ATT, order="said first")]
        comp, beat, note = composer(th), 4, "Two says still to come"
    else:
        comp, beat, note = composer_waiting(th), 3, "Everyone has had their say"
    stream = at(V("stream", rows, w=sw, h=1160, gap=14, mainAlign="max", clip=True), sx, 128)
    name = "D — The table, tightened" if state == "still" else "D before the roll"
    return F(name, [stream, fade(th, sx, 128, sw), rail(th, beat, rail_seats(th, state), note), dock(sx, 1300, sw, 392, comp)],
             x=x, y=y, w=3072, h=1728, fill=th["bg"], clip=True)


# ---------------------------------------------------------------- E: the paper table

def e_row(th, key, name, namecol, token, body, meta=None):
    gn = V("gn", [T(name, 24, namecol, KREON, "SemiBold", textAlign="right"), T(meta, 18, th["soft"], textAlign="right") if meta else None],
           gap=0, crossAlign="max")
    gutter = H("gutter", [gn, token], gap=14, w=300, mainAlign="max", crossAlign="min", pad=[4, 0, 0, 0])
    return H("row " + key, [gutter, V("body", body, gap=8, sizingH="fill")], gap=36, crossAlign="min", sizingH="fill")


def e_words(th, text, italic=False):
    return T(text, 29, th["ink"], ALG, "Italic" if italic else "Regular", lh=44, wrap=True)


def e_say(th, who, words, attempt=None, passes=False, private=False, you=False, order=None, key=None):
    body = []
    if private:
        body.append(V("private words", [H("ph", [IMG(th["private"], 22), CAPS("Only you hear this", 15, th["soft"])], gap=8), e_words(th, words)],
                      gap=2, pad=[8, 16, 10, 16], cornerRadius=10, stroke=th["soft"], strokeWeight=2, dashes=[10, 8], sizingH="fill"))
    else:
        body.append(e_words(th, words))
    if attempt:
        body.append(attempt_strip(th, attempt, serif=True, size=27, lh=40))
    if passes:
        body.append(pass_chip(th))
    meta = " · ".join([m for m in ("you" if you else None, order) if m])
    return e_row(th, key or who, NAMES[who], th["names"][who], tok(th, who, 44), body, meta=meta or None)


def e_question(th):
    body = [T("“" + C.Q_ASK + "”", 27, th["ink"], ALG, lh=40, wrap=True),
            H("ans", [IMG(th["answer"], 24), T(C.Q_ANS, 27, th["ink"], ALG, "Italic", lh=40, wrap=True)], gap=10, crossAlign="min", sizingH="fill", pad=[0, 0, 0, 0])]
    inner = V("question", body, gap=2, pad=[8, 16, 10, 16], cornerRadius=10, fill=th["qfill"], stroke=th["q"], strokeWeight=2, sizingH="fill")
    return e_row(th, "question", "Ilse asks the GM", th["q"], IMG(th["question"], 44, name="token"), [inner], meta="a question, not her say")


def rows_beat3_e(th):
    return [e_row(th, "gm 3", NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [e_words(th, C.NARR3)]),
            e_row(th, "npc", NAMES["npc"], th["names"]["npc"], tok(th, "npc", 44), [e_words(th, C.FERRY)], meta="played by the GM"),
            e_say(th, "maren", C.MAREN3, passes=True, order="said first"),
            e_say(th, "garrow", C.GARROW3, attempt=C.GARROW3_ATT, private=True, order="said second"),
            e_question(th),
            e_say(th, "ilse", C.ILSE3, attempt=C.ILSE3_ATT, you=True, order="said third")]


def board_e(state, x, y, th=PAPER, name=None, switch=None):
    sx, sw = 846, 1380
    rows = rows_beat3_e(th)
    if state == "still":
        rows += [unread(th), check_block(th), beat_sep(th, 4),
                 e_row(th, "gm 4", NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [e_words(th, C.NARR4)]),
                 e_say(th, "maren", C.MAREN4, attempt=C.MAREN4_ATT, order="said first", key="maren 4")]
        comp, beat, note = composer(th), 4, "Two says still to come"
    else:
        comp, beat, note = composer_waiting(th), 3, "Everyone has had their say"
    stream = at(V("stream", rows, w=sw, h=1160, gap=20, mainAlign="max", clip=True), sx, 128)
    name = name or ("E — The paper table" if state == "still" else "E before the roll")
    return F(name, [stream, fade(th, sx, 128, sw), rail(th, beat, rail_seats(th, state), note, switch=switch), dock(sx, 1300, sw, 392, comp)],
             x=x, y=y, w=3072, h=1728, fill=th["bg"], clip=True)


# ---------------------------------------------------------------- F: beats across the table

LANE, LGAP = 693, 36


def f_say(th, who, words, attempt=None, passes=False, private=False, order=None):
    head = H("head", [tok(th, who, 28), T(order, 18, th["names"][who], ATK, "Bold") if order else None,
                      private_tag(th) if private else None], gap=10)
    body = [head, T(words, 25, th["ink"], lh=37, wrap=True)]
    if attempt:
        body.append(attempt_strip(th, attempt))
    if passes:
        body.append(pass_chip(th))
    props = dict(fill=th["card"], cornerRadius=14)
    if private:
        props.update(stroke=th["soft"], strokeWeight=2, dashes=[10, 8])
    return V("say " + who, body, gap=8, pad=[12, 20, 16, 20], sizingH="fill", **props)


def lane(key, children):
    return V("lane " + key, children, w=LANE, gap=12)


def f_gm_cell(th, text, npc=None, key="gm"):
    kids = [V("narration", [T(text, 28, th["ink"], ALG, lh=41, wrap=True)], pad=[4, 8, 4, 4], sizingH="fill")]
    if npc:
        kids.append(V("npc", [H("head", [tok(th, "npc", 36), T(NAMES["npc"], 23, th["names"]["npc"], KREON, "SemiBold")], gap=10),
                              T(npc, 25, th["ink"], lh=37, wrap=True)], gap=6, pad=[12, 18, 14, 18], cornerRadius=14,
                      stroke=th["line"], strokeWeight=2, sizingH="fill"))
    return lane(key, kids)


def f_waiting(th, text):
    return H("waiting", [IMG(th["waiting"], 30), T(text, 21, th["soft"])], gap=12, pad=[18, 20, 18, 20], cornerRadius=14,
             stroke=th["line"], strokeWeight=2, dashes=[10, 8], sizingH="fill")


def f_composer(th):
    return V("composer", [
        H("head", [T("Your say", 26, th["ink"], KREON, "SemiBold"), SPACER(), seg(th, ["Aloud", "Privately to…"])], gap=12, sizingH="fill"),
        field(th, "Words · optional", C.DRAFT_W),
        H("kind", [seg(th, ["Attempt", "Pass"]), T("One say each beat. Nothing times out.", 18, th["soft"])], gap=14, sizingH="fill"),
        field(th, "What Ilse attempts", C.DRAFT_A),
        H("foot", [ask_button(th), SPACER(), send_button(th)], gap=12, sizingH="fill")],
        gap=10, pad=[14, 20, 16, 20], fill=th["card"], stroke=th["open"], strokeWeight=2, cornerRadius=16, sizingH="fill")


def f_lane_heads(th, state):
    w = LANE
    if state == "still":
        heads = [seat(th, "gm", "gm", "has spoken", w=w), seat(th, "ilse", "open", "your say is open", you=True, w=w),
                 seat(th, "garrow", "waiting", "still to have his say", w=w), seat(th, "maren", "said", "has had her say", w=w)]
    else:
        heads = [seat(th, "gm", "open", "resolving the attempts", w=w), seat(th, "ilse", "said", "has had her say", you=True, w=w),
                 seat(th, "garrow", "said", "has had his say", w=w), seat(th, "maren", "said", "has had her say", w=w)]
    return at(H("lane heads", heads, gap=LGAP), 96, 104)


def f_check_band(th):
    rec = tray_record(w=1420, radius=(0, 0, 0, 0))
    rec["props"].update(fill="none", stroke="none", strokeWeight=0)
    out = outcome(th, radius=(0, 0, 0, 0), size=29, lh=42, pad=[18, 90, 20, 26])
    out["props"].update(fill="#0F2928", stroke="none", strokeWeight=0)
    return H("check band", [rec, out], gap=0, crossAlign="center", fill=TRAY["fill"], stroke=TRAY["stroke"], strokeWeight=2,
             cornerRadius=18, clip=True, sizingH="fill")


def board_f(state, x, y):
    th = DARK
    beat3 = V("beat 3", [
        beat_sep(th, 3),
        H("cells 3", [f_gm_cell(th, C.NARR3, npc=C.FERRY, key="gm 3"),
                      lane("ilse 3", [question(th), f_say(th, "ilse", C.ILSE3, attempt=C.ILSE3_ATT, order="Said third")]),
                      lane("garrow 3", [f_say(th, "garrow", C.GARROW3, attempt=C.GARROW3_ATT, private=True, order="Said second")]),
                      lane("maren 3", [f_say(th, "maren", C.MAREN3, passes=True, order="Said first")])], gap=LGAP, crossAlign="min"),
    ] + ([unread(th), f_check_band(th)] if state == "still" else []), gap=14, sizingH="fill")
    beat2 = V("beat 2", [
        beat_sep(th, 2),
        H("cells 2", [f_gm_cell(th, C.NARR2, key="gm 2"),
                      lane("ilse 2", [f_say(th, "ilse", C.ILSE2, attempt=C.ILSE2_ATT, order="Said first")]),
                      lane("garrow 2", [f_say(th, "garrow", C.GARROW2, passes=True, order="Said third")]),
                      lane("maren 2", [f_say(th, "maren", C.MAREN2, attempt=C.MAREN2_ATT, order="Said second")])], gap=LGAP, crossAlign="min"),
    ], gap=14, sizingH="fill")
    sections = [beat2, beat3]
    if state == "still":
        sections.append(V("beat 4", [
            beat_sep(th, 4),
            H("cells 4", [f_gm_cell(th, C.NARR4, key="gm 4"),
                          lane("ilse 4", [f_composer(th)]),
                          lane("garrow 4", [f_waiting(th, "Garrow has not had his say yet")]),
                          lane("maren 4", [f_say(th, "maren", C.MAREN4, attempt=C.MAREN4_ATT, order="Said first")])], gap=LGAP, crossAlign="min"),
        ], gap=14, sizingH="fill"))
    table = at(V("table", sections, w=2880, h=1524, gap=16, clip=True), 96, 192)
    beat, note = (4, "Two says still to come") if state == "still" else (3, "Everyone has had their say")
    top = at(H("rail", [H("rail left", [T(C.SCENE, 30, th["ink"], KREON, "SemiBold"), chip(th, "Beat %d" % beat)], gap=18),
                        SPACER(), H("npc here", [tok(th, "npc", 36), T("The ferryman is here, played by the GM", 20, th["soft"])], gap=12),
                        SPACER(w=24), T(note, 20, th["soft"]), SPACER(w=24), text_size(th)], w=3072, h=88, gap=16, pad=[0, 96, 0, 96], fill=th["rail"]), 0, 0)
    name = "F — Beats across the table" if state == "still" else "F before the roll"
    return F(name, [top, f_lane_heads(th, state), table], x=x, y=y, w=3072, h=1728, fill=th["bg"], clip=True)


BUILDERS = {"D": board_d, "E": board_e, "F": board_f}
