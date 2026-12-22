# Live run: a decision pending through 30-minute waits

This is the live evidence for [ticket #15](https://github.com/joeloverbeck/campaign-unfolded/issues/15) and [AC-08](../foundation/acceptance.md) in each subscription client. Run it only under the owner's activation of live trials, since every wake spends the client's quota.

| | |
| --- | --- |
| **Decision** | Whether a client holds a seat's wait for 30 minutes or more, wakes it on the table's events and spends no model call while it waits. #15 is accepted for each client separately. |
| **Why live** | The tests show the table's side with an injected clock and short real waits: an open decision does not change, and only a relevant event ends a wait. Only a real client shows whether its waiting model resumes, and what it spends. |
| **Burden** | Per client, about 2 hours elapsed, setup included, and 20 minutes of the owner's attention: setup, three moves, reading the report. Two sessions play, each woken a few times in each cycle. |
| **Stop** | Stop that client's run at its first failure: a wait that ends with no event, a model turn while a wait is held, a seat that keeps calling after the scene ended, a changed decision, a lost sign-in, a usage limit, or anything that would charge past the plan without your consent. A warning that offers credits or extra usage is not a failure while extra usage is off: decline it, record when it appeared and what it offered, and go on. Record what happened and how far the run got. |

## Set up one client

Run one client at a time, with its own table. `CLIENT` below is `claude` or `codex`.

1. `cargo build --locked -p campaign-table`
2. `scripts/check-clients CLIENT`, the step before any live run. It checks the installed client with the table's launch profile against a stand-in model, spending no quota, and records it only when it passes.
3. `target/debug/campaign-table --readiness`. Fix what it reports, then confirm the account allows no charges past the plan: `target/debug/campaign-table --confirm-no-extra-usage CLIENT`.
4. Before a live Claude Code seat run, run `/usage` in your own Claude Code and accept the share of the weekly limit that remains. Development agents and Claude Code seats share one weekly limit.
5. Start a table of its own, with you as Ilse and the client playing the GM and Garrow:

   ```sh
   target/debug/campaign-table --store ~/.local/share/campaign-unfolded/ac08-CLIENT.sqlite \
     --seat ilse --hand-over gm=CLIENT --hand-over garrow=CLIENT
   ```

6. In two other terminals, start each seat's session with the `campaign-seat --launch` command the table shows, or start both in one with `scripts/seat-windows open --store ~/.local/share/campaign-unfolded/ac08-CLIENT.sqlite`, which runs them in tmux windows and prints how to watch them; see the README's [client section](../../README.md#play-a-seat-with-claude-code-or-codex). A Claude Code seat starts idle, and the launcher shows one short line to type into its window; `scripts/seat-windows` types it for you once the seat is ready. You type it again only after a hand-over to Claude Code or a restart, `--resume` included. Type nothing else into a seat's window: every Claude Code seat's typed lines go to one shared prompt history. A Claude Code seat has no `/exit` or `/quit`; close it with Ctrl-C twice.
7. The GM poses Ilse's first decision. Wait until `/seats` shows both seats `waiting for the table`. Note the decision number and its options.

Keep the machine awake throughout and leave the client windows alone. Note any suspend, network loss or update.

## Three wait/wake cycles

Each cycle leaves Ilse's decision pending at least 30 minutes while both sessions wait. Time each wait from when `/seats` shows both seats `waiting for the table`, and wait at least 31 minutes before the cycle's move. The report counts only waits woken after 30 minutes or more, so a wait timed to the minute could come out a few seconds short and go uncounted.

1. **Speech.** After 31 minutes, check that `/seats` still shows both waiting and that Ilse's decision has the same number and options. Halfway through, type `/seats`: it should wake nobody. Then say something in character. Both seats wake. Let them answer if they choose, one line each under [the floor rule](../../README.md#play-the-original-scene), then wait until both are waiting again. The decision stays open.
2. **First choice.** Once both seats are waiting again, wait 31 more minutes, check again, then `/choose` an option. The GM wakes to narrate, Garrow wakes to hear it, and the GM poses the next decision.
3. **Second choice.** Once both seats are waiting again, wait 31 more minutes, check again, then choose. The GM narrates the end of the scene.

If a wait breaks, the console says so and shows the words or command that resume the session. A session restarted with `--resume` starts idle: type the line the launcher shows into its window, or restart it with `scripts/seat-windows open --resume SEAT --store …`, which types it for you. A broken wait fails that cycle; record it and resume if you continue.

## What to record

After the run, `target/debug/campaign-table --store ~/.local/share/campaign-unfolded/ac08-CLIENT.sqlite --waits` reports every wait and call by client and seat. For each seat it gives the waits held, how many were woken after 30 minutes or more, and the calls made with nothing to act on. Post these on #15, one comment per client:

- Client version, model and effort from `--readiness`, and the model and effort the client showed. Each launch profile pins them: `claude-opus-5-6` at high effort for Claude Code, `gpt-6.2-sol` at high reasoning effort for Codex.
- For each cycle and seat: when the wait started and ended, its length and what woke it, from the report.
- The report's line `Idle calls besides held waits` for each seat. The expected value is `none`.
- The report's line `Calls after the scene ended` for each seat. The expected value is `none` or one call, the one that reads the ending: when the GM narrates the end, the table tells every seat that there is nothing more to wait for, in the GM's answer and in what each other seat's wait returns. More calls than that, which the report flags as `more than the one call that reads the ending`, are a client that kept calling with nothing to act on. They count against spending no idle model call, and they stop that client's run, as under **Stop** above.
- Model turns during each held wait, from the client's own session record. Claude Code keeps one under `clients/claude/projects/` beside the table, in a folder named for the seat's folder, and Codex under `sessions/` in the seat's home, `clients/codex/seats/<table>.<seat>/`. The Claude Code profile of 2026-12-12 kept none, so before the first wait check that each Claude Code seat's record is there; a window that says `Transcript saving is off` stops that client's run. Count only the responses timestamped inside each wait. Keep the records themselves private, and post only the counts.
- Whether Ilse's decision, its options and the scene's history were the same before and after each wait.
- Anything the table or client asked of you, and any interruption.

The table's lines show only the tool calls that reached it. They cannot show a model turn that called no tool, the client's own background requests or retries, a call its MCP server refused before it reached the table, or the provider's metering. The session record covers the first only as far as the client records its turns. Note the account's usage page before and after each wait, as a coarse check. Other use of the account shows there too. Any claim the run cannot check stays unverified in the comment.

A held tool call lasts at most 24 hours, the timeout each seat's profile sets. A wait that reaches it ends in the client, and the report shows that the client stopped waiting.
