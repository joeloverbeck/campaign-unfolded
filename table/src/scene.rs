//! The original scene the text table plays. It is invented for this repository and
//! uses no private or published game material.
//!
//! The scene's framing, each decision's question and the outcome of each choice are the
//! GM's preparation. A GM seat poses the decisions and narrates what follows in its own
//! words. While nobody holds the GM's seat, these authored words stand in for it.

use serde::{Deserialize, Serialize};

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

/// A fact one seat knows when the scene begins, and nobody else: a PC's confidence, or
/// what the GM alone knows of the world. Another seat learns it only from what it is
/// told, as the words of whoever told it.
#[derive(Debug)]
pub struct Secret {
    /// The seat that knows it.
    pub holder: &'static str,
    pub fact: &'static str,
}

/// What is written about one PC beyond the scene: part of the owner's character dossier,
/// for that PC's seat alone.
#[derive(Debug)]
pub struct Dossier {
    /// The PC's seat.
    pub seat: &'static str,
    /// What its controller is given from the first decision on, as the dossier words it:
    /// the PC's quick guide, sheet, relationships and voice direction.
    pub briefing: Vec<String>,
    /// The speech samples the scene calls for. Each illustrates how the PC might speak in
    /// other circumstances; none is an event at this table.
    pub samples: Vec<String>,
    /// The whole dossier in parts, in order, for its seat to read when it asks.
    pub parts: Vec<Part>,
}

/// What a seat is given to read before it plays, apart from what happens at the table:
/// none of it is an event here, and none of it counts among the lines it has heard.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Briefing {
    /// The common history every seat is given.
    pub common: Vec<String>,
    /// A PC's own quick guide, sheet, relationships and voice direction, as its dossier
    /// words them.
    pub own: Vec<String>,
    /// The PC's speech samples: illustrations of how it might speak elsewhere.
    pub samples: Vec<String>,
}

/// What is written of what one PC senses beyond the ordinary, or short of it, for the GM's
/// seat alone to judge what that PC perceives.
#[derive(Debug)]
pub struct Senses {
    /// The PC's seat.
    pub seat: &'static str,
    pub text: &'static str,
}

/// One part of a dossier, under its title.
#[derive(Debug)]
pub struct Part {
    pub title: String,
    pub text: String,
    /// Whether it holds the PC's speech samples, which illustrate how the PC might speak
    /// elsewhere and never happened at this table.
    pub samples: bool,
}

impl Dossier {
    /// The titles of its parts, in order, each once.
    pub fn titles(&self) -> Vec<&str> {
        let mut titles: Vec<&str> = Vec::new();
        for part in &self.parts {
            if !titles.iter().any(|title| same_title(title, &part.title)) {
                titles.push(&part.title);
            }
        }
        titles
    }

    /// Every part under `title`, in order.
    pub fn read(&self, title: &str) -> Vec<&Part> {
        self.parts
            .iter()
            .filter(|part| same_title(&part.title, title))
            .collect()
    }
}

/// Whether two titles name the same part of a dossier, whatever their case or surrounding
/// space.
pub fn same_title(title: &str, named: &str) -> bool {
    title.trim().to_lowercase() == named.trim().to_lowercase()
}

#[derive(Debug)]
pub struct Scene {
    /// Recorded with a table, which refuses to open with another scene.
    pub id: &'static str,
    pub title: &'static str,
    pub framing: &'static str,
    pub pcs: &'static [Pc],
    /// How the scene moves: by prepared decisions, or in beats of free play.
    pub moves: Moves,
    pub secrets: &'static [Secret],
    /// The common history every seat is given, the GM's included.
    pub common: &'static [String],
    /// What is written about each PC, for its own seat.
    pub dossiers: &'static [Dossier],
}

/// How a scene moves. What every scene shares, its seats, framing, secrets and what is
/// written for each seat, is the [`Scene`]'s own.
#[derive(Debug)]
pub enum Moves {
    /// By decisions someone prepared: the GM poses each to its PC, who chooses one of its
    /// options, and the GM tells what follows.
    Prepared {
        /// The step that opens first.
        first: &'static str,
        steps: &'static [Step],
    },
    /// In beats of free play, with no decisions: the GM opens each beat, each PC has one say,
    /// wherever they are, and the GM resolves what they attempted. `preparation` is the GM's,
    /// for its seat alone, and so are the `senses` written for some of the PCs.
    Beats {
        preparation: &'static [&'static str],
        senses: &'static [Senses],
    },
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

    /// Whether the scene moves in beats of free play.
    pub fn free(&self) -> bool {
        matches!(self.moves, Moves::Beats { .. })
    }

    /// The step that opens first, in a prepared scene.
    pub fn first(&self) -> Option<&'static str> {
        match self.moves {
            Moves::Prepared { first, .. } => Some(first),
            Moves::Beats { .. } => None,
        }
    }

    /// The prepared scene's steps; a scene of free play has none.
    pub fn steps(&self) -> &'static [Step] {
        match self.moves {
            Moves::Prepared { steps, .. } => steps,
            Moves::Beats { .. } => &[],
        }
    }

    /// The GM's preparation for free play; a prepared scene's is in its steps.
    pub fn preparation(&self) -> &'static [&'static str] {
        match self.moves {
            Moves::Prepared { .. } => &[],
            Moves::Beats { preparation, .. } => preparation,
        }
    }

    /// What is written of the PCs' senses, for the GM of free play alone; a prepared scene
    /// has none.
    pub fn senses(&self) -> &'static [Senses] {
        match self.moves {
            Moves::Prepared { .. } => &[],
            Moves::Beats { senses, .. } => senses,
        }
    }

    /// What the GM of free play is told of each PC's senses, with its preparation: what is
    /// written, or that nothing is.
    pub fn told_of_senses(&self) -> Vec<String> {
        let senses = self.senses();
        if senses.is_empty() {
            return vec![
                "Nothing beyond the ordinary is written about what any PC senses.".to_owned(),
            ];
        }
        self.pcs
            .iter()
            .map(|pc| {
                let name = pc.name;
                match senses.iter().find(|senses| senses.seat == pc.id) {
                    Some(senses) => format!(
                        "What {name} senses beyond the ordinary, or short of it: {}",
                        senses.text
                    ),
                    None => {
                        format!("Nothing beyond the ordinary is written about what {name} senses.")
                    }
                }
            })
            .collect()
    }

    pub fn step(&self, id: &str) -> Option<&'static Step> {
        self.steps().iter().find(|step| step.id == id)
    }

    /// What is written about the PC seated at `id`, if anything is.
    pub fn dossier(&self, id: &str) -> Option<&'static Dossier> {
        let dossiers: &'static [Dossier] = self.dossiers;
        dossiers.iter().find(|dossier| dossier.seat == id)
    }

    /// What is written for the seat `id`: the common history, and a PC's briefing from its
    /// own dossier, never another's.
    pub fn briefing(&self, id: &str) -> Briefing {
        let dossier = self.dossier(id);
        Briefing {
            common: self.common.to_vec(),
            own: dossier.map_or_else(Vec::new, |dossier| dossier.briefing.clone()),
            samples: dossier.map_or_else(Vec::new, |dossier| dossier.samples.clone()),
        }
    }

    /// The facts the seat `id` alone knows when the scene begins.
    pub fn secrets_of<'a>(&self, id: &'a str) -> impl Iterator<Item = &'static str> + use<'a> {
        let secrets: &'static [Secret] = self.secrets;
        secrets
            .iter()
            .filter(move |secret| secret.holder == id)
            .map(|secret| secret.fact)
    }

    /// Everything the scene itself gives the seat `id` to read, word for word: what it
    /// tells every seat, the seat's own facts, the common history and the whole of its own
    /// dossier. In free play the framing is part of the GM's preparation, and a player is told
    /// of it only what the GM tells them.
    pub fn given(&self, id: &str) -> Vec<&'static str> {
        let mut given = vec![self.title];
        if id == GM || !self.free() {
            given.push(self.framing);
        }
        for step in self.steps() {
            given.push(step.question);
            for option in step.options {
                given.extend([option.action, option.consequence]);
            }
        }
        if id == GM {
            given.extend(self.preparation());
            given.extend(self.senses().iter().map(|senses| senses.text));
        }
        given.extend(self.secrets_of(id));
        let common: &'static [String] = self.common;
        given.extend(common.iter().map(String::as_str));
        if let Some(dossier) = self.dossier(id) {
            given.extend(dossier.parts.iter().map(|part| part.text.as_str()));
        }
        given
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
        Pc {
            id: "maren",
            name: "Maren Esk",
        },
    ],
    secrets: &[
        Secret {
            holder: "garrow",
            fact: "At dusk you saw the ferryman slip a knife into the guide rope where it \
                   meets the far post, and cut it half through. Nobody saw you watching.",
        },
        Secret {
            holder: GM,
            fact: "The ferryman is in the reeve's pay. The reeve wants nobody across tonight, \
                   while his men carry stolen grain along the far bank by torchlight.",
        },
    ],
    moves: Moves::Prepared {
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
    },
    common: &[],
    dossiers: &[],
};

/// The public scene of free play, invented for this repository, with the original scene's
/// three stand-in characters. Nothing in it is prepared as a decision: the GM opens each
/// beat from its preparation, and the PCs say what they attempt. It ends when the owner
/// stops it.
pub static FREE_PLAY: Scene = Scene {
    id: "sallow-mill/1",
    title: "The Night at Sallow Mill",
    framing: "Rain drums on the yard of Sallow Mill. The miller, Hobb Carrow, has not been \
              seen since noon. His door is barred from within, and a lamp burns in the loft \
              above the great wheel. Odile Fenn, a carter bound for the coast, waits under the \
              eaves with her mule, her cart sunk to the axle in the mud beside the millrace.",
    pcs: ORIGINAL.pcs,
    moves: Moves::Beats {
        preparation: &[
            "What Odile Fenn wants: her cart out of the mud and on the coast road before the \
             reeve's riders pass at dawn, for two of its barrels hold salt she paid no duty on. \
             She offers what she saw at noon to whoever helps her, and she will not say it \
             first.",
            "What Odile saw at noon: two men in grey cloaks took the miller up the outside \
             stair to the loft. They are still there, waiting for someone who owes them money.",
            "The ways into the loft: the stair inside the barred mill, or the great wheel, \
             whose top paddles reach the loft door. A brake lever in the yard holds the wheel \
             still against the millrace. Whoever frees the brake sets the wheel turning, and \
             with it anyone who is climbing it.",
            "Uncertain and worth attempting: forcing the barred door, climbing the wet wheel, \
             working the cart free of the mud, and getting past the men in grey.",
        ],
        senses: &[],
    },
    secrets: &[
        Secret {
            holder: "garrow",
            fact: "You know the men in grey: they collect debts for a moneylender in Marlow. \
                   One of them, Teodric, once let you go when he could have broken your hands, \
                   and he will know your face.",
        },
        Secret {
            holder: GM,
            fact: "Hobb Carrow owes the Marlow moneylender forty silver. The men in grey mean \
                   to frighten him into paying, not to kill him, unless someone draws steel on \
                   them.",
        },
    ],
    common: &[],
    dossiers: &[],
};
