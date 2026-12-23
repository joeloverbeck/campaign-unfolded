# Coding standards

Read at review. Tooling already enforces formatting and lints (`scripts/check-workspace`); these are the judgement calls it cannot make.

## A check must be able to fail

A test, guard or stand-in check that claims a property of a client or the table needs evidence that it goes red when the property is broken (`EVID-4`). Examples: a control run without the setting under test, a probe that restores the old behaviour (`scripts/mutate` runs one), or an assertion that the observed file or record exists before checking what it holds. A check that passes when its input is missing, empty or never produced proves nothing.

Flag:
- a test that asserts only that a flag or variable is set, where the claim is about what the client does with it;
- a guard that skips the case it names, such as a `connect` filter that ignores local sockets;
- `unwrap_or_default()`, an empty capture, or a `for` loop over observed requests or logs that passes when the input is missing or empty;
- a search of a whole serialized response (`.to_string().contains(…)`), negated or not, for words that no field of that response carries. Read the field that holds them, as `panel_texts` and `rail_status` do. A wait for "Maren Esk is taking" in the observation passed on every response: only the panel's texts hold those words (#137);
- docs, runbooks, code comments or commit messages claiming real-client behaviour that no recorded run showed. Name the run, or narrow the claim. Two comments and a commit message said that Claude Code's title call goes to another model than the seat's, which nobody had seen (#152).

## A pin move's record is whole

The record of a pin move, in [`docs/agents/pin-moves.md`](docs/agents/pin-moves.md), holds each part that steps 1 and 3 of [Moving a pin](docs/agents/clients.md#moving-a-pin) list. Flag a move record that lacks one.

## A text search must stay quiet on near-misses

A check that looks for leaked or quoted text (an inspection, a filter, a boundary guard) is tried against innocent text that resembles its target: short fragments and stock phrases, a match inside a longer word, and the table's own words such as headings, tool names and phase labels. A search that fires on these buries a real leak among false ones, as spec #11's first inspection did when it matched passages of any length.

Flag a text match with no minimum length or word boundary, and a test that only shows the search finding its target.

## A change to what wakes a seat must settle

A change to what wakes a seat or renews its turn to speak (events, lines, the floor, waits) is tested with stand-in seats that answer every wake, and the test shows the table falls quiet while the holder thinks. Stand-ins that answer once cannot show a feedback loop; spec #11's first mixed exchange flooded the owner's seat with 28 lines in about 70 seconds this way.

The stand-ins also wait in each order a seat may: after their say, before it, and while a question of their own waits. Stand-ins that wait only after their say cannot show a seat polling a table that answers it at once. In spec #40's first sitting, PCs that asked before their say called `wait_for_event` 12 times while their questions waited, and no test had a seat do that.

Flag a wake or renewal rule whose tests use only stand-ins that answer once, or that wait in one order only.

## A program that a test runs is put in place by another process

A test that puts a program in place and then runs it has another process write the file: `support::install_script` for a stand-in, `install` for a copy. Where the test process writes it, a process that another test starts at that moment inherits the open file, and running the program now and then fails with "Text file busy". A stand-in `claude` failed so (2a140c2), and in a probe for #186, with other threads starting processes all the time, 127 of 200 copies made that way did, and none of 200 that `install` made.

Flag a test that writes a program with `std::fs::write` or `std::fs::copy` and runs it. A file that nothing runs may be written directly, and so may a program of `table/tests/codex_live.rs`, which runs its checks one after another.

## What must survive play is tried against all of play

A claim that something of the owner's survives while the table plays, such as the focus, a caret, typed keys, a selection or a place in a list, is tested through each event of play or of the window's look that draws the composer or the journal's page again: the owner's say being had, another's say after it, an attempt resolved or withdrawn, a beat opening, a question and its answer, a check, the scene's end, and a change of theme, text size or window size. One arriving entry is not enough: until the owner's say is had, another's say draws neither again. A claim about a list that scrolls is tested with the list full, by what is in sight. A change of text size is tried in a window where it folds the journal and the sitting panel, such as 1280×720, and in one where it does not: what the owner was in may not be drawn once they fold.

Spec #105 asked that typing in a note while entries arrive lose no key. Its test had another seat pass before the owner's say, and passed, while an opening beat took the caret and the keys (0b8d535). The same test filled the journal and wrote a note at its end, and never looked whether the line being written was in sight: in the sitting the owner found that it was not (ef8acac). In `window/tests/window.rs`, `a_note_being_written_keeps_every_key_typed_while_the_table_plays_on` goes through the table's events, and `a_note_being_written_keeps_every_key_typed_as_the_window_s_look_and_size_change` through the window's.

At 1920×1080, #197's first test of a caret passed once it was carried over. At 1280×720 the note was gone with the folded journal, and the words written next were lost.

Flag a claim of this kind whose tests try one event, or a larger text only where nothing folds, and a test of a scrolling list that does not check what is in sight.

## A picture that stands beside a study is taken at the study's size

A picture offered as evidence that the window matches an approved study is taken at the study's own size, and the reviewer compares their proportions: how much of the window the conversation and each panel take, and the size of the text. Spec #40's window was accepted on 27 pictures at 1280×720 and 1920×1080 (#56), beside studies drawn at 3072×1728. Nobody noticed that on the owner's display the conversation took about half the approved width at the starting text size, and 78% of it at the largest.

Flag a picture paired with a study of another size, and a claim that the window matches a study with no comparison of proportions.
