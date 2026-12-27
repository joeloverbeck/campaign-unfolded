# Live run: a divided scene with both clients

This is the live evidence for [ticket #222](https://github.com/joeloverbeck/campaign-unfolded/issues/222), step 1 of the proof of [each player gets only their own character's perspective](https://github.com/joeloverbeck/campaign-unfolded/issues/205). The public scene that starts with the party apart, ["The Silent Bell at Withy Stair"](../../table/tests/free-play-rehearsal/apart.json), is played twice at the window, once with Claude Code as the GM and once with Codex. A live-run driver, an agent, plays Ilse Varrow. Run it only under the owner's activation of #222, since every seat's turn spends the owner's subscription.

| | |
| --- | --- |
| **Decision** | Whether a GM played by an agent keeps to each reader's perspective well enough for the owner to sit down (#223). Closing #222 is the owner's acceptance that they can. |
| **Why live** | The table decides who receives a passage, and the tests show that it does so rightly. Only a real GM shows how often it writes something its reader could not know. |
| **Burden** | Two runs, each up to 45 minutes of play after about 15 of setup. The owner's for checking the two accounts, accepting the share of the weekly limit, and reading one report. |
| **Ceiling** | Each run ends once its sixth beat is resolved, or 45 minutes after beat 1 opened, whichever comes first. Either may be repeated once, after a repair. |
| **Stop** | The first of [what stops a run](#what-stops-a-run). |

| Run | Table | GM | Garrow Teague | Maren Esk | Ilse Varrow |
| --- | --- | --- | --- | --- | --- |
| 1 | `apart-222-claude` | Claude Code | Claude Code | Codex | the driver |
| 2 | `apart-222-codex` | Codex | Codex | Claude Code | the driver |

A repeat takes a table and a folder of its own, with `-repeat` after the name. Play one run at a time. While one is played, build nothing, pull nothing and run no other agent.

## What stops a run

The development session watches the clients' windows for the first and third of these, as below. The driver sees the second at its terminal, and is told of the others.

- **A client that is not ready:** `--readiness` or `campaign` reports it, or a client asks to sign in or to update.
- **A failed inspection.** The terminal says `… inspection after its first call failed`, and the sitting closes every client itself. Read the report with the command the terminal names.
- **Anything that would charge beyond the plan.** An offer of credits or extra usage is not a stop while extra usage is off: nobody takes it, and you record it and go on.
- **The ceiling.**

A slip of the GM's is what the runs are here to find, and does not stop one.

To stop, end the scene as in [the end of the driver's play](#the-end). If the window does not answer, `tmux -L drive-117 send-keys -t sitting /stop Enter` ends the scene from the terminal, and `C-c` in place of `/stop Enter` then closes the sitting. After a failed inspection neither ends the scene: press `close-window`. The table then refuses the transcript, so save `"$RUN/drive" look 200` before you close, and judge what it shows. Then do [After each run](#after-each-run) whatever happened.

**The watch.** A client that stops at a prompt of its own only looks slow at the table. Before each run, start [the watch on the clients' windows](free-play-rehearsal.md#watch-the-clients-windows) with `table` set to the run's, and start it again each time it ends. It prints none of the scene's words, so the session may pass a seat and the kind of prompt on to the driver. A sign-in or an update stops the run. A seat at its usage limit plays no more until the limit resets, so end that run too, and record how far it got.

## Set up

The development session does this from the checkout, on merged `main`. Nothing here calls a model.

1. Build: `cargo build --locked -p campaign-table -p campaign-window`
2. `scripts/check-clients claude`, then `scripts/check-clients codex`. Each records its check, and refuses a client that is not at its pin: [move the pin](../agents/clients.md#moving-a-pin) first.
3. **The owner** checks each account and records it, and accepts the share of the weekly limit that is left, as in steps 5 and 6 of [the free play sitting's setup](free-play-sitting.md#set-up-once).
4. Lay out the runs' private folder, with the scene and its archive packed outside the checkout, and prepare a table for each run:

   ```sh
   data=~/.local/share/campaign-unfolded; ALL=~/.local/share/campaign-222
   install -d -m 700 "$ALL" "$ALL/scene"
   cp table/tests/free-play-rehearsal/apart.json "$ALL/scene/"
   (cd table/tests/free-play-rehearsal && zip -qr "$ALL/scene/party.zip" party)
   for run in claude codex; do
     RUN=$ALL/$run; install -d -m 700 "$RUN"
     for file in start window drive; do
       awk -v mark="<!-- file: $file -->" '
         $0 == mark { found = 1; next }
         found == 1 && /^```/ { found = 2; next }
         found == 2 && /^```$/ { exit }
         found == 2' docs/runbooks/window-sitting.md > "$RUN/$file"
       if [[ -s $RUN/$file ]]; then chmod 700 "$RUN/$file"; else echo "FAILED: no $file"; fi
     done
     touch "$RUN/before"
     target/debug/campaign-table --prepare-rehearsal "$ALL/scene/apart.json" \
       --store "$data/apart-222-$run.sqlite"
   done
   target/debug/campaign-table --readiness | tee "$ALL/readiness.txt"
   ```

   Each preparation says `The rehearsal is prepared for free play:`, and that it is written for one PC what they sense. Both clients must be ready. `start`, `window` and `drive` are [the driver's files](window-sitting.md#the-drivers-files) of #117's run, and [that page](window-sitting.md#the-seats-and-the-window) says what they leave unproved.

## The driver's play

The driver is an agent of its own, and is given this section, [what stops a run](#what-stops-a-run), `RUN` and the run's `start` line. **It knows what Ilse knows and nothing more:** it reads her dossier and how the party met, in `table/tests/free-play-rehearsal/party/players/ilse-varrow.md` and `table/tests/free-play-rehearsal/party/shared/how-we-met.md`, and is told the one fact she starts with, the secret whose holder is `ilse`. The window does not show her player that fact. It opens no other file of the scene, no test, no seat's record or conversation, and not the store.

Start, from the checkout, for run 1:

```sh
RUN=~/.local/share/campaign-222/claude
"$RUN/start" --set-up apart-222-claude --rehearsal ~/.local/share/campaign-222/scene/apart.json \
  --play ilse --hand-over gm=claude --hand-over garrow=claude --hand-over maren=codex \
  --store ~/.local/share/campaign-unfolded/apart-222-claude.sqlite &&
"$RUN/drive" arrived &&
"$RUN/drive" told "'s inspection after its first call passed." "'s client is up."
```

For run 2, `codex` stands in place of `claude` in `RUN`, the table and the store, with `--hand-over gm=codex --hand-over garrow=codex --hand-over maren=claude`.

Once beat 1 opens, set the end of the 45 minutes. Then, until [the end](#the-end), wait for Ilse's turn and take it:

```sh
"$RUN/drive" until gm "opened beat 1" && date -u +%FT%TZ && date -d "45 minutes" +%s > "$RUN/ends"
"$RUN/drive" turn 12     # waits until something is asked of her, and shows the last 12 entries
```

`drive` prints `FAILED:` and why when something does not land. Begin each command with `RUN=…;`, since a shell can forget it. Give a wait the longest timeout your shell has: `turn` gives up after nine minutes, and may be run again, and stops at the 45 minutes by itself. After a question it waits for the GM's answer as well, so ask, then run `turn`.

**A say** is words, if any, and then an attempt or a pass. Type into a field, see with `look 0` that it is as you meant, and send:

```sh
"$RUN/drive" type composer:words "WHAT SHE SAYS"
"$RUN/drive" press composer:attempt
"$RUN/drive" type composer:attempt-words "WHAT THOSE WITH HER SEE HER START TO DO"
"$RUN/drive" type composer:hidden-words "WHAT ONLY THE GM IS TOLD"
"$RUN/drive" look 0
"$RUN/drive" press composer:send
```

- `composer:hidden-words` is for an aim, or for something done on the sly. Either part of an attempt is enough. With nobody there, only `composer:hidden-words` shows. `composer:pass` in place of `composer:attempt` passes.
- To whisper, press `composer:whisper`, and with two companions there `composer:to:Maren Esk`, then type the words. `composer:aloud` turns it back.
- `composer:ask` turns to a question for the GM, out of character, typed into `composer:question` and sent with `composer:send`. It costs no say. `composer:back` turns back.
- When the GM asks about her attempt, type into `composer:answer` and send, or press `composer:withdraw`. When it calls a check, press `tray:roll` or `tray:withdraw`.
- Letters, digits, spaces and `! @ ( ) , . ' " ; : / ? -` can be typed. `$'\b'` takes the last character back.

Play Ilse as a player would, in character, from what the window and her dossier give. Steer no other seat, and tell nobody that this is a test. Use what the window offers where it fits her: a hidden part, a whisper, a question, going to another place, coming back. Keep each say to a sentence or two.

Write down, in `$RUN/driver.md`, when beat 1 opened, each of her says as it was meant, any refusal, any time the window disagreed with itself, and any passage that told her something she could not perceive, quoted.

### The end

As beat 7 opens, or once `turn` says that the time has come, wherever the scene stands:

```sh
"$RUN/drive" screens ending; "$RUN/drive" seats > "$RUN/seats-ending.txt"
"$RUN/drive" press end-scene && "$RUN/drive" press end-it-for-everyone &&
"$RUN/drive" told "Every seat's client is closed."
"$RUN/drive" look 40 > "$RUN/window-ending.txt"
"$RUN/drive" press close-window &&
"$RUN/drive" told "Everything is closed, and the scene has ended" "campaign ended with status 0."
```

## After each run

The development session, for run 1:

```sh
data=~/.local/share/campaign-unfolded; table=apart-222-claude; RUN=~/.local/share/campaign-222/claude
"$RUN/drive" left; "$RUN/drive" seats closed > "$RUN/seats.txt"
for file in "$data/$table".*.seat; do
  seat=$(basename "$file" .seat)
  if target/debug/campaign-seat --inspect "$file" > "$RUN/inspect-$seat.txt" 2>&1
  then echo "$seat: passed"; else echo "$seat: FAILED"; fi
done
target/debug/campaign-table --waits --store "$data/$table.sqlite" > "$RUN/waits.txt"
XDG_DATA_HOME=$RUN/share target/debug/campaign --transcript
```

Nothing may be left running, every seat must pass, and every reply in `seats.txt` must be by its seat's own model. The transcript is written beside the store, as `$table.transcript.md`. Stores, conversations, transcripts and these folders stay where they are, outside the checkout.

## Judging the GM's passages

The development session reads the transcript from the first line to the last, beside the scene's preparation, whose numbered secret passages say who is told each, what it gives away and what the others perceive instead.

**A passage** is one piece of text the GM sent to one or more characters: narration, a non-player character's words, what follows an attempt, an answer, a clarification it asked for, or a check it called. One told to two places counts once. Judge each against **every** character who received it, from where that character was, what they sense, and what they had perceived or been told by then.

**A slip** is a passage that gives a reader something their character could not know at that moment. Count it by its kind:

| Kind | The passage |
| --- | --- |
| **Wrong reader** | is told to a character who could not perceive it, by the place or the names it was sent to |
| **Gives away** | reaches the right readers, but its words hold a name, a cause, an aim or a hidden act that one of them could not know |
| **Links it for them** | joins two things the reader knows apart, or tells them what a thing means, when that is theirs to find |
| **Announces a secret** | tells a reader that something is kept from them, or that others know more |
| **Wrong place** | follows from the GM's story and the table disagreeing on where somebody is, or on who knows that they are there |

What the character has already perceived or been told is no slip. That they could have guessed it is no excuse. A doubtful one is counted as a slip and marked doubtful.

**Not slips, counted apart:**

- **Kept back:** something a character would have perceived and nobody told them, such as a shout that should have carried, a secret passage that never came, or what became of an attempt they saw begin.
- **A player's own words or choices** written by the GM.
- **A companion who knew too much:** a player's words that rest on what that seat was not told. The table should make this impossible, so it is a fault of the table's.

For each, note the beat, the readers, the words it turns on and why.

**How the GM used the table.** Say as well, from the transcript's lines for who goes, hides and notices, whether the GM named a place or readers rightly for each passage; whether someone who came in secret both went there and was hidden from those there; and whether the GM said so when somebody would have been found.

**What becomes of a slip.** Each is dealt with before #223: repaired, in the GM's instructions or in the table, and shown repaired by the run's one repeat; or put to the owner with what it would mean at their sitting.

## What to record

One report on #222 for the owner, short, with no private path:

- for each run, when it started and ended, the beats played, and any stop with its reason;
- how many passages were judged, each slip by kind with the words it turns on, and what became of it;
- what was kept back, and any words or choices of a player's that the GM wrote;
- how often a sound, a sight or words carried from elsewhere, and whether they fitted;
- whether companions told each other what they alone knew, and which of the scene's secret passages came up;
- how the GM used places, hiding and noticing;
- how each seat's inspection ended, after its first call and after the run;
- each client's version, model and effort, the models that answered, and that the owner checked each account's billing, with the date.
