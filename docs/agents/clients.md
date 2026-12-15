# Client sources

Check every flag, setting and environment variable in a seat's launch profile (`table/src/admission.rs`) against its client's authoritative sources before relying on it. Changelog mentions and strings in a binary show that a name exists, not what it does.

| Client | Pin | Authoritative sources |
| --- | --- | --- |
| Claude Code | 2.1.346 | Claude Code's documentation: its environment-variable, settings and sessions pages. The `claude-code-guide` subagent reads them. Then the installed package and its changelog. |
| Codex | 0.177.4 | The `openai/codex` source at tag `rust-v0.177.4`, then `codex --help`. |

A setting's documented side effects count as much as its purpose: in Claude Code 2.1.346, `CLAUDE_CODE_SKIP_PROMPT_HISTORY` also turns off session transcripts, and so breaks `--resume`.

After a profile change, encode a negative control run in `pinned_claude.rs` or `codex_live.rs` that strips or reverts the new setting and fails unless the check goes red, then confirm what only the subscription route shows in a live run.

## Moving a pin

The owner keeps each client updated, and the table admits only the pinned version. After an update, the seats, `--readiness` and `scripts/check-clients` refuse that client until its pin moves. `scripts/check-clients` says so before it builds anything. Move the pin before work that changes a launch profile, and before a live run:

1. **Read what changed.** Between the pinned version and the installed one, check each flag, setting and environment variable in the client's launch profile (`table/src/admission.rs`) against the sources above.
2. **Move it.** Change the version in `PINNED` (`table/src/admission.rs`), in the table above, and in each statement of the current pin (`command grep -rn -F -- '<old version>' README.md docs table/src`). A finding measured on the old version keeps its version and date.
3. **Check it.** Run `scripts/check-clients <client> --no-record`. It runs the new version with the launch profile against a stand-in model, spending no quota, and it must pass. A failure means the profile must change for the new version: change it as the rest of this page says.
4. **Merge it** with a review and a publication record.
5. **Before the next live run**, the owner records no charges past the plan for the new version: `campaign-table --confirm-no-extra-usage <client>`. Then `scripts/check-clients <client>` records the check. That run's report confirms the subscription route.
