# Client sources

Check every flag, setting and environment variable in a seat's launch profile (`table/src/admission.rs`) against its client's authoritative sources before relying on it. Changelog mentions and strings in a binary show that a name exists, not what it does.

Each client's pin, the one version the table admits, is in `PINNED` (`table/src/admission.rs`).

| Client | Authoritative sources |
| --- | --- |
| Claude Code | Claude Code's documentation: its environment-variable, settings, settings reference, sessions, CLI reference, MCP and authentication pages, which `scripts/compare-claude-versions` fetches. The `claude-code-guide` subagent reads them. Then the installed package and its changelog. |
| Codex | The `openai/codex` source at the pinned version's tag, `rust-v<version>`, then `codex --help`. |

A setting's documented side effects count as much as its purpose: in Claude Code 2.1.346, `CLAUDE_CODE_SKIP_PROMPT_HISTORY` also turns off session transcripts, and so breaks `--resume`. A release can also change what the client does with a flag's value, which no source says: given `--mcp-config` or `--append-system-prompt-file` with a full path and another argument after it, Claude Code 2.1.347 lists every folder from `/` down to that file's. Only the `strace` check against a fake model server showed it, on 2026-12-15.

After a profile change, encode a negative control run in `pinned_claude.rs` or `codex_live.rs` that strips or reverts the new setting and fails unless the check goes red, then confirm what only the subscription route shows in a live run.

## Moving a pin

The owner keeps each client updated, so a pin falls behind the installed client, which `scripts/check-pins` says. Its installer can keep the pinned release's program beside the new one: on 2026-12-23 the owner's machine held Claude Code 2.1.354 to 2.1.357, and Codex 0.177.4 beside 0.179.0. While the pinned one is there, `scripts/check-workspace` and `scripts/check-clients … --no-record` check a branch with it and name both versions, so work that changes a launch profile need not wait. A part of a check run by its own Cargo command, such as Codex's `recap`, takes the first client on `PATH`: put the pinned program's folder first there, for Codex `~/.codex/packages/standalone/releases/<version>-<target>/bin`. Move the pin before a live run, which plays the installed client, or when the pinned program is gone and the work changes a source of that client's check:

1. **Read what changed.** Between the pinned version and the installed one, check each flag, setting and environment variable in the client's launch profile (`table/src/admission.rs`) against the sources above.

   For Claude Code, start with `scripts/compare-claude-versions`. It compares the pinned and installed releases' `--help`, the names the table relies on, and the environment variables each release has. It lists apart a variable that may be another name cut late, or that the other release holds only inside a longer name: look these up in the programs' text. For each name whose counts differ, it shows the text around it that one release alone has. It also fetches the documentation pages and the changelog. It lists the table's names that no page mentions, the new release's variables that a page does mention, and the changelog's entries for the releases between. Read the sources for what it lists.

   Compare its list of names no page mentions with the last move's record in [pin-moves.md](pin-moves.md): a name that has left the list is newly documented, so read what its page says against the profile's use of it.

   Record what the move rests on beside the earlier moves, at the end of the client's section in [pin-moves.md](pin-moves.md), under a heading with both versions and the date:
   - what the script reported, with each name whose counts differ accounted for;
   - the changelog's entries and what they change for a seat;
   - which of the table's names the pages do not mention, and each newly documented one checked against the profile's use.
2. **Move it.** Change the version in `PINNED`, and in each statement and test that names the current pin. List them with `git grep -n -o -P '.{0,80}<old version, dots escaped>.{0,80}'`: some lines are long, and this prints the text around each match whole, in every tracked file. `-E` prints the same and takes half a minute. A finding measured on the old version keeps its version and date. One that the new version's check finds again goes in the move's record alone: the other documents say "every release checked since", and change only where a finding did. Every earlier record in [pin-moves.md](pin-moves.md) stays as written.
3. **Check it.** Run `scripts/check-clients <client> --no-record`. This is the live check the table's refusal asks for: the real client of the new version, with its launch profile, against a stand-in model, spending no quota. It must pass. A failure means the profile must change for the new version: change it as the rest of this page says.

   For Codex, also run the part that this leaves out for its length, in the background: `CAMPAIGN_CODEX_LIVE=recap cargo test --locked -p campaign-table --test codex_live`. It shows in about 33 minutes that a seat whose window was left asks for no recap, and that one without `auto_recap = false` does.

   Finish the move's record with the result, its date, and each kind of request the client sent that is no seat's turn: what it is for, and its model and effort against the stand-in, which the subscription route may change. Claude Code's check keeps its requests in `target/tmp/pinned-claude-check/requests.json`, and in `requests-title-control.json` beside it those of the session that still asks for a title. It fails on a kind it does not know and shows it: find what it is for, then turn it off in the profile or add it to `Kind` in `table/tests/pinned_claude.rs`. Codex's keeps those of its resume check in `target/tmp/codex-resume-check/requests`, and prints the folders that hold the others: the five newest of each check stay.

   A run that passes also keeps both files under `target/tmp/pinned-claude-requests/<version>/`. `scripts/compare-claude-requests <old> <new>` prints what differs between two releases' requests: record it. The check fails when a seat's turns ask for another model or effort than `PLAYS_ON` in `table/tests/pinned_claude.rs`. The profile names its model in full and gives its effort, so a release that turns this red no longer takes one of the two as it stands: record what it asked for and tell the owner, who chooses the seats' model and effort, before changing the pin and `PLAYS_ON`. Name a model in full, never by an alias such as `opus`: on 2026-12-22 the alias gave [two seats of one sitting different versions](../what-clients-do-at-a-seat.md#the-versions-the-table-admits).

   Record a kind that did not change too, because comparing two versions never shows it: Claude Code's title call stood in the kept requests of 2.1.351 and 2.1.353 unrecorded, and the owner first heard of a second model from a live run (#152).

   Bring [what each client does at a seat](../what-clients-do-at-a-seat.md) up to date with what the check showed.
4. **Merge it** with a review and a publication record. A pin move is its own pull request from the default branch, merged before the work it unblocks; then merge the default branch into that work. When both clients are past their pins, one implementer moves both on one branch: each move changes `admission.rs`, so `scripts/check-workspace` checks both clients each time, and refuses one still past its pin whose pinned program is gone.
5. **Before the next live run**, the owner checks that the account allows no charges past the plan, as the README's [readiness list](../../README.md#play-a-seat-with-claude-code-or-codex) says. The owner then records it for the new version: `campaign-table --confirm-no-extra-usage <client>`. Then `scripts/check-clients <client>` records the check. That run's report confirms the subscription route.
