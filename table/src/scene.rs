//! The original scene the text table plays. It is invented for this repository and
//! uses no private or published game material.
//!
//! The scene's framing, each decision's question and the outcome of each choice are the
//! GM's preparation. A GM seat poses the decisions and narrates what follows in its own
//! words. While nobody holds the GM's seat, these authored words stand in for it.

/// The GM's seat.
pub const GM: &str = "gm";

/// How the table names the GM to the players.
pub const GM_NAME: &str = "the GM";

/// One player character's seat.
#[derive(Debug)]
pub struct Pc {
    pub id: &'static str,
    pub name: &'static str,
}

/// A decision put to one seat.
#[derive(Debug)]
pub struct Step {
    pub id: &'static str,
    pub seat: &'static str,
    pub question: &'static str,
    pub options: &'static [Outcome],
}

/// What a seat may choose, and what the table records when it does.
#[derive(Debug)]
pub struct Outcome {
    pub action: &'static str,
    pub consequence: &'static str,
    /// The step that opens next, or `None` when the choice ends the scene.
    pub next: Option<&'static str>,
}

#[derive(Debug)]
pub struct Scene {
    /// Recorded with a table, which refuses to open with another scene.
    pub id: &'static str,
    pub title: &'static str,
    pub framing: &'static str,
    pub pcs: &'static [Pc],
    pub first: &'static str,
    pub steps: &'static [Step],
}

/// The GM's seat, named as the table names it to the players.
pub static GM_SEAT: Pc = Pc {
    id: GM,
    name: GM_NAME,
};

impl Scene {
    pub fn pc(&self, id: &str) -> Option<&'static Pc> {
        self.pcs.iter().find(|pc| pc.id == id)
    }

    /// The seat `id`: a PC's, or the GM's.
    pub fn seat(&self, id: &str) -> Option<&'static Pc> {
        if id == GM {
            return Some(&GM_SEAT);
        }
        self.pc(id)
    }

    /// Every seat at the table: the GM's, then each PC's.
    pub fn seats(&self) -> impl Iterator<Item = &'static Pc> + use<> {
        let pcs = self.pcs;
        std::iter::once(&GM_SEAT).chain(pcs.iter())
    }

    pub fn step(&self, id: &str) -> Option<&'static Step> {
        self.steps.iter().find(|step| step.id == id)
    }
}

pub static ORIGINAL: Scene = Scene {
    id: "hollins-reach/1",
    title: "The Ford at Hollin's Reach",
    framing: "Rain has swollen the river at Hollin's Reach. A ferryman waits beside his raft \
              with a hooded lantern, and the far bank is dark. The village you were sent to \
              warn lies two hours beyond it, and the raft carries one passenger at a time.",
    pcs: &[
        Pc {
            id: "ilse",
            name: "Ilse Varrow",
        },
        Pc {
            id: "garrow",
            name: "Garrow Teague",
        },
    ],
    first: "ferry",
    steps: &[
        Step {
            id: "ferry",
            seat: "ilse",
            question: "The ferryman offers to take one passenger across tonight for a silver \
                       piece. What does Ilse do?",
            options: &[
                Outcome {
                    action: "Pay the ferryman and cross tonight.",
                    consequence: "Halfway across, the guide rope snaps. The raft swings into the \
                                  current with Ilse and the ferryman aboard, and the weir roars \
                                  somewhere downstream.",
                    next: Some("drift"),
                },
                Outcome {
                    action: "Refuse, and keep watch on the bank until the water falls.",
                    consequence: "Ilse settles beneath the alders to watch. Near midnight, \
                                  torches gather on the far bank and a horn sounds from the \
                                  direction of the village.",
                    next: Some("horn"),
                },
            ],
        },
        Step {
            id: "drift",
            seat: "ilse",
            question: "The raft is drifting toward the weir. What does Ilse do?",
            options: &[
                Outcome {
                    action: "Drive the pole into the riverbed and steer for the far bank.",
                    consequence: "The pole bites. The raft grounds on the far bank, soaked but \
                                  whole, and the ferryman scrambles ashore after Ilse.",
                    next: None,
                },
                Outcome {
                    action: "Lash herself to the raft and ride out the weir.",
                    consequence: "The raft strikes the weir's lip and lodges there, tilted but \
                                  holding. Ilse is wet through, and still on the river.",
                    next: None,
                },
            ],
        },
        Step {
            id: "horn",
            seat: "ilse",
            question: "The horn sounds again. What does Ilse do?",
            options: &[
                Outcome {
                    action: "Cross on the ferry now.",
                    consequence: "The ferryman grumbles but takes her silver. Ilse reaches the \
                                  far bank as the torches move off toward the village.",
                    next: None,
                },
                Outcome {
                    action: "Stay hidden and watch the torches.",
                    consequence: "The torches wait an hour, then turn back the way they came. \
                                  Whoever they were, they did not see Ilse.",
                    next: None,
                },
            ],
        },
    ],
};
