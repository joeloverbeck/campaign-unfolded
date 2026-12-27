# Client sources

A seat's client is started by [`unfolded-client-launch`](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/client-launch/src/lib.rs), which came from this table. The checks before play, the clients' homes, what a session inherits, and every flag, setting and environment variable of the launch profile are there. `table/src/admission.rs` keeps what is the table's: the version, model and effort of each client (`GAME`), the seats' parts, tools and instructions, and the words for what the launcher finds and refuses.

The session plays through [`unfolded-tool-server`](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/tool-server/src/lib.rs), which came from this table too. It speaks MCP to the client, holds a wait, leaves the seat when the client ends and keeps the record of what the session asked and was told. `table/src/bridge.rs` keeps the tools and instructions of each role, the request that each call makes, and every word that a call is answered. `table/src/boundary.rs` keeps the owner's inspection of the record.

The seats' clients run in terminals of the table's own through [`unfolded-client-terminals`](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/client-terminals/src/lib.rs), which came from this table as well. `table/src/clients.rs` keeps the launcher's flags, the seat's launch file and folder, the line that comes before the words to type, and the inspection of a seat as its session first calls the table.

What each client was seen to do, the sources to check a setting against, and why the launch profile is as it is, are in unfolded-tabletop's [Agent clients](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md).

## Checking the clients

`scripts/check-clients [claude|codex|all]` holds the installed clients, at their pins, to [`unfolded-client-check`](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/client-check/src/lib.rs): the table's launch profile, launcher, seat server and running table, against a stand-in model on 127.0.0.1. It spends no quota and uses none of your sign-ins. That package's documentation says what a check shows, what it does not, and which programs it needs. `table/tests/client_check.rs` gives it the table, and judges what the table and its console show.

| | |
| --- | --- |
| **When** | After a pin or a launch profile changes, and before each live run. The launcher plays no client until its record matches the installed version and the current profile. |
| **Needs** | The pinned client, `strace`, tmux, `socat`, `openssl` and `script`. CI has no client, so there the test only says that it was skipped. |
| **Burden** | A minute and a half for a client on 2026-12-27, with the test already built, and no more for both when they run side by side. When it passes there is nothing to read. |

It records each client that passes, unless you give `--no-record`. Its output, in `target/tmp/check-clients/`, holds what each stopped run showed: the client's screen, the console's words and the seat's waits. Each session's requests, `strace` log and screen are in `target/tmp/client-check/`. Read them after a pin move, to bring [Agent clients](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md) up to date.

To look at one part again, name it after the client: `cargo test --locked -p campaign-table --test client_check -- codex sitting`. That records nothing.

Before a live Claude Code seat run, run `/usage` in your own Claude Code and accept the share of the weekly limit that remains. Development agents and Claude Code seats share one weekly limit.

## Moving a pin

The table admits one version of each client, its pin in `GAME` (`table/src/admission.rs`). The owner keeps each client updated, so a pin falls behind. Move it before a live run, which plays the installed client; other work need not wait for it.

1. **Read what changed** between the two versions, as [Agent clients](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md#when-a-client-moves-to-a-new-version) says.
2. **Change the version** in `GAME` and in each statement and test that names the current pin.
3. **Check it** with `scripts/check-clients <client> --no-record`. When it fails because the new version needs another flag, setting or variable, change the profile in unfolded-tabletop first, and move this repository's pins to the merged revision. Ask the owner before changing the model or effort a seat plays on, and name a model in full, never by an alias.

   A changed profile also fails the test that holds it to the text in `table/tests/launch-profiles`. Read the difference, and put the new text there once it is the one you mean.

   When the profile's `auto_recap` or Codex's `tui/src/app/recap.rs` changed, also run the part that takes half an hour: `cargo test --locked -p campaign-table --test client_check -- codex left-alone`.
4. **Bring [Agent clients](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md) up to date** where the check showed something new, and merge.
5. **Before the next live run**, the owner checks that the account allows no charges past the plan, as the README's [readiness list](../../README.md#play-a-seat-with-claude-code-or-codex) says, and records it for the new version: `campaign-table --confirm-no-extra-usage <client>`. Then `scripts/check-clients <client>` records the check.
