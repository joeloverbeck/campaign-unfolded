"""What Ilse's journal holds at the moment every board shows. All of it is original to the study."""
# (speaker, label, private, text, own words): a speaker of None is the player's own note.
ENTRIES = [
    ("gm", "The GM · beat 1", False, "The toll bridge went in the spring flood. The raft at Hollin’s Reach is the only crossing left.", None),
    (None, "Your note · beat 1", False, None, "The reeve wants his letter across by morning. He would not say what is in it."),
    ("garrow", "Garrow Teague · beat 1", False, "“Somebody paid to have that bridge left down.”", "Who? The reeve never said."),
    ("maren", "Maren Esk · beat 1", False, "“We cross tonight, or we don’t get paid.”", None),
    ("gm", "The GM · beat 2", False, "A raft is moored there, and beside it a man in an oilskin sits on an upturned pail.", None),
    ("npc", "The ferryman · beat 2", False, "“I take who I’m paid to take.”", None),
    ("maren", "Maren Esk · beat 2", False, "“He’s alone. No boy, no dog.”", None),
    ("npc", "The ferryman · beat 3", False, "“One at a time, and silver first. She won’t carry three in this water.”",
     "Why not three? The water, or the rope?"),
    ("garrow", "Garrow Teague · beat 3", True, "“I watched him put a knife to that rope at dusk, out at the far post.”", None),
    (None, "Your note · beat 3", False, None, "Garrow told only me. Maren should hear it before anyone steps on that raft."),
    ("gm", "The GM · beat 3", False, "He is lying, and he has seen you notice.", None),
]
SELECTED = "From upriver, a horn: one long note, then nothing."
REST_1 = " The ferryman’s hand drifts to the"
REST_2 = "mooring pin. What do you do?"
EDITING = "Garrow told only me. Maren should hear it before anyone steps on that raft. Tell her at the"
EDITING_LAST = "mooring post."
KEPT = ("gm", "The GM · beat 4", False, SELECTED, None)  # the entry that keeping the selected words makes
