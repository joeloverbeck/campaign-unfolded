# Client sources

A seat's client is started by [`unfolded-client-launch`](https://github.com/joeloverbeck/unfolded-tabletop/blob/8a046fc1ce07e153c255f46fcc329cfd6993acfa/client-launch/src/lib.rs), which came from this table. The checks before play, the clients' homes, what a session inherits, and every flag, setting and environment variable of the launch profile are there. `table/src/admission.rs` keeps what is the table's: the version, model and effort of each client (`GAME`), the seats' parts, tools and instructions, and the words for what the launcher finds and refuses. The checks of the real clients are the table's too.

The session plays through [`unfolded-tool-server`](https://github.com/joeloverbeck/unfolded-tabletop/blob/8a046fc1ce07e153c255f46fcc329cfd6993acfa/tool-server/src/lib.rs), which came from this table too. It speaks MCP to the client, holds a wait, leaves the seat when the client ends and keeps the record of what the session asked and was told. `table/src/bridge.rs` keeps the tools and instructions of each role, the request that each call makes, and every word that a call is answered. `table/src/boundary.rs` keeps the owner's inspection of the record.

Check every flag, setting and environment variable in a launch profile against its client's authoritative sources before relying on it. A changelog mention or a string in a binary shows that a name exists, not what it does.

| Client | Authoritative sources |
| --- | --- |
| Claude Code | Claude Code's documentation: its environment-variable, settings, settings reference, sessions, CLI reference, MCP and authentication pages. Then the installed package and its changelog. |
| Codex | The `openai/codex` source at the pinned version's tag, `rust-v<version>`, then `codex --help`. [What was read there for the profile](codex-profile.md). |

## Moving a pin

The table admits one version of each client, its pin in `GAME` (`table/src/admission.rs`). The owner keeps each client updated, so a pin falls behind. Move it before a live run, which plays the installed client; other work need not wait for it.

1. **Read what changed** between the two versions for the settings the profile uses, in the sources above. For Codex, also read `tui/src/daemon_startup.rs`: [no check covers what it does](codex-profile.md#no-background-server-read-and-measured-at-01790).
2. **Change the version** in `GAME` and in each statement and test that names the current pin. A finding measured on an older version keeps its version and date.
3. **Check it** with `scripts/check-clients <client> --no-record`: the real client of the new version, with its launch profile, against a stand-in model, spending no quota. When it fails because the new version needs another flag, setting or variable, change the profile in unfolded-tabletop first, and move this repository's pins to the merged revision. Ask the owner before changing the model or effort a seat plays on, and name a model in full, never by an alias.

   A changed profile also fails the test that holds it to the text in `table/tests/launch-profiles`. Read the difference, and put the new text there once it is the one you mean.

   When the profile's `auto_recap` or Codex's `tui/src/app/recap.rs` changed, also run the [part that takes half an hour](../what-clients-do-at-a-seat.md#checking-the-codex-profile).
4. **Bring [what each client does at a seat](../what-clients-do-at-a-seat.md) up to date** where the check showed something new, and merge.
5. **Before the next live run**, the owner checks that the account allows no charges past the plan, as the README's [readiness list](../../README.md#play-a-seat-with-claude-code-or-codex) says, and records it for the new version: `campaign-table --confirm-no-extra-usage <client>`. Then `scripts/check-clients <client>` records the check.
