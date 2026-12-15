"""Three further states of G, the script table: asking the GM, the GM's clarification, and the tray waiting."""
from dsl import *
from boards import *
import content as C


def outline_button(th, text, col=None):
    col = col or th["soft"]
    return H("btn " + text, [T(text, 20, col, ATK, "Bold")], pad=[8, 16, 8, 16], cornerRadius=12, stroke=col, strokeWeight=2)


def solid_button(th, text):
    return H("send", [T(text, 22, th["btnink"], ATK, "Bold")], pad=[12, 26, 12, 26], cornerRadius=12, fill=th["btn"])


def gm_row(th, text, key):
    return e_row(th, key, NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [e_words(th, text)])


def e_question_private(th):
    body = [H("ph", [IMG(th["private"], 22), CAPS("Only you and the GM see this", 15, th["soft"])], gap=8),
            T("“" + C.Q_PRIV_ASK + "”", 27, th["ink"], ALG, lh=40, wrap=True),
            H("ans", [IMG(th["answer"], 24), T(C.Q_PRIV_ANS, 27, th["ink"], ALG, "Italic", lh=40, wrap=True)], gap=10, crossAlign="min", sizingH="fill")]
    inner = V("question", body, gap=2, pad=[8, 16, 10, 16], cornerRadius=10, fill=th["qfill"], stroke=th["q"], strokeWeight=2,
              dashes=[10, 8], sizingH="fill")
    return e_row(th, "question private", "Ilse asks the GM", th["q"], IMG(th["question"], 44, name="token"), [inner],
                 meta="you · for the GM alone")


def e_clarification(th):
    inner = V("clarification", [T("“" + C.CLAR_ASK + "”", 27, th["ink"], ALG, lh=40, wrap=True)], pad=[8, 16, 10, 16], cornerRadius=10,
              fill=th["qfill"], stroke=th["q"], strokeWeight=2, sizingH="fill")
    return e_row(th, "clarification", NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [inner], meta="asks Ilse about her attempt")


def composer_question(th):
    return V("composer", [
        H("head", [IMG(th["question"], 40, name="token"), T("Ask the GM", 27, th["ink"], KREON, "SemiBold"),
                   T("Ilse Varrow · beat 4", 20, th["soft"]), SPACER(), seg(th, ["Everyone here", "The GM alone"], active=1)], gap=14, sizingH="fill"),
        field(th, "Your question · only you and the GM will see it", C.Q_DRAFT),
        H("foot", [outline_button(th, "Back to your say"), T("A question does not use your say.", 18, th["soft"]), SPACER(),
                   T("1 of 3 asked this beat", 18, th["soft"]), solid_button(th, "Ask the GM")], gap=16, sizingH="fill")],
        gap=14, pad=[18, 22, 18, 22], fill=th["card"], stroke=th["q"], strokeWeight=2, cornerRadius=18, sizingH="fill")


def composer_clarification(th):
    return V("composer", [
        H("head", [tok(th, "ilse", 40), T("The GM asks about your attempt", 27, th["ink"], KREON, "SemiBold"),
                   T("Ilse Varrow · beat 3", 20, th["soft"])], gap=14, sizingH="fill"),
        field(th, "Your answer", C.CLAR_ANS),
        H("foot", [outline_button(th, "Withdraw the attempt"), T("Your answer makes the attempt exact. It adds no second attempt.", 18, th["soft"]),
                   SPACER(), T("Asked once. Nothing times out.", 18, th["soft"]), solid_button(th, "Answer")], gap=16, sizingH="fill")],
        gap=14, pad=[18, 22, 18, 22], fill=th["card"], stroke=th["open"], strokeWeight=2, cornerRadius=18, sizingH="fill")


def composer_roll_wait(th):
    return V("composer", [
        H("head", [tok(th, "ilse", 40), T("You have had your say", 27, th["ink"], KREON, "SemiBold"), T("Ilse Varrow · beat 3", 20, th["soft"])], gap=14),
        T("The GM has called a check for your attempt. It waits for you.", 22, th["soft"]),
        H("queue", [queue_item(th, 1, "Garrow tests the guide rope", False), queue_item(th, 2, "Ilse reads the ferryman", True)], gap=14)],
        gap=14, pad=[18, 22, 20, 22], fill=th["card"], stroke=th["line"], strokeWeight=2, cornerRadius=18, sizingH="fill")


def die_at_rest(file, x, y, size=170):
    return [at(IMG("dice/die-shadow.png", size, face=0.45, name="shadow " + file[9:14], opacity=0.3), x + 10, y + 16),
            at(IMG(file, size, face=0.45, name="die " + file[9:14]), x, y)]


def tray_waiting(x, y, w=1800, h=500, side_w=520):
    who = H("who", [IMG("b-token-ilse.png", 48, name="token"), T("Ilse Varrow", 30, "#E8A33D", KREON, "SemiBold")], gap=14)
    stakes = V("stakes", [who, CAPS("Check · called by the GM", 19, TRAY["label"]),
                          T(C.CHECK_T, 50, TRAY["ink"], KREON, "SemiBold", lh=56, wrap=True),
                          T(C.CHECK_S, 27, TRAY["text"], lh=36, wrap=True),
                          T(C.CHECK_RISK, 27, TRAY["ink"], lh=36, wrap=True)], gap=8, sizingH="fill")
    captions = V("captions", [T("Nothing is rolled until you choose.", 19, TRAY["text"]),
                              T("If you withdraw, your words stand and the attempt is not made.", 19, TRAY["label"], lh=26, wrap=True)],
                 gap=4, sizingH="fill")
    left = V("side", [stakes, captions], w=side_w, mainAlign="spaceBetween", sizingV="fill")
    fw = w - side_w - 28 * 3
    roll = H("roll", [T("Roll the dice", 34, TRAY["deep"], KREON, "SemiBold")], pad=[14, 44, 16, 44], cornerRadius=16, fill=TRAY["ink"])
    back = H("withdraw", [T("Withdraw", 24, TRAY["label"], ATK, "Bold")], pad=[16, 30, 16, 30], cornerRadius=16, stroke=TRAY["label"], strokeWeight=2)
    buttons = at(H("choice", [roll, back], gap=28, w=fw, mainAlign="center"), 0, 318)
    need = at(CAPS("Needs 8 or more", 21, TRAY["label"], name="need"), 0.75 * fw - 112, 30)
    felt = F("felt", [need, *die_at_rest("dice/die-a-06.png", 0.31 * fw, 44, 150), *die_at_rest("dice/die-b-09.png", 0.51 * fw, 72, 150), buttons],
             fill=TRAY["deep"], cornerRadius=20, stroke=TRAY["stroke"], strokeWeight=2, sizingH="fill", sizingV="fill")
    return H("waiting tray", [left, felt], x=x, y=y, w=w, h=h, gap=28, pad=28, crossAlign="min",
             fill=TRAY["fill"], stroke="#2C6B65", strokeWeight=3, cornerRadius=26, clip=True)


def seats(th, gm, ilse, garrow=("said", "has had his say"), maren=("said", "has had her say")):
    return [seat(th, "gm", *gm), seat(th, "ilse", *ilse, you=True), seat(th, "garrow", *garrow), seat(th, "maren", *maren),
            seat(th, "npc", "npc", "here, played by the GM")]


def board_state(kind, x, y, th, name, switch):
    sx, sw = 846, 1380
    rows = rows_beat3_e(th)
    extra, stream_h = [], 1275
    if kind == "asking":
        rows += [check_block(th), beat_sep(th, 4), gm_row(th, C.NARR4, "gm 4"),
                 e_say(th, "maren", C.MAREN4, attempt=C.MAREN4_ATT, order="said first", key="maren 4"), e_question_private(th)]
        comp, beat, note = composer_question(th), 4, "Two says still to come"
        who = seats(th, ("gm", "has spoken"), ("open", "your say is open"), garrow=("waiting", "still to have his say"))
    elif kind == "clarification":
        rows += [e_clarification(th)]
        comp, beat, note = composer_clarification(th), 3, "The GM is resolving beat 3"
        who = seats(th, ("gm", "asks about an attempt"), ("open", "the GM asks you"))
    else:
        stream_h = 1160 - 304 - 16
        extra = [tray_waiting(1536 - 900, 128 + 1160 - 304)]
        comp, beat, note = composer_roll_wait(th), 3, "The check waits for Ilse"
        who = seats(th, ("gm", "has called a check"), ("open", "roll, or withdraw"))
    stream = at(V("stream", rows, w=sw, h=stream_h, gap=20, mainAlign="max", clip=True), sx, 128)
    return F(name, [stream, fade(th, sx, 128, sw), rail(th, beat, who, note, switch=switch), *extra, dock(sx, 1300, sw, 392, comp)],
             x=x, y=y, w=3072, h=1728, fill=th["bg"], clip=True)
