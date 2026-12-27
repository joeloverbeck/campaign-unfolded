# The clients at this table's seats

What the table does as Claude Code or Codex plays a seat, and what you decided about it. What each client itself was seen to do, by version, is in unfolded-tabletop's [Agent clients](https://github.com/joeloverbeck/unfolded-tabletop/blob/c46d2cbbdf649a446593e70dca0bfc38504b755d/docs/agents/clients.md), with the settings that came of it: record a new finding there. To start a seat, see the README's [Play a seat with Claude Code or Codex](../README.md#play-a-seat-with-claude-code-or-codex).

## At a usage limit or after a lost sign-in

Once a session runs, the table cannot see its client's usage limit or sign-in, only the session's tool calls. When a client stops at a usage limit or loses its sign-in, those calls stop and the table changes nothing: the seat's decision stays open, and no other session takes the seat.

Nothing can switch to a paid route: the session has no API key or billing variable in its environment, the seats' home allows only a subscription sign-in, and you confirmed that charges past the plan are off.

[The client's own message](https://github.com/joeloverbeck/unfolded-tabletop/blob/c46d2cbbdf649a446593e70dca0bfc38504b755d/docs/agents/clients.md#at-a-usage-limit-or-a-refused-sign-in) about the limit shows in its terminal. When the client ends, the console tells only you that the seat's session has ended, that nothing switched to a paid route if it stopped at a usage limit, that after a lost sign-in you sign the seats' home in again with the command it shows, and the commands to go on with the same session, once the limit resets or once you have signed in, or to start a fresh one. A client still open at its limit keeps the seat; go on in it once the limit resets, or close it.

[`scripts/check-clients`](agents/clients.md#checking-the-clients) shows this at a running table, with each pinned client as a PC seat that has a decision open. It shows that the decision, its options and the history are the same once the client has ended, that the session kept the seat while it stayed open, that no other seat or controller changed, that `--waits` shows the seat no idle call, and that the console said that the session ended and that nothing switched to a paid route, and gave the sign-in command and `--resume`.

## The versions the table admits

The table admits Claude Code 2.1.358 and codex-cli 0.180.0 alone: the versions its launch profiles were checked with, pinned with each profile's model and effort in `GAME` (`table/src/admission.rs`). The Claude Code profile names its model in full, `claude-opus-5-6`, at high effort, as the owner [chose](https://github.com/joeloverbeck/campaign-unfolded/issues/105#issuecomment-7952060200) on 2026-12-22, since [an alias such as `opus` does not hold a seat to one Opus](https://github.com/joeloverbeck/unfolded-tabletop/blob/c46d2cbbdf649a446593e70dca0bfc38504b755d/docs/agents/clients.md#how-a-session-starts).

Each pin's next live run confirms its subscription route. The launcher and `scripts/check-clients` refuse any other version and say to move the pin to it, by the steps in [Moving a pin](agents/clients.md#moving-a-pin).

A confirmation of no charges past the plan holds for the version it was recorded for, and none is recorded for a version the table does not admit.

## The seats' homes

### Every Claude Code seat shares one home

Every Claude Code seat at every table plays from one home, `clients/claude/` beside the table, signed in once, because [homes of their own cannot share one Claude sign-in](https://github.com/joeloverbeck/unfolded-tabletop/blob/c46d2cbbdf649a446593e70dca0bfc38504b755d/docs/agents/clients.md#the-home-that-its-seats-share).

[Your decision of 2026-12-12](https://github.com/joeloverbeck/campaign-unfolded/issues/14#issuecomment-7655640395) keeps that shared home and records a known limitation: a seat's client process can reach the other seats' transcripts in it, and only its tool list stops it, so the model never sees them. [Your decision of 2026-12-13](https://github.com/joeloverbeck/campaign-unfolded/issues/17#issuecomment-7678033281) keeps it, with this limitation, for [#17](https://github.com/joeloverbeck/campaign-unfolded/issues/17)'s private rehearsal.

The seats share one prompt history too, which any seat's window can show. The only line you type into a seat is the launcher's, `Take your seat at the table: call get_context.` or `Return to the table: call get_context.`, which is the same for every seat and says nothing of it. Type nothing else into a seat's window.

### Each Codex seat has a home of its own

Each Codex seat plays from a home of its own, one per table and seat, under `clients/codex/seats/` beside the table, so no Codex seat reaches another seat's conversation. Every one is signed in by your one sign-in: its `auth.json` is a link to `clients/codex/auth.json`, the one `CODEX_HOME=… codex login` writes, kept readable by you alone. `--readiness` refuses a seat's home whose `auth.json` is anything other than that link, and `--inspect` names the seat's Codex home.

A seat keeps its home across hand-overs, so a later Codex controller [can read an earlier one's conversation](https://github.com/joeloverbeck/unfolded-tabletop/blob/c46d2cbbdf649a446593e70dca0bfc38504b755d/docs/agents/clients.md#its-thread-tools-and-a-home-for-each-seat): the same character's view, with what the earlier session said and was told. Nothing of another seat is there. Hand the seat to Claude Code or the stand-in in between and the next Codex controller still finds the last Codex conversation.

### Each session's runtime folder

Each seat's sessions get a runtime folder of their own instead of yours under `/run/user`: `/tmp/seat-` and a short name made from the seat's folder, that only you can open. A launcher killed outright leaves its folder for the system to clear from `/tmp`. A session that starts while the seat's last one is removing the folder waits for the removal, then is refused with `start again`.
