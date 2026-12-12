//! The owner's text interface: what the owner sees before typing, and what their words and
//! actions do at the table.

use campaign_table::{Caller, Console, Table};

fn fresh_table(dir: &tempfile::TempDir) -> Table {
    Table::open(&dir.path().join("table.sqlite")).expect("The table opens")
}

#[test]
fn before_typing_the_owner_sees_their_pc_who_hears_them_and_what_needs_a_response() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let mut console = Console::sit(&mut table, "ilse");

    let shown = console.show(&table);

    assert!(shown.contains("You are playing Ilse Varrow."), "{shown}");
    assert!(
        shown.contains("Who can hear you: Garrow Teague, Maren Esk and the GM."),
        "{shown}"
    );
    assert!(
        shown.contains("The ferryman offers to take one passenger across tonight"),
        "{shown}"
    );
    assert!(
        shown.contains("1. Pay the ferryman and cross tonight."),
        "{shown}"
    );
}

#[test]
fn the_owners_choice_decides_which_consequence_the_table_records() {
    for (option, consequence, follow_up) in [
        (
            "1",
            "Halfway across, the guide rope snaps.",
            "The raft is drifting toward the weir. What does Ilse do?",
        ),
        (
            "2",
            "torches gather on the far bank",
            "The horn sounds again. What does Ilse do?",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut table = fresh_table(&dir);
        let mut console = Console::sit(&mut table, "ilse");
        console.show(&table);

        let answer = console
            .enter(&mut table, &format!("/choose {option}"))
            .expect("The console stays open");
        let shown = console.show(&table);

        assert!(answer.contains(consequence), "{answer}");
        assert!(shown.contains(follow_up), "{shown}");
    }
}

#[test]
fn the_follow_up_stays_open_across_a_restart_until_the_seat_responds() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut table = fresh_table(&dir);
        let mut console = Console::sit(&mut table, "ilse");
        console.show(&table);
        console.enter(&mut table, "/choose 1");
    }

    let mut table = fresh_table(&dir);
    let mut console = Console::sit(&mut table, "ilse");
    let reopened = console.show(&table);
    let answer = console.enter(&mut table, "/choose 1").unwrap();
    let after = console.show(&table);

    assert!(
        reopened.contains("Halfway across, the guide rope snaps."),
        "{reopened}"
    );
    assert!(
        reopened.contains("The raft is drifting toward the weir. What does Ilse do?"),
        "{reopened}"
    );
    assert!(answer.contains("The pole bites."), "{answer}");
    assert!(after.contains("The scene has ended."), "{after}");
}

#[test]
fn the_party_can_elect_to_stop_with_the_follow_up_still_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let mut console = Console::sit(&mut table, "ilse");
    console.show(&table);
    console.enter(&mut table, "/choose 2");
    console.show(&table);

    let stopped = console.enter(&mut table, "/stop").unwrap();
    let after = stopped + &console.show(&table);
    let refused = console.enter(&mut table, "/choose 1").unwrap();
    let stopped_again = console.enter(&mut table, "/stop").unwrap();

    assert!(after.contains("The party stops here."), "{after}");
    assert_eq!(
        stopped_again,
        "The scene has ended. There is nothing more to wait for.\n"
    );
    assert!(after.contains("The scene has ended."), "{after}");
    assert!(
        refused.contains("Nothing needs your response now."),
        "{refused}"
    );
}

#[test]
fn the_owner_reads_their_pcs_act_and_what_follows_it_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let mut console = Console::sit(&mut table, "ilse");
    console.show(&table);

    // The running table prints the console's answer, then what the owner sees next.
    let chose = console.enter(&mut table, "/choose 1").unwrap();
    let chose = chose + &console.show(&table);
    let stopped = console.enter(&mut table, "/stop").unwrap();
    let stopped = stopped + &console.show(&table);

    for (read, line) in [
        (
            &chose,
            "Ilse Varrow acts: Pay the ferryman and cross tonight.",
        ),
        (&chose, "Halfway across, the guide rope snaps."),
        (&stopped, "The party stops here."),
    ] {
        assert_eq!(read.matches(line).count(), 1, "{line:?} in:\n{read}");
    }
}

#[test]
fn the_owner_at_the_gms_seat_reads_what_they_pose_and_narrate_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let mut console = Console::sit(&mut table, "gm");
    let ilse = Caller::Owner { seat: "ilse" };
    console.show(&table);

    // The running table prints the console's answer, then what the owner sees next.
    let posed = console
        .enter(&mut table, "/pose Silver for the crossing, Ilse. Well?")
        .unwrap();
    let posed = posed + &console.show(&table);
    let decision = table.view(ilse).unwrap().pending.unwrap().revision;
    table.choose(ilse, "pay", decision, 1).unwrap();
    let chose = console.show(&table);
    let narrated = console
        .enter(&mut table, "/outcome The raft lurches into the current.")
        .unwrap();
    let narrated = narrated + &console.show(&table);

    for (read, line) in [
        (&posed, "Posed to Ilse Varrow."),
        (
            &chose,
            "Ilse Varrow acts: Pay the ferryman and cross tonight.",
        ),
        (&narrated, "The raft lurches into the current."),
    ] {
        assert_eq!(read.matches(line).count(), 1, "{line:?} in:\n{read}");
    }
}
