# Client sources

Check every flag, setting and environment variable in a seat's launch profile (`table/src/admission.rs`) against its client's authoritative sources before relying on it. Changelog mentions and strings in a binary show that a name exists, not what it does.

Each client's pin, the one version the table admits, is in `PINNED` (`table/src/admission.rs`).

| Client | Authoritative sources |
| --- | --- |
| Claude Code | Claude Code's documentation: its environment-variable, settings, settings reference, sessions, CLI reference, MCP and authentication pages, which `scripts/compare-claude-versions` fetches. The `claude-code-guide` subagent reads them. Then the installed package and its changelog. |
| Codex | The `openai/codex` source at the pinned version's tag, `rust-v<version>`, then `codex --help`. |

A setting's documented side effects count as much as its purpose: in Claude Code 2.1.346, `CLAUDE_CODE_SKIP_PROMPT_HISTORY` also turns off session transcripts, and so breaks `--resume`. A release can also change what the client does with a flag's value, which no source says: given `--mcp-config` or `--append-system-prompt-file` with a full path and another argument after it, Claude Code 2.1.347 lists every folder from `/` down to that file's. Only the `strace` check against a fake model server showed it, on 2026-12-15. Its control found 2.1.348 still listing those folders, on 2026-12-15, 2.1.349 on 2026-12-16, and 2.1.351, the pin since, on 2026-12-17.

After a profile change, encode a negative control run in `pinned_claude.rs` or `codex_live.rs` that strips or reverts the new setting and fails unless the check goes red, then confirm what only the subscription route shows in a live run.

## Moving a pin

The owner keeps each client updated, so a pin falls behind the installed client. Move it before work that changes a launch profile, and before a live run:

1. **Read what changed.** Between the pinned version and the installed one, check each flag, setting and environment variable in the client's launch profile (`table/src/admission.rs`) against the sources above. For Claude Code, start with `scripts/compare-claude-versions`. It compares the pinned and installed releases' `--help`, the names the table relies on, and the environment variables each release has. For each name on a different number of the program's lines, or found a different number of times, it gives both counts and shows the text around it that one release alone has. A name found as often in both is only split into lines differently, or has other text beside it. It also fetches the documentation pages and the changelog. It lists Claude Code's names that no page mentions, the new release's variables that a page does mention, and the changelog's entries after the old release, up to the new one. Read the sources for what it lists. Compare its list of names no page mentions with the last move's record: a name that has left the list is newly documented, so read what its page says against the profile's use of it. Record what the move rests on beside the earlier moves, in the doc comment at the top of `table/src/admission.rs`:
   - what the script reported, with each name whose counts differ accounted for;
   - the changelog's entries and what they change for a seat;
   - which of the table's names the pages do not mention, and each newly documented one checked against the profile's use;
   - the result of step 3, with its date.
2. **Move it.** Change the version in `PINNED`, and in each statement and test that names the current pin. List them with `git grep -n -o -E '.{0,80}<old version, dots escaped>.{0,80}'`: some lines run to thousands of characters, and this prints the text around each match whole, in every tracked file. A finding measured on the old version keeps its version and date. In a move record, the paragraph's opening line dates the paragraph.
3. **Check it.** Run `scripts/check-clients <client> --no-record`. This is the live check the table's refusal asks for: the real client of the new version, with its launch profile, against a stand-in model, spending no quota. It must pass. A failure means the profile must change for the new version: change it as the rest of this page says.
4. **Merge it** with a review and a publication record. A pin move is its own pull request from the default branch, merged before the work it unblocks; then merge the default branch into that work.
5. **Before the next live run**, the owner checks that the account allows no charges past the plan, as the README's [readiness list](../../README.md#play-a-seat-with-claude-code-or-codex) says. The owner then records it for the new version: `campaign-table --confirm-no-extra-usage <client>`. Then `scripts/check-clients <client>` records the check. That run's report confirms the subscription route.
