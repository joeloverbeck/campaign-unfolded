//! Who each player character believes is with them, in free play: a companion in hiding shows
//! as elsewhere, and one who slipped away unnoticed looks present until the character would
//! notice (docs/foundation/characters-and-knowledge.md, KNOW-10; spec #205, "Places and who
//! is where"). Each way a belief begins and ends is a case of [`ways`], with whom each seat is
//! shown before and after, written out from that spec's list.

mod scene;
mod scripted;
mod support;

use campaign_table::bridge::Role;
use scene::{PARTY, SEATS, SUCCEEDS, Scene, store};
use serde_json::{Value, json};
use std::path::Path;
use support::free::{
    IN_THE_MILL as MILL, LANDING, goes, hides, narration, notices, opening, outcome, told_in,
    told_to, unnoticed,
};

const ROAD: &str = "On the road";
const EVERYONE: [&str; 3] = ["Ilse", "Garrow", "Maren"];

/// Whom Ilse, Garrow and Maren are each shown to be with, by first name.
type Shown = [&'static str; 3];

const ALL: Shown = ["Garrow Maren", "Ilse Maren", "Ilse Garrow"];

/// What happens in a scene of [`ways`].
enum Then {
    /// Whoever still owes a say passes, and the GM opens the next beat with these parts.
    Gm(Vec<Value>),
    /// This seat has this say in the open beat.
    Says(&'static str, Value),
}
use Then::{Gm, Says};

/// A scene that begins with `opens`, and whom each seat is shown then and after each step.
struct Way {
    what: &'static str,
    opens: Vec<Value>,
    first: Shown,
    then: Vec<(Then, Shown)>,
}

fn first_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap()
}

/// Whom each PC is shown to be with. What a seat's view says of who hears its PC, whose card
/// it has and who is elsewhere must agree.
fn shown(scene: &mut Scene) -> [String; 3] {
    PARTY.map(|(seat, own)| {
        let view = scene.view(seat);
        let hearers = view["hearers"].as_array().unwrap();
        let hearers: Vec<&str> = hearers.iter().flat_map(Value::as_str).collect();
        let (gm, with) = hearers.split_last().unwrap();
        assert_eq!(*gm, "the GM", "{view}");
        let party = view["beat"]["party"].as_array().unwrap();
        let names: Vec<&str> = party.iter().flat_map(|it| it["name"].as_str()).collect();
        assert_eq!(names, PARTY.map(|(_, name)| name), "The rail's order");
        for card in party {
            let name = card["name"].as_str().unwrap();
            let there = name == own || with.contains(&name);
            assert_eq!(card["said"].is_boolean(), there, "{seat} of {name}: {view}");
        }
        let with: Vec<&str> = with.iter().map(|name| first_name(name)).collect();
        with.join(" ")
    })
}

/// Check that the GM is shown each belief of `shown` that is not so, and no other.
fn gm_is_shown_what_is_mistaken(scene: &mut Scene, shown: &[String; 3], at: &str) {
    let gm = scene.view("gm");
    let mut place = std::collections::HashMap::new();
    for there in gm["beat"]["places"].as_array().unwrap() {
        for pc in there["pcs"].as_array().unwrap() {
            place.insert(pc.as_str().unwrap(), there["place"].as_str().unwrap());
        }
    }
    let mut mistaken = Vec::new();
    for ((_, holder), with) in PARTY.iter().zip(shown) {
        for (_, companion) in PARTY.iter().filter(|(_, name)| name != holder) {
            let believed = with.split(' ').any(|name| name == first_name(companion));
            if believed != (place[holder] == place[companion]) {
                mistaken.push(json!({"pc": holder, "companion": companion, "there": believed}));
            }
        }
    }
    let told = gm["beat"].get("mistaken").cloned().unwrap_or(json!([]));
    assert_eq!(told, json!(mistaken), "{at}: the GM's");
}

/// Check that a new controller of every seat, and another table on the same store, are shown
/// what the seats are shown now: the scene, at that other table.
fn holds(mut scene: Scene, store: &Path, at: &str) -> Scene {
    let before = SEATS.map(|seat| scene.view(seat));
    for seat in SEATS {
        scene.hands_over(seat);
    }
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before, "{at}: handed");
    drop(scene);
    let mut scene = Scene::new(store, SUCCEEDS);
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before, "{at}: restart");
    scene
}

fn ways() -> Vec<Way> {
    let together = || vec![goes(&EVERYONE, LANDING)];
    let garrow_away = || vec![goes(&["Garrow"], MILL), goes(&["Ilse", "Maren"], LANDING)];
    let slips = || Gm(vec![unnoticed(&["Ilse"], goes(&["Garrow"], MILL))]);
    let missed = || Gm(vec![unnoticed(&["Ilse"], goes(&["Garrow"], LANDING))]);
    let slipped: Shown = ["Garrow Maren", "", "Ilse"];
    let left: Shown = ["Maren", "", "Ilse"];
    let hidden: Shown = ["Garrow", "Ilse Maren", "Ilse Garrow"];
    let hides_from = |from: &[&str]| Gm(vec![hides(&["Maren"], from)]);
    let go = |who: &'static str, place: &str| Gm(vec![goes(&[who], place)]);
    let two_hide = || {
        vec![
            goes(&["Ilse"], LANDING),
            goes(&["Garrow", "Maren"], MILL),
            hides(&["Garrow", "Maren"], &[]),
        ]
    };
    // Garrow comes to where Maren hides, and then does what `then` says.
    let joins = |then: &[Value]| {
        let opens = [
            goes(&["Ilse", "Garrow"], LANDING),
            goes(&["Maren"], MILL),
            hides(&["Maren"], &[]),
            goes(&["Garrow"], MILL),
        ];
        [&opens, then].concat()
    };
    let way = |what, opens, first, then| Way {
        what,
        opens,
        first,
        then,
    };
    vec![
        way(
            "Without a word from the GM, everyone notices who goes and who comes",
            together(),
            ALL,
            vec![(go("Garrow", MILL), left), (go("Garrow", LANDING), ALL)],
        ),
        way(
            "One leaves unnoticed, until the GM says that it is noticed",
            together(),
            ALL,
            vec![
                (slips(), slipped),
                (Gm(vec![notices(&["Ilse"], &["Garrow"])]), left),
            ],
        ),
        way(
            "One comes unnoticed, until the GM says that it is noticed",
            garrow_away(),
            left,
            vec![
                (
                    Gm(vec![unnoticed(&["Ilse"], goes(&["Garrow"], LANDING))]),
                    ["Maren", "Ilse Maren", "Ilse Garrow"],
                ),
                (Gm(vec![notices(&["Ilse"], &["Garrow"])]), ALL),
            ],
        ),
        way(
            "One hides, until the GM says that it is noticed",
            together(),
            ALL,
            vec![
                (hides_from(&["Ilse"]), hidden),
                (Gm(vec![notices(&["Ilse"], &["Maren"])]), ALL),
            ],
        ),
        way(
            "Whoever comes in later does not see who hides from somebody there, until each \
             notices",
            [garrow_away(), vec![hides(&["Maren"], &["Ilse"])]].concat(),
            ["", "", "Ilse"],
            vec![
                (go("Garrow", LANDING), ["Garrow", "Ilse", "Ilse Garrow"]),
                (Gm(vec![notices(&["Garrow"], &["Maren"])]), hidden),
                (Gm(vec![notices(&["Ilse"], &["Maren"])]), ALL),
            ],
        ),
        way(
            "Nor who hid while nobody was there, until they go to another place and come back",
            vec![
                goes(&["Ilse", "Garrow"], LANDING),
                goes(&["Maren"], MILL),
                hides(&["Maren"], &[]),
            ],
            ["Garrow", "Ilse", ""],
            vec![
                (
                    Gm(vec![goes(&["Ilse", "Garrow"], MILL)]),
                    ["Garrow", "Ilse", "Ilse Garrow"],
                ),
                (go("Maren", ROAD), ["Garrow", "Ilse", ""]),
                (go("Maren", MILL), ALL),
            ],
        ),
        way(
            "Nor who is found when they come back to where somebody hid from them",
            together(),
            ALL,
            vec![
                (hides_from(&["Ilse"]), hidden),
                (go("Ilse", MILL), ["", "Maren", "Garrow"]),
                (go("Ilse", LANDING), hidden),
            ],
        ),
        way(
            "One who notices them leaves them hidden from another who goes and comes back",
            together(),
            ALL,
            vec![
                (
                    hides_from(&["Ilse", "Garrow"]),
                    ["Garrow", "Ilse", "Ilse Garrow"],
                ),
                (
                    Gm(vec![notices(&["Ilse"], &["Maren"])]),
                    ["Garrow Maren", "Ilse", "Ilse Garrow"],
                ),
                (go("Garrow", MILL), ["Maren", "", "Ilse"]),
                (
                    go("Garrow", LANDING),
                    ["Garrow Maren", "Ilse", "Ilse Garrow"],
                ),
            ],
        ),
        way(
            "One who came openly and was missed is seen by whoever comes later, and by the one \
             who missed them once back",
            vec![
                goes(&["Ilse"], LANDING),
                goes(&["Garrow"], MILL),
                goes(&["Maren"], ROAD),
            ],
            ["", "", ""],
            vec![
                (missed(), ["", "Ilse", ""]),
                (go("Maren", LANDING), ["Maren", "Ilse Maren", "Ilse Garrow"]),
                (Gm(vec![notices(&["Ilse"], &["Garrow"])]), ALL),
                (go("Ilse", MILL), ["", "Maren", "Garrow"]),
                (go("Ilse", LANDING), ALL),
            ],
        ),
        way(
            "Whoever is there and is not said to miss one who hides notices them from then on",
            together(),
            ALL,
            vec![
                (
                    hides_from(&["Ilse", "Garrow"]),
                    ["Garrow", "Ilse", "Ilse Garrow"],
                ),
                (hides_from(&["Ilse"]), hidden),
                (
                    hides_from(&["Garrow"]),
                    ["Garrow Maren", "Ilse", "Ilse Garrow"],
                ),
                // With all of them noticing, she is found: whoever comes in later sees her too.
                (hides_from(&[]), ALL),
                (go("Ilse", MILL), ["", "Maren", "Garrow"]),
                (go("Ilse", LANDING), ALL),
            ],
        ),
        way(
            "Two who hide together where nobody else is are found by neither, and by nobody who \
             comes later",
            two_hide(),
            ["", "Maren", "Garrow"],
            vec![
                (go("Ilse", MILL), ["", "Ilse Maren", "Ilse Garrow"]),
                (Gm(vec![notices(&["Ilse"], &["Garrow", "Maren"])]), ALL),
                (go("Ilse", LANDING), ["", "Maren", "Garrow"]),
                (go("Ilse", MILL), ALL),
            ],
        ),
        way(
            "One who whispers to the only one who missed them is found, as when that is noticed",
            together(),
            ALL,
            vec![
                (hides_from(&["Ilse"]), hidden),
                (
                    Says(
                        "maren",
                        json!({"words": "Hush.", "to": "Ilse", "pass": true}),
                    ),
                    ALL,
                ),
                (go("Ilse", MILL), ["", "Maren", "Garrow"]),
                (go("Ilse", LANDING), ALL),
            ],
        ),
        way(
            "Of two who hide together, one who speaks aloud is in the open, and the silent one \
             hides on",
            two_hide(),
            ["", "Maren", "Garrow"],
            vec![
                (
                    Says("garrow", json!({"words": "Hm.", "pass": true})),
                    ["", "Maren", "Garrow"],
                ),
                (go("Ilse", MILL), ["Garrow", "Ilse Maren", "Ilse Garrow"]),
                (Gm(vec![notices(&["Ilse"], &["Maren"])]), ALL),
            ],
        ),
        way(
            "So they do where the companion they hid from has left and comes back",
            together(),
            ALL,
            vec![
                (
                    Gm(vec![hides(&["Garrow", "Maren"], &["Ilse"])]),
                    ["", "Ilse Maren", "Ilse Garrow"],
                ),
                (go("Ilse", MILL), ["", "Maren", "Garrow"]),
                (
                    Says("garrow", json!({"words": "Hm.", "pass": true})),
                    ["", "Maren", "Garrow"],
                ),
                (go("Ilse", LANDING), ["Garrow", "Ilse Maren", "Ilse Garrow"]),
            ],
        ),
        way(
            "One who joins somebody in hiding and hides too leaves both hidden, noticing the \
             other first",
            joins(&[notices(&["Garrow"], &["Maren"]), hides(&["Garrow"], &[])]),
            ["", "Maren", "Garrow"],
            vec![(go("Ilse", MILL), ["", "Ilse Maren", "Ilse Garrow"])],
        ),
        way(
            "Or noticing the other afterwards",
            joins(&[hides(&["Garrow"], &[]), notices(&["Garrow"], &["Maren"])]),
            ["", "Maren", "Garrow"],
            vec![(go("Ilse", MILL), ["", "Ilse Maren", "Ilse Garrow"])],
        ),
        way(
            "Words of somebody who knew of them do not end the hiding of one whose deceived \
             companion has left",
            together(),
            ALL,
            vec![
                (hides_from(&["Ilse"]), hidden),
                (go("Ilse", MILL), ["", "Maren", "Garrow"]),
                (
                    Says("garrow", json!({"words": "Hm.", "pass": true})),
                    ["", "Maren", "Garrow"],
                ),
                (go("Ilse", LANDING), hidden),
            ],
        ),
        way(
            "One who comes in secret is noticed by whoever is not said to miss them, and by \
             nobody who comes later",
            garrow_away(),
            left,
            vec![
                (
                    Gm(vec![
                        goes(&["Garrow"], LANDING),
                        hides(&["Garrow"], &["Ilse"]),
                    ]),
                    ["Maren", "Ilse Maren", "Ilse Garrow"],
                ),
                (go("Ilse", ROAD), ["", "Maren", "Garrow"]),
                (go("Ilse", LANDING), ["Maren", "Ilse Maren", "Ilse Garrow"]),
            ],
        ),
        way(
            "Two who come unnoticed together see each other",
            vec![goes(&["Ilse"], LANDING), goes(&["Garrow", "Maren"], MILL)],
            ["", "Maren", "Garrow"],
            vec![(
                Gm(vec![unnoticed(
                    &["Ilse"],
                    goes(&["Garrow", "Maren"], LANDING),
                )]),
                ["", "Ilse Maren", "Ilse Garrow"],
            )],
        ),
        way(
            "A mistaken belief ends when its holder goes to another place",
            together(),
            ALL,
            vec![(slips(), slipped), (go("Ilse", ROAD), ["", "", ""])],
        ),
        way(
            "It ends too where its holder finds the companion there",
            together(),
            ALL,
            vec![
                (slips(), slipped),
                (go("Ilse", MILL), ["Garrow", "Ilse", ""]),
            ],
        ),
        way(
            "It ends when it becomes true again, and then follows the truth",
            together(),
            ALL,
            vec![
                (slips(), slipped),
                (go("Garrow", ROAD), slipped),
                (
                    Gm(vec![unnoticed(&["Ilse"], goes(&["Garrow"], LANDING))]),
                    ALL,
                ),
                (go("Garrow", MILL), left),
            ],
        ),
        way(
            "A hidden companion's silent attempt ends nothing, and their words aloud do",
            [garrow_away(), vec![hides(&["Maren"], &["Ilse"])]].concat(),
            ["", "", "Ilse"],
            vec![
                (go("Garrow", LANDING), ["Garrow", "Ilse", "Ilse Garrow"]),
                (
                    Says("maren", json!({"attempt": "Creep to the raft."})),
                    ["Garrow", "Ilse", "Ilse Garrow"],
                ),
                (Gm(vec![]), ["Garrow", "Ilse", "Ilse Garrow"]),
                (Says("maren", json!({"words": "Here.", "pass": true})), ALL),
                // Out in the open, she is seen by whoever comes in.
                (go("Garrow", MILL), left),
                (go("Garrow", LANDING), ALL),
            ],
        ),
        way(
            "So do the words aloud of one who came unnoticed, and not of one who slipped away",
            garrow_away(),
            left,
            vec![
                (
                    Gm(vec![unnoticed(&["Ilse"], goes(&["Garrow"], LANDING))]),
                    ["Maren", "Ilse Maren", "Ilse Garrow"],
                ),
                (Says("garrow", json!({"words": "Hm.", "pass": true})), ALL),
                (slips(), slipped),
                (
                    Says("garrow", json!({"words": "Dark.", "pass": true})),
                    slipped,
                ),
            ],
        ),
        way(
            "A whisper makes its speaker known to the companion it is for alone",
            together(),
            ALL,
            vec![
                (
                    hides_from(&["Ilse", "Garrow"]),
                    ["Garrow", "Ilse", "Ilse Garrow"],
                ),
                (
                    Says(
                        "maren",
                        json!({"words": "Hush.", "to": "Ilse", "pass": true}),
                    ),
                    ["Garrow Maren", "Ilse", "Ilse Garrow"],
                ),
            ],
        ),
    ]
}

#[test]
fn each_way_a_belief_about_a_companion_begins_and_ends_shows_each_seat_who_it_believes_is_there() {
    for way in ways() {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        let what = way.what;
        let told = told_to(&EVERYONE, narration("Rain."));
        scene.opens_with(1, &[way.opens, vec![told]].concat());
        assert_eq!(shown(&mut scene), way.first, "{what}: at first");
        let mut beat = 1;
        for (step, (then, after)) in way.then.into_iter().enumerate() {
            let at = format!("{what}: step {}", step + 1);
            match then {
                Says(seat, mut say) => {
                    say["beat"] = json!(beat);
                    scene.does(seat, "say", say);
                }
                Gm(parts) => {
                    for (seat, _) in PARTY {
                        if !scene.view(seat)["pending"].is_null() {
                            scene.does(seat, "say", json!({"beat": beat, "pass": true}));
                        }
                    }
                    for attempted in scene.view("gm")["beat"]["attempts"].as_array().unwrap() {
                        let by = attempted["by"].as_str().unwrap();
                        let told = [told_to(&[by], narration("So be it."))];
                        scene.does("gm", "resolve", outcome(beat, by, &told));
                    }
                    beat += 1;
                    scene.does("gm", "open_beat", opening(beat, &parts));
                }
            }
            let now = shown(&mut scene);
            assert_eq!(now, after, "{at}");
            gm_is_shown_what_is_mistaken(&mut scene, &now, &at);
            scene = holds(scene, &store, &at);
        }
    }
}

/// What a new session of `seat` reads when it looks at the table, in words.
fn context(scene: &mut Scene, seat: &str) -> String {
    let role = if seat == "gm" {
        Role::FreeGm
    } else {
        Role::FreePc
    };
    let credential = scene.table.hand_over(seat).unwrap();
    let calls = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "get_context", "arguments": {}}});
    let mut connection = scripted::Connection::new(credential, role);
    connection.send(&calls.to_string());
    let answer = connection.answer(&mut scene.table);
    let answer: Value = serde_json::from_str(&answer).unwrap();
    let text = answer["result"]["content"][0]["text"].as_str();
    text.unwrap_or_else(|| panic!("Text content: {answer}"))
        .to_owned()
}

/// What `seat` asked for, which the table must refuse with nothing recorded: why.
fn refused(scene: &mut Scene, seat: &str, op: &str, arguments: Value) -> String {
    let before = SEATS.map(|seat| scene.view(seat));
    let answer = scene.asks(seat, op, arguments);
    assert_eq!(answer["status"], "refused", "{answer}");
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before, "{answer}");
    answer["reason"].as_str().unwrap().to_owned()
}

#[test]
fn the_gm_is_refused_what_says_nothing_of_who_notices_whom_and_nothing_of_it_is_recorded() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let rain = || told_to(&EVERYONE, narration("Rain."));
    let refuses = |scene: &mut Scene, beat: u64, parts: Vec<Value>, says: &str| {
        let reason = refused(scene, "gm", "open_beat", opening(beat, &parts));
        assert!(reason.contains(says), "{says:?} in: {reason}");
        assert!(
            reason.contains(" now: ") || reason.contains("no named place"),
            "{reason}"
        );
    };
    // Who is nowhere yet neither hides nor notices anybody.
    for parts in [
        vec![hides(&["Maren"], &[]), goes(&EVERYONE, LANDING), rain()],
        vec![
            goes(&["Maren"], LANDING),
            hides(&["Maren"], &["Ilse"]),
            goes(&["Ilse", "Garrow"], LANDING),
            rain(),
        ],
        vec![
            unnoticed(&["Ilse"], goes(&["Maren"], LANDING)),
            goes(&["Ilse", "Garrow"], LANDING),
            rain(),
        ],
    ] {
        refuses(
            &mut scene,
            1,
            parts,
            "in no named place yet: say first where",
        );
    }
    scene.opens_with(1, &[goes(&EVERYONE, LANDING), rain()]);
    for seat in ["ilse", "garrow", "maren"] {
        scene.does(seat, "say", json!({"beat": 1, "pass": true}));
    }
    let nobody: [&str; 0] = [];
    for (part, says) in [
        (
            unnoticed(&["Maren", "Ilse"], goes(&["Maren"], MILL)),
            "Maren Esk does not go unnoticed by Maren Esk",
        ),
        (
            hides(&["Maren"], &["maren"]),
            "Maren Esk does not hide from Maren Esk",
        ),
        (
            notices(&["Ilse"], &["Ilse"]),
            "Ilse Varrow does not notice Ilse Varrow",
        ),
        (
            unnoticed(&["Ilse"], goes(&["Maren"], LANDING)),
            "Maren Esk is in \"At the landing\" already. To have them hide there",
        ),
        (hides(&["Teodric"], &["Ilse"]), "called Teodric"),
        (hides(&["Maren"], &["Teodric"]), "called Teodric"),
        (hides(&nobody, &["Ilse"]), "Name the PCs who hide"),
        (notices(&nobody, &["Ilse"]), "Name the PCs who notice"),
        (notices(&["Ilse"], &nobody), "Name whom they notice"),
    ] {
        refuses(&mut scene, 2, vec![part], says);
    }
    scene.opens_with(2, &[]);
    assert_eq!(shown(&mut scene), ALL);
}

/// Beat 1 with everyone at the landing but Maren, who hides there from the others when
/// `hidden` and is in the mill when not.
fn without_maren(hidden: bool) -> (tempfile::TempDir, Scene) {
    let (dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let place = if hidden { LANDING } else { MILL };
    let mut opens = vec![goes(&["Ilse", "Garrow"], LANDING), goes(&["Maren"], place)];
    if hidden {
        opens.push(hides(&["Maren"], &["Ilse", "Garrow"]));
    }
    opens.push(told_to(&EVERYONE, narration("Rain.")));
    scene.opens_with(1, &opens);
    (dir, scene)
}

#[test]
fn a_whisper_to_a_companion_in_hiding_is_refused_as_for_anyone_elsewhere() {
    let refusals = [true, false].map(|hidden| {
        let (_dir, mut scene) = without_maren(hidden);
        let whisper = json!({"beat": 1, "words": "Maren?", "to": "Maren", "pass": true});
        refused(&mut scene, "ilse", "say", whisper)
    });
    assert_eq!(
        refusals[0],
        "Maren Esk is elsewhere. You whisper only to a companion who is with you, and with you: \
         Garrow Teague."
    );
    assert_eq!(refusals[0], refusals[1]);
}

/// Beat 1 with Garrow in the mill and Ilse at the landing, where Maren hides from her when
/// `unseen` and else is not: what Ilse, having `say`, is answered, every seat's view then, and
/// how the GM reads her attempt.
fn believes_she_is_alone(unseen: bool, mut say: Value) -> (String, [Value; 4], String) {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let place = if unseen { LANDING } else { MILL };
    let mut opens = vec![
        goes(&["Garrow"], MILL),
        goes(&["Maren"], place),
        goes(&["Ilse"], LANDING),
    ];
    if unseen {
        opens.push(hides(&["Maren"], &["Ilse"]));
    }
    opens.push(told_to(&EVERYONE, narration("Rain.")));
    scene.opens_with(1, &opens);
    say["beat"] = json!(1);
    let answer = scene.does("ilse", "say", say);
    let views = SEATS.map(|seat| scene.view(seat));
    let gm = context(&mut scene, "gm");
    let attempts = gm.lines().filter(|line| line.contains(" attempts: "));
    (answer, views, attempts.collect())
}

#[test]
fn what_a_character_attempts_believing_they_are_alone_goes_to_the_gm_who_is_told_who_is_there() {
    let part = |part: &str| json!({part: "Cut the rope."});
    let played = believes_she_is_alone(true, part("attempt"));
    // Whichever part it was given as.
    assert_eq!(believes_she_is_alone(true, part("hidden")), played);
    let (answer, [_, garrow, maren, ilse], gm) = played;
    assert_eq!(answer, "Said in beat 1. Only the GM sees your attempt.");
    let (alone, [_, _, _, nobody], plain) = believes_she_is_alone(false, part("attempt"));
    // Nothing tells her that somebody is there, and nothing tells them of it but the GM.
    assert_eq!((answer, ilse), (alone, nobody));
    for view in [garrow, maren] {
        let history = view["history"].as_array().unwrap();
        assert!(history.iter().any(|it| it["text"] == "Rain."), "{view}");
        for entry in history {
            for field in ["text", "hidden"] {
                assert_ne!(entry[field], "Cut the rope.", "{entry}");
            }
        }
    }
    let attempts = "[At the landing] Ilse Varrow attempts: Cut the rope.";
    assert_eq!(plain, attempts);
    assert_eq!(
        gm,
        format!(
            "{attempts} (Maren Esk is there and is not shown it: tell them what they perceive of \
             it.)"
        )
    );
}

#[test]
fn a_passage_for_two_of_whom_one_hides_from_the_other_names_neither_to_the_other() {
    let (_dir, mut scene) = without_maren(true);
    for seat in ["ilse", "garrow", "maren"] {
        scene.does(seat, "say", json!({"beat": 1, "pass": true}));
    }
    // Garrow is there too and misses it, so it is marked for both of them.
    let drip = told_to(&["Ilse", "Maren"], narration("Water drips on your neck."));
    scene.opens_with(2, &[drip]);
    for (seat, other) in [("ilse", "Maren"), ("maren", "Ilse")] {
        let view = scene.view(seat);
        let last = view["history"].as_array().unwrap().last().unwrap();
        assert_eq!(last["text"], "Water drips on your neck.", "{seat}");
        // She who hides is told no more than that not everyone there notices it.
        let marks = json!([last["noticed_with"], last["not_noticed_by_all"]]);
        let expected = match seat {
            "ilse" => json!([[], null]),
            _ => json!([null, true]),
        };
        assert_eq!(marks, expected, "{seat}: {last}");
        assert_eq!(
            last["to"],
            Value::Null,
            "{seat}: whom it is for but {other}"
        );
    }
}

#[test]
fn what_one_in_hiding_alone_notices_is_marked_the_same_whoever_there_notices_it_too() {
    let mark = "Not everyone here notices this: Water drips on your neck.";
    // Garrow sees her there, and Ilse does not.
    let marked = |readers: &[&str]| {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        let opens = [
            goes(&EVERYONE, LANDING),
            hides(&["Maren"], &["Ilse"]),
            told_to(&EVERYONE, narration("Rain.")),
            told_to(readers, narration("Water drips on your neck.")),
        ];
        scene.opens_with(1, &opens);
        let view = scene.view("maren");
        let maren = context(&mut scene, "maren");
        (view, maren)
    };
    let alone = marked(&["Maren"]);
    assert!(alone.1.lines().any(|line| line == mark), "{}", alone.1);
    assert_eq!(marked(&["Maren", "Garrow"]), alone);
}

#[test]
fn at_each_stage_of_a_beat_a_restart_and_a_new_controller_find_every_belief_where_it_was() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    // Ilse is mistaken about both: Maren hides from her, and Garrow slipped away.
    let mistaken = ["Garrow", "", "Ilse"];
    let stage = |scene: Scene, at: &str| {
        let mut scene = holds(scene, &store, at);
        let now = shown(&mut scene);
        assert_eq!(now, mistaken, "{at}");
        gm_is_shown_what_is_mistaken(&mut scene, &now, at);
        scene
    };
    scene.opens_with(
        1,
        &[
            goes(&EVERYONE, LANDING),
            hides(&["Maren"], &["Ilse"]),
            unnoticed(&["Ilse"], goes(&["Garrow"], MILL)),
            told_to(&EVERYONE, narration("Rain.")),
        ],
    );
    scene = stage(scene, "The beat opens");
    scene.does("maren", "say", json!({"beat": 1, "attempt": "Lie still."}));
    scene = stage(scene, "One has had her say");
    let whisper = json!({"beat": 1, "words": "Quiet.", "to": "Garrow", "pass": true});
    scene.does("ilse", "say", whisper);
    scene.does("garrow", "say", json!({"beat": 1, "pass": true}));
    scene = stage(scene, "The GM resolves");
    let asks = json!({"beat": 1, "pc": "Maren", "words": "Where?"});
    scene.does("gm", "ask_about_attempt", asks);
    scene = stage(scene, "A clarification waits");
    scene.does("maren", "answer_gm", json!({"beat": 1, "words": "Here."}));
    let check = json!({"beat": 1, "pc": "Maren", "difficulty": "likely", "risk": "A cough."});
    scene.does("gm", "call_check", check);
    scene = stage(scene, "A check waits");
    scene.does("maren", "roll_dice", json!({"beat": 1}));
    let still = [told_to(&["Maren"], narration("Not a sound."))];
    scene.does("gm", "resolve", outcome(1, "Maren", &still));
    scene = stage(scene, "The next beat waits");
    scene.opens_with(2, &[told_in(LANDING, narration("The rain stops."))]);
    stage(scene, "The next beat opens");
}

#[test]
fn a_seat_s_context_shows_the_gm_who_is_mistaken_and_a_player_who_they_believe_is_there() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens_with(
        1,
        &[
            goes(&EVERYONE, LANDING),
            hides(&["Maren"], &["Ilse"]),
            unnoticed(&["Ilse"], goes(&["Garrow"], MILL)),
            told_to(&EVERYONE, narration("Rain.")),
        ],
    );
    let whisper = json!({"beat": 1, "words": "Quiet.", "to": "Garrow", "pass": true});
    scene.does("ilse", "say", whisper);
    let gm = context(&mut scene, "gm");
    for line in [
        "Who is where:",
        "  - At the landing: Ilse Varrow and Maren Esk",
        "  - In the mill: Garrow Teague",
        "Who is mistaken:",
        "  - Ilse Varrow believes that Garrow Teague is with them.",
        "  - Ilse Varrow believes that Maren Esk is elsewhere.",
        "Not seen by whoever comes in: Maren Esk.",
        "[At the landing] Ilse Varrow whispers to Garrow Teague: \"Quiet.\" (Garrow Teague is \
         not there, and does not hear it: tell Ilse Varrow what they notice.)",
    ] {
        assert!(gm.lines().any(|held| held == line), "{line:?} in:\n{gm}");
    }
    let ilse = context(&mut scene, "ilse");
    for line in [
        "Who can hear you: Garrow Teague and the GM.",
        "Elsewhere: Maren Esk.",
        "Ilse Varrow whispers to Garrow Teague: \"Quiet.\"",
    ] {
        assert!(
            ilse.lines().any(|held| held == line),
            "{line:?} in:\n{ilse}"
        );
    }
}
