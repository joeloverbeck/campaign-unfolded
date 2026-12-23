"""Three further states of the accepted window, for a table where each player gets only their character's perspective:
the party together, the party apart, and one character alone.

They stand on the script table (round 1's G) and the notebook and the sitting (round 2's F), whose pieces they use.
All of the text is original to these studies, and goes on from the moment those rounds show."""
import sys
from pathlib import Path

BUILD = Path(__file__).resolve().parent
sys.path.insert(1, str(BUILD.parents[1] / "02-journal" / "build"))
from journal import *          # noqa: E402,F403
import states                  # noqa: E402

OUT = str(BUILD.parent)  # not the second round's, which the import brings
SX, SW, TOP = 846, 1380, 128


def new_mark(th, name, size):
    return IMG("../../03-perspective/elements/%s-%s.png" % (name, th["ink_name"]), size, name="mark " + name)


# ---------------------------------------------------------------- the rail: where you are, and who is with you

def elsewhere(th, who):
    """A companion your character does not see: no say, no edge, no ground, and nothing about where."""
    token = tok(th, who, 48)
    token["props"]["opacity"] = 0.4
    return H("seat " + who, [token, V("who", [T(NAMES[who], 23, th["soft"], KREON, "SemiBold"), T("elsewhere", 18, th["soft"], ATK, "Regular")], gap=2)],
             gap=14, pad=[12, 18, 12, 14])


def place_rail(th, beat, place, cards):
    left = H("rail left", [V("where", [T(C.SCENE, 30, th["ink"], KREON, "SemiBold"), T(place, 21, th["open"], ATK, "Bold")], gap=0),
                           chip(th, "Beat %d" % beat)], gap=18, w=700)
    return at(H("rail", [left, SPACER(), *cards, SPACER(), F("rail right", [], w=700, h=10)],
                w=3072, h=112, gap=14, pad=[0, 36, 0, 36], fill=th["rail"]), 0, 0)


# ---------------------------------------------------------------- the stream's new entries

def place_sep(th, beat, place):
    """A beat opens where your character is."""
    return H("beat sep %d" % beat, [RECT("l", 10, 2, th["line"], sizingH="fill"), CAPS("Beat %d" % beat, 17, th["soft"]),
                                    T(place, 20, th["open"], ATK, "Bold"), RECT("r", 10, 2, th["line"], sizingH="fill")],
             gap=14, pad=[6, 0, 6, 0], sizingH="fill")


def broken(th, tag, body, icon=None, name="private"):
    """What reaches you and not the others beside you: the broken outline of a whisper to you."""
    return V(name, [H("ph", [icon or IMG(th["private"], 22), CAPS(tag, 15, th["soft"])], gap=8), *body],
             gap=2, pad=[8, 16, 10, 16], cornerRadius=10, stroke=th["soft"], strokeWeight=2, dashes=[10, 8], sizingH="fill")


def on_line(icon, down=6):
    """A mark beside words, let down to the middle of their first line."""
    return V("on line", [icon], pad=[down, 0, 0, 0])


def narrates(th, key, text):
    return e_row(th, key, NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [e_words(th, text)], meta="narrates")


def noticed(th, key, text):
    """A detail that your character alone makes out."""
    return e_row(th, key, NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [broken(th, "Only you notice this", [e_words(th, text)], name="noticed")],
                 meta="narrates, to you")


def heard(th, who, where, words):
    """Words from another place, which your character made out."""
    token = tok(th, who, 44)
    token["props"]["opacity"] = 0.55
    line = H("heard", [on_line(new_mark(th, "heard", 34)), e_words(th, words)], gap=12, crossAlign="min", sizingH="fill")
    return e_row(th, "heard " + who, NAMES[who], th["names"][who], token, [line], meta="heard from " + where)


def sound(th, key, where, text):
    """A sound from another place, without words to make out."""
    line = H("heard", [on_line(new_mark(th, "heard", 34)), e_words(th, text)], gap=12, crossAlign="min", sizingH="fill")
    return e_row(th, key, NAMES["gm"], th["names"]["gm"], tok(th, "gm", 44), [line], meta="you hear, from " + where)


def whisper(th, who, to, attempt):
    """A say beside you whose words are for another, with what you can see of its attempt."""
    line = H("whispered", [new_mark(th, "whisper", 34), T("They whisper together. You can’t make out the words.", 25, th["soft"], ALG, "Italic", lh=36, wrap=True)],
             gap=12, sizingH="fill")
    return e_row(th, "whisper " + who, NAMES[who], th["names"][who], tok(th, who, 44), [line, attempt_strip(th, attempt, serif=True, size=27, lh=40)],
                 meta="whispers to " + NAMES[to].split()[0])


def says(th, who, key, words=None, attempt=None, hidden=None, passes=False):
    """A say. `hidden` is the part of your own attempt that the GM alone is told."""
    you = who == "ilse"
    body = [e_words(th, words)] if words else []
    if attempt:
        body.append(attempt_strip(th, attempt, serif=True, size=27, lh=40))
    if hidden:
        body.append(broken(th, "Only the GM is told", [T(hidden, 27, th["ink"], ALG, "Italic", lh=40, wrap=True)], name="hidden part"))
    if passes:
        body.append(H("pass", [IMG(th["passimg"], 24), T("Passes. Only the GM is told.", 20, th["soft"])], gap=10))
    return e_row(th, key, NAMES[who], th["names"][who], tok(th, who, 44), body, meta="you" if you else None)


def asks(th, key, ask, answer):
    return e_row(th, key, "Ilse asks the GM", th["q"], IMG(th["question"], 44, name="token"), [
        V("question", [H("ph", [IMG(th["private"], 22), CAPS("Between you and the GM", 15, th["soft"])], gap=8),
                       T("“" + ask + "”", 27, th["ink"], ALG, lh=40, wrap=True),
                       H("ans", [IMG(th["answer"], 24), T(answer, 27, th["ink"], ALG, "Italic", lh=40, wrap=True)], gap=10, crossAlign="min", sizingH="fill")],
          gap=2, pad=[8, 16, 10, 16], cornerRadius=10, fill=th["qfill"], stroke=th["q"], strokeWeight=2, dashes=[10, 8], sizingH="fill")],
        meta="a question, not her say")


def quiet(th):
    return H("quiet", [F("g", [], w=336, h=1), T("Nothing changes where you are.", 24, th["soft"], ALG, "Italic")], gap=0, sizingH="fill")


def own_roll(th):
    """Your own check. Nobody else at the table is shown it."""
    block = check_block(th)
    lines = block["children"][0]["children"][-1]["children"]
    lines[1]["characters"] = "Only you and the\nGM see this roll"
    return block


# ---------------------------------------------------------------- the composer

def playing(th, beat):
    return T("Ilse Varrow · beat %d" % beat, 20, th["soft"])


def composer_two_parts(th, beat, words, seen, hidden, onlooker, heard_by):
    """An attempt needs one of its two parts, and either will do."""
    fields = H("parts", [field(th, "What %s sees you do" % onlooker, seen), field(th, "Only the GM is told", hidden)], gap=14, crossAlign="min", sizingH="fill")
    fields["children"][1]["props"].update(stroke=th["soft"], dashes=[10, 8])
    return V("composer", [
        H("head", [tok(th, "ilse", 40), T("Your say", 27, th["ink"], KREON, "SemiBold"), playing(th, beat),
                   T(heard_by, 20, th["soft"]), SPACER(), seg(th, ["Aloud", "Whisper to…"])], gap=14, sizingH="fill"),
        field(th, "Words · optional", words),
        H("attempt row", [seg(th, ["Attempt", "Pass"]), fields], gap=14, crossAlign="min", sizingH="fill"),
        H("foot", [ask_button(th), T("A question does not use your say.", 18, th["soft"]), SPACER(),
                   T("One say each beat. Nothing times out.", 18, th["soft"]), send_button(th)], gap=16, sizingH="fill")],
        gap=12, pad=[14, 22, 14, 22], fill=th["card"], stroke=th["open"], strokeWeight=2, cornerRadius=18, sizingH="fill")


def composer_ask(th, beat, draft):
    return V("composer", [
        H("head", [IMG(th["question"], 40, name="token"), T("Ask the GM", 27, th["ink"], KREON, "SemiBold"), playing(th, beat)], gap=14, sizingH="fill"),
        field(th, "Your question · only you and the GM will see it", draft),
        H("foot", [states.outline_button(th, "Back to your say"), T("A question does not use your say.", 18, th["soft"]), SPACER(),
                   T("1 of 3 asked this beat", 18, th["soft"]), states.solid_button(th, "Ask the GM")], gap=16, sizingH="fill")],
        gap=14, pad=[18, 22, 18, 22], fill=th["card"], stroke=th["q"], strokeWeight=2, cornerRadius=18, sizingH="fill")


def composer_wait(th, beat):
    return V("composer", [
        H("head", [tok(th, "ilse", 40), T("You have had your say", 27, th["ink"], KREON, "SemiBold"), playing(th, beat)], gap=14),
        H("wait", [IMG(th["waiting"], 26), T("Waiting for the others.", 24, th["ink"], ATK, "Bold"),
                   T("One say each beat: your next is in beat %d." % (beat + 1), 20, th["soft"])], gap=12)],
        gap=14, pad=[20, 22, 22, 22], fill=th["card"], stroke=th["line"], strokeWeight=2, cornerRadius=18, sizingH="fill")


# ---------------------------------------------------------------- the three boards

TO_FERRYMAN = "Walk up to the ferryman, hands open."
FOR_THE_COIL = "Get close enough to pull that coil from under his oilskin."
TO_THE_HORN = "Leaves the landing and goes up the bank, toward the horn."


def you_card(th, kind, text):
    return seat_card(th, "ilse", kind, text, you=True)


def together(th):
    """Beat 4, the whole party at the landing."""
    rows = [e_say(th, "garrow", C.GARROW3, attempt=C.GARROW3_ATT, private=True, key="garrow 3"),
            says(th, "ilse", "ilse 3", C.ILSE3, attempt=C.ILSE3_ATT), own_roll(th), place_sep(th, 4, "At the landing"),
            narrates(th, "gm 4", C.NARR4), whisper(th, "garrow", "maren", TO_THE_HORN),
            says(th, "maren", "maren 4", C.MAREN4, attempt=C.MAREN4_ATT),
            asks(th, "asks 4", C.Q_PRIV_ASK, C.Q_PRIV_ANS)]
    cards = [seat_card(th, "gm", "gm", "opened beat 4"), you_card(th, "open", "say owed"),
             seat_card(th, "garrow", "said", "has had their say"), seat_card(th, "maren", "said", "has had their say")]
    return 4, "At the landing", cards, rows, composer_ask(th, 4, "Can I tell what Garrow is so careful to hide from me?")


def apart(th):
    """Beat 6: Garrow has gone up the bank, and Ilse and Maren are at the landing."""
    rows = [whisper(th, "garrow", "maren", TO_THE_HORN), says(th, "maren", "maren 4", C.MAREN4, attempt=C.MAREN4_ATT), place_sep(th, 5, "At the landing"),
            narrates(th, "gm 5", "Garrow goes up the bank toward the horn. Ten paces, and the rain has him."),
            says(th, "maren", "maren 5", "“He should have taken the lantern.”"),
            says(th, "ilse", "ilse 5", "“Let him listen first.”", attempt="Crouches at the mooring post and turns the rope’s end to the light.",
                 hidden="Keeps a hand on the silver. The ferryman is standing too close to it."),
            place_sep(th, 6, "At the landing"),
            narrates(th, "gm 6", "The rope is cut halfway through, clean, from below. The ferryman sees you holding it, and takes one step back along the planks."),
            noticed(th, "noticed 6", "His oilskin has fallen open. There is a coil of new rope under it, dry."),
            heard(th, "garrow", "up the bank", "“Riders! Two, with a lamp!”"),
            says(th, "maren", "maren 6", "“You heard him.”", attempt="Turns the lantern down and steps off the planks into the reeds.")]
    cards = [seat_card(th, "gm", "gm", "opened beat 6"), you_card(th, "open", "say owed"), elsewhere(th, "garrow"),
             seat_card(th, "maren", "said", "has had their say")]
    comp = composer_two_parts(th, 6, "Who are you waiting for, ferryman?", TO_FERRYMAN, FOR_THE_COIL, "Maren", "heard by Maren Esk and the GM")
    return 6, "At the landing", cards, rows, comp


def alone(th):
    """Beat 9: Ilse is out on the river, and both companions are ashore."""
    rows = [says(th, "ilse", "ilse 6", "“Who are you waiting for, ferryman?”", attempt=TO_FERRYMAN, hidden=FOR_THE_COIL),
            place_sep(th, 7, "At the landing"),
            narrates(th, "gm 7", "Up close he smells of lamp oil. The coil comes away in your hand, and he lets it go. Behind you the reeds have closed over Maren "
                                 "and the light."),
            says(th, "ilse", "ilse 7", "“Take me over. Now, and only me.”", attempt="Steps onto the raft and holds the silver where he can see it."),
            place_sep(th, 8, "On the raft"),
            narrates(th, "gm 8", "He takes it, and he pushes off. The landing slides away behind you and the rain closes over it. "
                                 "There is the dark, the water, and the ferryman breathing through his mouth."),
            sound(th, "sound 8", "the landing", "A horse, hard on the planks. Then somebody laughs. It is a man, too far off to know."),
            says(th, "ilse", "ilse 8", "“You cut your own rope. Why?”", attempt="Sits down between him and the pole."),
            narrates(th, "gm 8 follows", "He lets you sit. He looks at the rope, and not at you."),
            e_row(th, "npc 8", NAMES["npc"], th["names"]["npc"], tok(th, "npc", 44), [e_words(th, "“Because I was told what comes over behind you.”")],
                  meta="voiced by the GM"),
            place_sep(th, 9, "On the raft"), quiet(th),
            says(th, "ilse", "ilse 9", "“Told by whom?”", passes=True)]
    cards = [seat_card(th, "gm", "gm", "opened beat 9"), you_card(th, "said", "has had their say"), elsewhere(th, "garrow"), elsewhere(th, "maren")]
    return 9, "On the raft", cards, rows, composer_wait(th, 9)


STATES = [("together", "the party together", together, 392), ("apart", "the party apart", apart, 408), ("alone", "Ilse alone", alone, 170)]


def board_state(made, title, dock_h, th, sw, x, y):
    beat, place, cards, rows, comp = made(th)
    es, held = shown("still")
    sh = 1728 - TOP - dock_h - 48
    panel = at(sitting_panel(th, sw, 718, [act(th, "leave", "Leave for now", LEAVE), act(th, "end", "End the scene", END)]), 2290, TOP + 8)
    kids = [at(V("stream", rows, w=SW, h=sh, gap=20, mainAlign="max", clip=True), SX, TOP), fade(th, SX, TOP, SW), place_rail(th, beat, place, cards),
            a_panel(th, 64, TOP + 8, 718, 1728 - TOP - 44, es, None, False), panel, dock(SX, 1728 - 36 - dock_h, SW, dock_h, comp)]
    return board("Perspective — %s, %s" % (title, th["ink_name"]), th, BIG, kids, x, y)
