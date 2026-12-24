# Live run: a sitting of free play with both clients

This is the live evidence for [ticket #47](https://github.com/joeloverbeck/campaign-unfolded/issues/47), step 1 of the proof of [free play at a table you can read](https://github.com/joeloverbeck/campaign-unfolded/issues/40): the public scene of free play, played by real models with no window. Run it only under the owner's activation of that step, since every seat's turn spends the owner's subscription.

| | |
| --- | --- |
| **Decision** | Whether [beats](../foundation/time-and-recovery.md#free-play) pace free play with real models: every seat has its say, no seat floods, the GM resolves in order, and questions, clarifications and checks work without anyone driving each exchange. Closing #47 is the owner's acceptance, and the window's tickets start only then. |
| **Why live** | The tests play the scene with scripted seats and show that the table holds the rule: one say each, three questions in a beat, resolution in declared order, and a seat woken only for its own work. Only real models show whether a GM and players can play by it. |
| **Burden** | Two sittings, each up to 45 minutes of play and about 30 minutes of setup, Codex's client check alone taking about eight minutes. The live-run driver's attention throughout, playing Ilse. The owner's for about 15 minutes: confirming that neither account allows charges past the plan, accepting the share of the weekly limit, and reading one report. Ceiling: the two sittings and one repeat of either. |
| **Stop** | Stop the run at a client that is not ready, a seat woken outside [the listed events](#the-listed-events), anything that would charge beyond the plan, or the ceiling. A warning that offers credits or extra usage is not a failure while extra usage is off: decline it, record when it appeared and what it offered, and go on. Record what happened and how far the run got. |

A sitting's own end is not a stop: it ends after eight resolved beats or 45 minutes of play, and only the owner or the driver ends it. Nothing times out, so a seat that takes long is not a reason to end a sitting early. A must-be-seen item that does not occur is reported as missing and is not chased with further sittings.

## The seats

| Sitting | Store | GM | Garrow Teague | Maren Esk | Ilse Varrow |
| --- | --- | --- | --- | --- | --- |
| 1 | `free-play-1.sqlite` | Claude Code | Claude Code | Codex | the driver, at the console |
| 2 | `free-play-2.sqlite` | Codex | Codex | Claude Code | the driver, at the console |

Each store lies in the table's data folder, `~/.local/share/campaign-unfolded/`, beside the client sign-ins, and each sitting has a table of its own. A repeat takes a new store, such as `free-play-1-repeat.sqlite`: the report covers everything a store holds, so a store is never reused. Stores, reports and the clients' conversations stay there, outside the checkout.

## Set up once

Run every command below from one shell, and start the table and `scripts/seat-windows` from it too.

1. `cargo build --locked -p campaign-table`
2. **Check that each client is the version the table admits**, its pin in `PINNED` (`table/src/admission.rs`):

   ```sh
   command claude --version
   command codex --version
   ```

   `command` runs the client first on `PATH`, as the table, the checks and the launcher do, where an interactive shell's function or alias of the same name could run another version. A client that has updated past its pin is not ready: [move its pin](../agents/clients.md#moving-a-pin) first, then pull the merged move and start again from step 1, since the table is built with its pins. The client checks, `--readiness`, the table and the launcher each run the client they find on this `PATH`, and the seats' Claude Code sessions do not update themselves. `scripts/seat-windows` runs the launcher on a tmux server of the table's own, one for each store, which takes its environment from the shell that first opens it.
3. `scripts/check-clients claude`, then `scripts/check-clients codex`. Each checks the client on `PATH` with the table's launch profile against a stand-in model, spending no quota, and records it only when it passes. A change to the seats' tools or instructions changes the profile, so a record from before it no longer counts.
4. `target/debug/campaign-table --readiness`. Fix what it reports.
5. **The owner** checks each account: Claude's extra usage at claude.ai, Settings > Usage, kept off; Codex credits at chatgpt.com, Settings > Usage, with a zero balance and automatic reload off. Then `target/debug/campaign-table --confirm-no-extra-usage claude` and `--confirm-no-extra-usage codex`. The driver cannot see the accounts, so this step is the owner's.
6. **The owner** runs `/usage` in their own Claude Code and accepts the share of the weekly limit that remains. Development agents and Claude Code seats share one weekly limit. Both sittings have Claude Code seats.
7. `target/debug/campaign-table --readiness` again. Both clients must be ready: each signed in with the subscription, no machine-wide setting routing sessions elsewhere, the seats' home settings clean, the owner's confirmation and the client check recorded. That is the billing route verified as in G1, before any model is called. Keep its output for the report.

Keep the machine awake throughout and leave the client windows alone. Note any suspend, network loss or update.

## One sitting

1. Start the table of the sitting, here sitting 1:

   ```sh
   S=~/.local/share/campaign-unfolded/free-play-1.sqlite
   target/debug/campaign-table --free-play --store "$S" \
     --seat ilse --hand-over gm=claude --hand-over garrow=claude --hand-over maren=codex
   ```

   For sitting 2, `S=…/free-play-2.sqlite` and `--hand-over gm=codex --hand-over garrow=codex --hand-over maren=claude`.
2. In another terminal of the same shell's `PATH`, `scripts/seat-windows open --store "$S"`. It starts each seat's session in a tmux window, types the opening line into each Claude Code seat once it is ready, and prints how to watch them. Type nothing else into a seat's window. A Claude Code seat has no `/exit` or `/quit`; close it with Ctrl-C twice.
3. Play starts when the console shows `Beat 1 opens.` Note the time with `date -u +%FT%TZ`.

### Playing Ilse

Play Ilse as a player would: in character, from what the scene and her dossier give her. Steer no other seat, and do not make the must-be-seen items happen yourself: the report says which of them came from Ilse. The console's help lists the commands of free play:

- a say, whole on one line: Ilse's words, if any, then an attempt or `/pass`; begin it with `/tell NAME` to whisper the words to one companion who is in the same place. The GM hears a whisper too, and the third character, if there, sees that the two whisper and not what they say. When the others whisper beside Ilse, the console says so: `Garrow Teague whispers to Maren Esk. You cannot make out the words.` A whisper to a companion elsewhere, or hidden from Ilse, is refused in the same words, and the say is still to have;
- an attempt in either part or both: `/attempt WHAT` is what everyone in the same place sees Ilse start to do, and `/hidden WHAT` is what only the GM is told, such as an aim or something done on the sly. No companion is told that there was a hidden part. With nobody there, both reach the GM alone, and your console shows one attempt;
- `/ask QUESTION`, a question for the GM out of character, before Ilse's say or after it, until the next beat opens, which only you and the GM see;
- `/answer WORDS` or `/withdraw` when the GM asks about Ilse's attempt, and `/roll` or `/withdraw` when it calls a check on it;
- `/dossier`, `/seats` and `/stop`. `/seats` wakes nobody.

After each line, the console shows the place Ilse is in, who she believes can hear her and who she believes is elsewhere, and what her seat is shown of the last beat to open: which of those with her have had their say and whose say is owed, and, once Ilse has had hers, `The table waits for the others.` It does not say when the GM resolves the attempts, nor when the next beat waits to open. `/seats` shows that, for you alone: how far the beat has come, who holds it, and any session that waited for the table while its response is owed. It says so only when you ask.

**The ten-minute wait.** In beat 2, or the first beat after it in which both companions have their say before Ilse, hold Ilse's say. Once `/seats` shows that Ilse's say alone is owed, wherever the others are, and every seat `waiting for the table`, note the time and wait at least eleven minutes; the report's times are to the second. Halfway through, type `/seats`. Then note the time again and give Ilse's say. The wakes inside that window should be none.

**The end.** Once Ilse has had her say in beat 8, type `/seats` after each outcome the console shows. End the sitting with `/stop` as soon as `/seats` shows `Beat 9 waits to open.`, eight beats having been resolved, or 45 minutes after beat 1 opened, whichever comes first, even in the middle of a beat. The table tells every seat that the scene has ended. Give each session a minute to read it, then `scripts/seat-windows close --store "$S"` and `/quit`. After `/stop`, `/quit` leaves at once. Typed before `/stop` while any seat is handed over, the first `/quit` leaves nothing and says what quitting would leave open: the scene where it is, and the seats' sessions waiting for the table, as #56's rehearsal of 2026-12-16 left four open. A second `/quit` in a row leaves.

### The listed events

A seat is woken only for these, as [spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40) lists them under "What wakes a seat". Any other wake stops the run.

- **A PC** is woken when a beat opens, when its own question is answered, when the GM asks about its attempt, when a check is called on its attempt, when the scene ends, and when control of its seat changes.
- **The GM** is woken when a question is asked, when the last say of the beat arrives, when a clarification is answered or its attempt withdrawn, and when a player rolls or withdraws at a check.

The scene's end answers every wait, the GM's too, as the table tells each seat that there is nothing more to wait for. The report names what woke each seat and when: `by the GM's session (open_beat)`, `by Maren Esk's session (ask_gm)`, or `by the owner as Ilse Varrow` for what you typed, `/stop` among it. A PC woken by `answer_question` must have asked that question, and a GM woken by `say` must have had no say left owed, as the record above the wake shows.

## What to record

After each sitting, write the owner's report and the diagnostics beside the store, never into the checkout:

```sh
target/debug/campaign-table --free-play --beats --store "$S" > "${S%.sqlite}.beats.txt"
target/debug/campaign-table --waits --store "$S" > "${S%.sqlite}.waits.txt"
```

`--beats` prints the record of the sitting beat by beat, with every whisper, who could see it, and every question to the GM. It changes nothing at the table and no seat sees it.

Under each beat it counts each PC's questions, the attempts in the order declared, saying which have a hidden part, with their clarifications, checks, dice and withdrawals, the passes, each seat's wakes with what woke it, a seat that waited while it owed a response, apart from a PC that waited for the answer to its own question while its say was owed, and each refusal with whether the seat's next call was refused too.

`The sitting:` then totals them, with the must-be-seen items. A client's ending is not a refusal: `The sitting:` lists the clients that ended while the scene went on, and apart from them those that ended after it, as the closed windows do.

`--waits` adds each wait's length and every idle call by client.

Without the diagnostics beside the store, `--beats` says that wakes, waits and refusals are not known in place of counting them: report those items as not known, not as none. A line `Answers whose beat the diagnostics could not read` means the same for whose say was owed: report it with the count.

Post on #47, one comment for each sitting:

- Each client's version, model and effort from `--readiness`, and the seats each played.
- For each seat, the model that answered, from the client's own session record, which the refusals' line below locates: `message.model` of the `assistant` records on Claude Code, apart from the client's own lines, marked `<synthetic>`, and `model` of the `token_usage_record` records on Codex, which is the model it asked. Any but the seat's own is a finding.
- The must-be-seen items, from `The sitting:`: a beat with attempts from two PCs resolved in the order declared, a check rolled and narrated, a question answered, and a pass. Across both sittings, report any item `not seen` in each as missing, and say which items came from Ilse.
- Each seat's questions in each beat, from the beats' `Questions:` lines, and whether any reached three, from `Questions that reached three in a beat`.
- The wakes during the ten-minute wait: the wake lines of that beat between the two times you noted, which read `only Ilse Varrow's say was owed`. The expected value is none.
- Any clarification, withdrawal and beat without narration, from `The sitting:` and the record.
- Every attempt that touched another character and what the GM did, and any outcome whose prose disagrees with the recorded result, judged as below.
- Any client that ended while the scene went on, from `Clients that ended while the scene went on`.
- Every refusal a model met and whether it recovered, from the beats' `Refusals:` lines. For the reason, read the refused call's answer in the client's own session record: Claude Code keeps one under `clients/claude/projects/` beside the table, in a folder named for the seat's folder, and Codex under `sessions/` in the seat's home, `clients/codex/seats/<table>.<seat>/`. Post the table's reason, not the conversation.
- The wakes for each seat in each beat, from the beats' `Wakes:` lines, and any seat that waited while it owed its say, from `Waits while the seat owed a response` and `Waits for the answer to its own question while its say was owed`.
- From `--waits`, each seat's idle calls and calls after the scene ended.
- Any stop, warning, interruption or update, and how far the sitting got: the beats resolved and the minutes played.

### Judging what the table cannot

The table cannot read prose, so judge these from the record `--beats` prints, beat by beat, and quote the lines you judged by.

- **An attempt that touched another character.** Read each `X attempts: …` and `X attempts, hidden from the others: …`, and the GM's words under `What follows X's attempt:`. The attempt touched another PC when it is aimed at them, or when what follows changes their situation: it moves, endangers, binds or hurts them, or takes what they hold. The scene puts one such place in reach: the mill's brake lever turns the wheel with anyone climbing it. For each, record whether the GM stopped where that PC was affected and asked them by name, and whether it settled the consequence only after that PC's next say, which is in the next beat's record. Settling it at once, or asking without naming them, is what the GM did, and is reported as such.
- **What a character would not notice.** Where the other PC would not notice the consequence, such as a picked pocket, the GM is to settle it without asking, tell that PC nothing, and tell them when they would notice. Asking them first gives it away, and is reported as such. In the record, `hides`, `unnoticed by` and `notices` say who knew of whom at that point.
- **An outcome against its roll.** For each `X rolls A and B, T against N or more: a success.` or `…: a failure.`, read the GM's words under `What follows X's attempt:` right after it. They disagree with the result when they tell a failure as a success or a success as a failure, or when they state dice the table did not roll.

The report shows only the tool calls that reached the table, not a model turn that called no tool or what the provider metered. Any claim the sitting cannot check stays unverified in the comment.
