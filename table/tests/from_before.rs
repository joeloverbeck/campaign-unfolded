//! A table of free play from before each player got only their own character's perspective
//! (spec #205, "What is kept"): one whose scene has ended and one left in the middle of a beat.
//!
//! **How they were made.** `table/tests/from_before/ended.sql` and `unfinished.sql` are the
//! stores that the table's own programs wrote, built at `395a055` in a clone of their own on
//! 24 December 2026: the `campaign-table` console as Ilse, and scripted clients on the real
//! `campaign-seat` bridge for the GM, Garrow and Maren, playing words written for this test in
//! the public scene of free play. Each is that store as SQL text, with the seats' credentials
//! replaced. The `.json` beside each is what that same build's table showed every seat of its
//! history. Nothing in them was made by a later build, so what is kept is compared with what
//! was told, and not with what this build would have told.

mod scene;
mod support;

use campaign_table::scene::FREE_PLAY;
use campaign_table::sitting;
use scene::{SEATS, SUCCEEDS, Scene, store};
use serde_json::{Value, json};
use std::path::Path;
use support::free::{goes, narration, opening, outcome, told_in, told_to};

const ENDED: [&str; 2] = [
    include_str!("from_before/ended.sql"),
    include_str!("from_before/ended.json"),
];
const UNFINISHED: [&str; 2] = [
    include_str!("from_before/unfinished.sql"),
    include_str!("from_before/unfinished.json"),
];

/// Write the store that `sql` keeps at `path`.
fn kept(path: &Path, sql: &str) {
    let store = rusqlite::Connection::open(path).unwrap();
    store.execute_batch(sql).unwrap();
}

/// The history of each seat, the GM's first, as `json` keeps what that table showed it.
fn shown_then(json: &str) -> [Value; 4] {
    let shown: Value = serde_json::from_str(json).unwrap();
    SEATS.map(|seat| shown[seat].clone())
}

/// What each seat is shown of its history, but for which of its questions each question and
/// answer is, which that build did not say and this one does.
fn histories(scene: &mut Scene) -> [Value; 4] {
    SEATS.map(|seat| {
        let mut history = scene.view(seat)["history"].clone();
        for entry in history.as_array_mut().unwrap() {
            let number = entry.as_object_mut().unwrap().remove("question");
            let asked = entry["kind"] == "question" || entry["kind"] == "answer";
            assert_eq!(number.is_some(), asked, "{seat}: {entry}");
        }
        history
    })
}

#[test]
fn a_scene_that_ended_before_places_reads_as_it_did_to_every_seat() {
    let [sql, shown] = ENDED;
    let (_dir, store) = store();
    kept(&store, sql);
    let mut scene = Scene::new(&store, SUCCEEDS);

    assert_eq!(histories(&mut scene), shown_then(shown));
    for seat in SEATS {
        let view = scene.view(seat);
        assert_eq!(view["ended"], true, "{seat}");
        assert!(!view["history"].as_array().unwrap().is_empty(), "{seat}");
    }
    // Opened again, and in the owner's report, it holds no place.
    drop(scene);
    let mut scene = Scene::new(&store, SUCCEEDS);
    assert_eq!(histories(&mut scene), shown_then(shown));
    drop(scene);
    let report = sitting::report(&store, &FREE_PLAY, None).unwrap();
    assert!(report.contains("    Beat 2 opens.\n"), "{report}");
    assert!(report.contains("Mind the men up there!"), "{report}");
}

#[test]
fn an_attempt_recorded_before_an_attempt_had_two_parts_is_one_that_others_saw_begin() {
    let (_dir, store) = store();
    kept(&store, UNFINISHED[0]);
    let mut scene = Scene::new(&store, SUCCEEDS);

    let own = scene.view("maren")["beat"]["attempt"].clone();
    assert!(own["attempt"].is_string(), "{own}");
    assert!(own["hidden"].is_null(), "{own}");
    assert_eq!(scene.view("gm")["beat"]["attempts"], json!([own]));
    scene.gm_answers("Nobody you can see.");
    for seat in ["garrow", "ilse"] {
        scene.does(seat, "say", json!({"beat": 2, "pass": true}));
    }
    let asks = json!({"beat": 2, "pc": "Maren", "words": "How?"});
    scene.does("gm", "ask_about_attempt", asks);
    scene.does("maren", "withdraw_attempt", json!({"beat": 2}));
    let gm = scene.view("gm");
    let withdrawn = gm["history"].as_array().unwrap().last().unwrap();
    assert_eq!(withdrawn["text"], own["attempt"]);
    assert!(withdrawn["hidden"].is_null(), "{withdrawn}");
    let saw = json!(["Ilse Varrow", "Garrow Teague"]);
    assert_eq!(withdrawn["saw_it_begin"], saw);
}

#[test]
fn a_scene_left_unfinished_before_places_goes_on_and_its_next_beat_says_where_everyone_is() {
    let [sql, shown] = UNFINISHED;
    let (_dir, store) = store();
    kept(&store, sql);
    let mut scene = Scene::new(&store, SUCCEEDS);
    assert_eq!(histories(&mut scene), shown_then(shown));

    // Everyone is together, in no named place, as they were.
    let companions = |scene: &mut Scene, seat: &str| {
        let beat = scene.view(seat)["beat"].clone();
        assert!(beat["place"].is_null(), "{seat}: {beat}");
        beat["party"].clone()
    };
    for seat in ["ilse", "garrow", "maren"] {
        assert_eq!(
            companions(&mut scene, seat),
            json!([{"name": "Ilse Varrow", "said": false}, {"name": "Garrow Teague", "said": false},
                {"name": "Maren Esk", "said": true}]),
            "{seat}"
        );
    }

    // The question that was waiting is answered, and the says go on: aloud to everyone.
    scene.gm_answers("Nobody you can see.");
    let aloud =
        json!({"beat": 2, "words": "Look out!", "to": "Maren", "attempt": "Brace the wheel."});
    let garrow = scene.does("garrow", "say", aloud);
    assert!(
        garrow.contains("Your whisper was heard by Maren Esk and the GM. Ilse Varrow can see"),
        "{garrow}"
    );
    // It is a whisper now, also to a companion in no named place, and one recorded before
    // keeps its label beside it.
    let to_one = |scene: &mut Scene, seat: &str| -> Vec<Value> {
        let view = scene.view(seat);
        let history = view["history"].as_array().unwrap().iter();
        let kinds = ["words", "whisper", "whispering"];
        let to_one = history.filter(|entry| {
            entry["to"].is_string() && kinds.contains(&entry["kind"].as_str().unwrap())
        });
        to_one
            .map(|entry| json!([entry["kind"], entry["to"], entry["text"]]))
            .collect()
    };
    let before = json!(["words", "Garrow Teague", "Trust none of them."]);
    assert_eq!(
        to_one(&mut scene, "gm"),
        [
            before.clone(),
            json!(["whisper", "Maren Esk", "Look out!"]),
            json!(["whispering", "Maren Esk", ""]),
        ]
    );
    assert_eq!(
        to_one(&mut scene, "maren"),
        [before, json!(["whisper", "you", "Look out!"])]
    );
    assert_eq!(
        to_one(&mut scene, "ilse"),
        [json!(["whispering", "Maren Esk", ""])]
    );
    let report = sitting::report(&store, &FREE_PLAY, None).unwrap();
    for line in [
        "    Maren Esk, privately to Garrow Teague: \"Trust none of them.\"",
        "    Garrow Teague whispers to Maren Esk: \"Look out!\"",
        "    Ilse Varrow can see that Garrow Teague whispers to Maren Esk.",
    ] {
        assert!(
            report.lines().any(|held| held == line),
            "{line:?} in:\n{report}"
        );
    }
    assert!(
        garrow.contains("Your attempt is seen by Ilse Varrow, Maren Esk and the GM."),
        "{garrow}"
    );
    let ilse = json!({"beat": 2, "words": "I see him.", "pass": true});
    let ilse = scene.does("ilse", "say", ilse);
    assert!(
        ilse.contains("heard by Garrow Teague, Maren Esk and the GM."),
        "{ilse}"
    );

    // What follows is for characters by name while no place has one, and nobody goes anywhere.
    let maren = |parts: &[Value]| outcome(2, "Maren", parts);
    let yard = "In the yard";
    for (parts, says) in [
        (
            vec![told_in(yard, narration("It turns."))],
            "Nobody is in \"In the yard\"",
        ),
        (
            vec![
                goes(&["Maren"], yard),
                told_in(yard, narration("It turns.")),
            ],
            "say who goes where when you open the next beat",
        ),
    ] {
        let refused = scene.asks("gm", "resolve", maren(&parts));
        let reason = refused["reason"]
            .as_str()
            .unwrap_or_else(|| panic!("{refused}"));
        assert!(reason.contains(says), "{reason}");
        assert!(
            reason.contains("The PCs are in no named place yet"),
            "{reason}"
        );
    }
    let everyone = ["Ilse", "Garrow", "Maren"];
    let turns = told_to(&everyone, narration("It turns."));
    scene.does("gm", "resolve", maren(&[turns]));
    let holds = told_to(&["Garrow"], narration("It holds."));
    scene.does("gm", "resolve", outcome(2, "Garrow", &[holds]));
    let nowhere = json!({"beat": 3, "parts": []});
    let refused = scene.asks("gm", "open_beat", nowhere);
    assert_eq!(
        refused["reason"],
        "Say where each PC is as beat 3 opens: Ilse Varrow, Garrow Teague and Maren Esk are in \
         no named place yet."
    );
    let parts = [
        goes(&["Ilse", "Garrow"], yard),
        goes(&["Maren"], "In the loft"),
        told_in(yard, narration("Straw falls.")),
    ];
    scene.does("gm", "open_beat", opening(3, &parts));

    // Maren is told nothing as it opens, and that she is in a place is new to her.
    let maren = scene.view("maren");
    let opened = maren["history"].as_array().unwrap().last().unwrap();
    assert_eq!(opened["place"], "In the loft", "{opened}");
    assert_eq!(opened["unchanged"], Value::Null, "{opened}");

    // Each seat keeps what it was told then, and was told only its own since.
    let now = histories(&mut scene);
    let added: Vec<Vec<String>> = now
        .iter()
        .zip(shown_then(shown))
        .map(|(now, then)| {
            let (now, then) = (now.as_array().unwrap(), then.as_array().unwrap());
            assert_eq!(&now[..then.len()], &then[..]);
            let told = |entry: &Value| {
                let text = |field: &str| entry[field].as_str().unwrap_or("-").to_owned();
                format!("{}: {} of {}", text("kind"), text("text"), text("resolves"))
            };
            now[then.len()..].iter().map(told).collect()
        })
        .collect();
    let [_, garrow, maren, ilse] = added.try_into().unwrap();
    // Everyone saw Maren's attempt begin, and is told of it together.
    let turns = [
        "outcome:  of Maren Esk",
        "narration: It turns. of Maren Esk",
    ];
    assert_eq!(
        ilse,
        [
            &[
                "whispering:  of -",
                "attempt: Brace the wheel. of -",
                "words: I see him. of -",
                "pass:  of -"
            ][..],
            &turns,
            &["opening:  of -", "narration: Straw falls. of -"],
        ]
        .concat()
    );
    assert_eq!(
        garrow,
        [
            &[
                "answer: Nobody you can see. of -",
                "whisper: Look out! of -",
                "attempt: Brace the wheel. of -",
                "words: I see him. of -"
            ][..],
            &turns,
            &[
                "outcome:  of Garrow Teague",
                "narration: It holds. of Garrow Teague",
                "opening:  of -",
                "narration: Straw falls. of -"
            ],
        ]
        .concat()
    );
    assert_eq!(
        maren,
        [
            &[
                "whisper: Look out! of -",
                "attempt: Brace the wheel. of -",
                "words: I see him. of -"
            ][..],
            &turns,
            &["opening:  of -"],
        ]
        .concat()
    );
    let beat = scene.view("maren")["beat"].clone();
    assert_eq!(beat["place"], "In the loft", "{beat}");

    // And it finds itself so when it starts again.
    drop(scene);
    let mut scene = Scene::new(&store, SUCCEEDS);
    assert_eq!(histories(&mut scene), now);
}
