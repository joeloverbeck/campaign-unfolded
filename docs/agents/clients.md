# Client sources

Check every flag, setting and environment variable in a seat's launch profile (`table/src/admission.rs`) against its client's authoritative sources before relying on it. A changelog mention or a string in a binary shows that a name exists, not what it does.

| Client | Authoritative sources |
| --- | --- |
| Claude Code | Claude Code's documentation: its environment-variable, settings, settings reference, sessions, CLI reference, MCP and authentication pages. Then the installed package and its changelog. |
| Codex | The `openai/codex` source at the pinned version's tag, `rust-v<version>`, then `codex --help`. [What was read there for the profile](codex-profile.md). |

## Moving a pin

The table admits one version of each client, its pin in `PINNED` (`table/src/admission.rs`). The owner keeps each client updated, so a pin falls behind. Move it before a live run, which plays the installed client; other work need not wait for it.

1. **Read what changed** between the two versions for the settings the profile uses, in the sources above. For Codex, also read `tui/src/daemon_startup.rs`: [no check covers what it does](codex-profile.md#no-background-server-read-and-measured-at-01790).
2. **Change the version** in `PINNED` and in each statement and test that names the current pin. A finding measured on an older version keeps its version and date.
3. **Check it** with `scripts/check-clients <client> --no-record`: the real client of the new version, with its launch profile, against a stand-in model, spending no quota. When it fails, change the profile for the new version. Ask the owner before changing the model or effort a seat plays on, and name a model in full, never by an alias.

   When the profile's `auto_recap` or Codex's `tui/src/app/recap.rs` changed, also run the [part that takes half an hour](../what-clients-do-at-a-seat.md#checking-the-codex-profile).
4. **Bring [what each client does at a seat](../what-clients-do-at-a-seat.md) up to date** where the check showed something new, and merge.
5. **Before the next live run**, the owner checks that the account allows no charges past the plan, as the README's [readiness list](../../README.md#play-a-seat-with-claude-code-or-codex) says, and records it for the new version: `campaign-table --confirm-no-extra-usage <client>`. Then `scripts/check-clients <client>` records the check.
