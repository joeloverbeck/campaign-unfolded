# Implementers

An implementer builds one ticket in a worktree of its own, on its own branch, from the integration branch its brief names. The brief adds the ticket, the spec and any notes. This page is the rest.

1. **Start on the integration branch.** Run `git fetch origin`, then `git merge-base --is-ancestor origin/<integration> HEAD`. When that fails, run `git reset --hard origin/<integration>`: a new worktree starts from the main checkout's branch and holds nothing yet.
2. **Build test-first** with the `tdd` skill. Show each new check red before green, opt-in and stand-in checks included. When a new check passes at once, show it red with `scripts/mutate`, whose own cases `scripts/test-mutate` holds.

   After a change under `table/tests/support`, run `cargo check --locked --workspace --tests`: the window's tests compile that module too. Put the tests of a helper there in a test file of their own, as `table/tests/walk.rs` holds the walk's: a `#[test]` in the module runs once in every binary that compiles it.

   Run `cargo fmt --all` before a search or count whose lines you quote. #133's evidence quoted lines that formatting then moved.

   A window test of a table change, in a `scripts/mutate` probe or not, builds the programs in the same command: `cargo build --locked -p campaign-table -p campaign-window && cargo test --locked -p campaign-window --test …`. The window's tests run the programs beside the window's, and a stale one panics, which a probe reads as red.

   `scripts/mutate` runs its command twice, one run after the other. For a check that mostly waits, such as `CAMPAIGN_CODEX_LIVE=recap`, build the test binary once as it is and once with each mutant, copy each build to a folder of `mktemp -d` (the `--no-run --message-format` command in `scripts/lib/set-apart.sh` asks Cargo for its path), restore the file, and run the copies side by side, as #149 did. This suits a check that runs the test binary alone and keeps its files in a new folder each time. While one run of a check goes, start at most four more of that check: each removes all but the five newest of its folders, and a slow run's is among the oldest. The `resume` and `pause` parts start the built `campaign-seat`, which every copy would share, so probe those with `scripts/mutate`.

   For a check that builds nothing, such as `scripts/test-pins`, commit, clone the checkout, give each mutant a copy of the clone and leave one more as it is, and run them all at once. The one left as it is must pass. In #198's session 13 took 4 seconds so, and 11 with `scripts/mutate` took 41. It also leaves the checkout alone while a long check runs there. Count the original and the mutated whole line in each copy, before and after: `scripts/mutate` refuses a mutant that does not apply, and here nothing else does.

   A fault planted for a whole run of `scripts/check-workspace`, by hand or as the line of a `scripts/mutate` probe, is one that `cargo fmt --all` leaves as it is and that Clippy passes. The check runs both before any Rust test, and a stop there reads as red. In #186's session a planted line that was too long stopped it at rustfmt.

   A worktree that runs the old code keeps its own target directory: the table's programs hold the checkout they were built from, so through a shared `CARGO_TARGET_DIR` one built from the worktree can stay in the other checkout's `target/debug` and fail its rehearsal tests.
3. **Edit files with the Edit tool**, with several calls in one message for several sites. A hook refuses in-place pattern edits. Before a `replace_all`, count its old text in the sites you mean and in the whole file: the two counts must match. In #137, `entries(report)` stood in 36 closures and five asserts besides, and four of those asserts came out naming another variable. When a change alters what many closures are given, rename their parameter too, so a body that still reads the old name fails to compile.
4. **Take your turn to build.** Builds, checks and probes run one at a time across this repository's worktrees. Put `scripts/in-turn` before each command that builds, as in `scripts/in-turn cargo test …` or `scripts/in-turn scripts/mutate …`, and start it in the background: it waits for the others, says for whom, and then runs by itself. A time limit goes inside, `scripts/in-turn timeout 900 cargo test …`, so that it leaves out the wait. `scripts/check-workspace`, `scripts/check-clients`, `scripts/real-window` and `scripts/measure-check` take their turn by themselves. Stop and report a hook or permission refusal that does not say what to run instead.

   Keep copies, builds and logs of your own in a folder of `mktemp -d`, which is on disk. `/tmp` is in memory, each account may fill only part of it, `df` does not show how much, and the tests need room there.

   In Claude Code, wait for your own long run by ending your turn: start it in the background, do what is left, and stop. Its end resumes you, and the coordinator is told that you have not reported yet. Each call that waits with `sleep` or `until` reads your whole context again: in #118's session one implementer made 15 of them in 89 calls.
5. **Check clients without recording.** A change to a launch profile source, or to another source of a client's check that `scripts/lib/client-support.sh` lists, makes `scripts/check-workspace` run `scripts/check-clients … --no-record`. A pass counts for every later commit with the same sources, so a ticket that changes none of them repeats nothing. Show each new negative control red. Recording a check is a live run's step. A client past its pin is checked with the pinned release's program while that is on disk: the output names both versions, and the report does too. When it is gone the check refuses the client. Report that: its pin moves first, as [Moving a pin](clients.md#moving-a-pin) says.
6. **Correct the documents.** Before the commit that completes the ticket, search the documents for its number, as `git grep -nE '#147\b|issues/147\b' -- '*.md'` does for #147, and correct each passage that the change makes untrue. #147's first commit left a runbook telling the owner to expect the fault.
7. **Finish on the integration tip.** Merge the tip of `origin/<integration>` into your branch, then run `scripts/check-workspace` at its head. It must pass, and its last line must name that head with 0 uncommitted files. When it fails in a test your change cannot reach, run that test alone, open an issue for it, and run the whole check again on the same head with no edits. Name the failed run in the report or pull request. In #133, a sitting wait that judged one settle and returned another failed once, then passed alone and in the rerun (#137).

   For a change to what the check runs at once, `scripts/measure-check NAME` measures one run of it: its time, its memory, its windows' memory on the GPU and its failed tests.

   A probe of your own that takes figures, such as timing lines put in a test for one run, ends by listing each of its measurements with how often it was taken, a zero included. Read that list before you write a figure down. In #186 one timing line stood in an assertion's message, which runs only on failure, and the issue's table reported a wait that was never measured.

## Report

The report goes on the ticket as you write it, in a public repository, for the owner to read. Keep it under 30 lines, in this order:
- the branch, its head SHA from `git rev-parse`, and the `scripts/check-workspace` result with the head it ran at;
- **Acceptance criteria**: each one, with the test that shows it and how that test was shown red. For a criterion that rests on a spec's testing table, quote each clause of the evidence it asks for word for word, with its test beside it, or "no test". These quotations do not count towards the 30 lines. #118's report put the rows in its own words and left out "Typing in a note while entries arrive loses no key". Nobody noticed, and the owner's sitting was played with that fault in the window;
- **Discrepancies resolved**;
- **Left open**;
- a last line, `Private:`, with any path outside the checkout, such as notes or pictures. The coordinator drops it before posting.
