# Client sources

Check every flag, setting and environment variable in a seat's launch profile (`table/src/admission.rs`) against its client's authoritative sources before relying on it. Changelog mentions and strings in a binary show that a name exists, not what it does.

| Client | Pin | Authoritative sources |
| --- | --- | --- |
| Claude Code | 2.1.346 | Claude Code's documentation: its environment-variable, settings and sessions pages. The `claude-code-guide` subagent reads them. Then the installed package and its changelog. |
| Codex | 0.177.4 | The `openai/codex` source at tag `rust-v0.177.4`, then `codex --help`. |

A setting's documented side effects count as much as its purpose: in Claude Code 2.1.346, `CLAUDE_CODE_SKIP_PROMPT_HISTORY` also turns off session transcripts, and so breaks `--resume`.

After a profile change, encode a negative control run in `pinned_claude.rs` or `codex_live.rs` that strips or reverts the new setting and fails unless the check goes red, then confirm what only the subscription route shows in a live run.
