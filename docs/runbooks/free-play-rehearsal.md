# Live run: a private sitting at the window

This is the procedure for a private sitting: the owner plays one of their four PCs in a new private situation, started with [the one command](../../README.md#sit-at-the-window-with-one-command), and agent seats play the GM and the other three. The owner plays, and an agent does the rest. Run it only under the owner's activation of the ticket that asks for it, since every seat's turn spends the owner's subscription.

[#118](https://github.com/joeloverbeck/campaign-unfolded/issues/118) was played by it on 2026-12-22, as [its report](https://github.com/joeloverbeck/campaign-unfolded/issues/118#issuecomment-7960061257) says. It was written for [#56](https://github.com/joeloverbeck/campaign-unfolded/issues/56), whose rehearsal of 2026-12-16 was played with a console beside the window. The tests still play that way, and only a rehearsal that uses it needs [its section](#the-older-route-from-the-console).

| | |
| --- | --- |
| **Decision** | What the ticket asks the owner to judge. #118 asked whether this is how they want to sit down, keep track, leave and return. |
| **Why live** | The tests play the public sample with stand-in clients, and [#117's run](window-sitting.md) showed that both real clients start, continue and close this way. Only the owner, playing an adventurer they wrote, can judge it. |
| **Burden** | The owner's ceiling, which the ticket names. #118's was about 90 minutes at the window, both parts of the sitting together. A rerun after a repair is a new activation. |
| **Stop** | The first of [what stops the run](#what-stops-the-run). |

Each sitting has a table of its own, named for its ticket, such as `sitting-118`. Its store is the one that name gives, `~/.local/share/campaign-unfolded/sitting-118.sqlite` for that one, with the journal, the drafts and the seats' records beside it. It has a history of its own: the expedition's authored opening stays unused, and no event reaches campaign history. The archive, the situation file, the store and every record stay outside the checkout, and the table refuses an archive, a situation or a store inside it.

## The owner's steps

The agent hands over each step on its own, when it is due, with the capitals filled in: `CHECKOUT` and `SITUATION` by their full paths, `TABLE` by the table's name, `QUESTION` by what the ticket asks them to judge, `CEILING` by the time it allows, `MINE` by the seat of the owner's character, and each `OTHER` and `CLIENT` by another character's seat and `claude` or `codex`. In #56 one long hand-over buried how to stop, and four sessions stayed open.

### 1. Agree, and check the accounts

*Before the sitting, once both client checks have passed.*

> A Claude Code seat is given your private party material, and since 2.1.354 Claude Code's changelog says that its default Opus requires data retention. As [in your earlier rehearsals](https://github.com/joeloverbeck/campaign-unfolded/issues/17#issuecomment-7678033281), these seats share one client home, and only their tool list keeps one seat's model from another's transcripts. Say so if either changes your mind.
>
> Check that neither account can charge past the plan. At claude.ai, Settings > Usage: extra usage off. At chatgpt.com, Settings > Usage: a zero balance, and automatic reload off. Then record it for the two versions:
>
> ```sh
> cd CHECKOUT
> target/debug/campaign-table --confirm-no-extra-usage claude
> target/debug/campaign-table --confirm-no-extra-usage codex
> ```
>
> Run `/usage` in your own Claude Code, and say whether you accept spending from the weekly share that is left. The Claude Code seats and the development agents share it.

### Read what each character senses

*Before step 2, once the agent has [written it](#prepare-privately). Fill in `RECORD` by its full path, and make the first line a link to the document.*

> RECORD/senses.md
>
> ```sh
> xdg-open 'RECORD/senses.md'
> ```
>
> This is private. It holds the situation's framing, and what I wrote from your dossiers of what each of your characters senses beyond the ordinary, or short of it. The GM's seat is given those texts to judge what each character perceives, and no other seat is. Correct them in the document, or tell me what to change. Nobody plays before you have said that they are right.

### 2. Choose who plays

*Once the situation is prepared, with its framing and the characters' names.*

> Which character do you play? And who plays the GM and each of the other three, Claude Code or Codex?

### 3. Start

*When they are ready to sit down.*

> In a terminal on your desktop:
>
> ```sh
> cd CHECKOUT
> target/debug/campaign --set-up TABLE --rehearsal SITUATION --play MINE \
>   --hand-over gm=CLIENT --hand-over OTHER=CLIENT --hand-over OTHER=CLIENT --hand-over OTHER=CLIENT
> ```
>
> The window opens full screen, and you can write at once. The panel at the upper right names each seat still on its way. Leave the terminal open.
>
> Leave once, about halfway, and come back. The whole is about CEILING.

### 4. Keep notes

*With step 3, as a message of its own.*

> Your journal is on the left, and only you see it. Drag over words and press **Keep these words**, or point at an entry and press **Keep**. Ctrl+N starts a note of your own.

### 5. Leave partway

*With step 3, as a message of its own.*

> Press **Leave for now** in the panel at the upper right, at any moment. The terminal says `Everything is saved and closed`. Then tell me.

### 6. Come back

*Once the agent has looked at what the first part left.*

> ```sh
> cd CHECKOUT
> target/debug/campaign
> ```

### 7. End the scene

*When they come back, as a message of its own, and again when they say that they are finishing.*

> Press **End the scene** in the panel, then **End it for everyone**. The seats read the ending and close by themselves, in a minute at most. Read on and write notes as long as you like, then press **Close the window**. The terminal says `Everything is closed, and the scene has ended`.

### 8. Judge

*After the sitting.*

> QUESTION Write your judgement down privately, and tell me only what you want on the ticket. Closing it is your acceptance.

### 9. Read the whole scene

*After they have judged, and only if they want it: it shows everything their character missed, also what a later scene may turn on.*

> The window showed you only what your character perceived. To read everything that happened, also where your character was not:
>
> ```sh
> cd CHECKOUT
> target/debug/campaign --transcript
> ```
>
> It prints where the document is. It shows everything your character missed, so leave it if you would rather not know. Only you can read the file, and it refuses until the scene has ended.

### If something goes wrong

*Only when it does.*

> - **The panel says a seat is empty:** press **Bring back**. If it does not come back, press **Leave for now** and give me the terminal's last lines.
> - **The window says `The sitting has stopped`:** press **Close the window** and tell me. Every seat's client is closed already.
> - **You read something from the expedition's opening, or something a character could not know:** press **Leave for now** and tell me.

## What stops the run

Stop at the first of these, at any point. Record privately what happened and how far the run got. A rerun after a repair needs a new activation and a table of its own.

- **A refused preparation.** `--prepare-rehearsal` refuses a situation it cannot play, and `campaign` refuses a missing archive, or an archive or situation changed since preparation. A refusal names positions, counts and paths, never the party's words. Fix what the situation file can fix and prepare again. A refusal you cannot fix there stops the run.
- **A client that is not ready.** `--readiness`, `campaign` or the launcher reports it, or a client asks to sign in or to update during the run, which [the watch](#watch-the-clients-windows) shows.
- **A seat on another model** than `readiness.txt` gives it, or a Claude Code seat at another effort, which [Which models answered](#which-models-answered) shows within minutes of the start. It cannot show a Codex seat's effort. Ask the owner to press **Leave for now**.
- **Anything of another seat's dossier, or of the archive's `gm` folder, in a seat's context,** apart from what the situation gives the GM's seat of what each character senses. Each seat is inspected once its session has first called the table. In a sitting, a failed inspection closes every client and the window says that the sitting has stopped. With `scripts/seat-windows`, `open` prints that the inspection failed, and you stop the run yourself. Inspect each seat again [after the run](#after-the-run). An inspection also finds what the table told other seats and not this one. It finds only passages of eight words or more, word for word, so a retelling in other words is not found: stop as well when someone reads one.
- **The expedition's opening anywhere:** in the situation file, at the window or in the record. No seat is given the archive's `gm` folder, or any shared document `common` does not name. The inspection finds a passage of the `gm` folder, but not one of the `shared` folder, and only the owner can recognise the opening retold.
- **Anything that would charge beyond the plan:** extra usage turned on, a credit balance or automatic reload, or a client that offers to charge to go on. An offer is not a stop while extra usage is off: nobody takes it, and you record which seat had one and when, and go on.
- **The ceiling.** Hand over [step 7](#7-end-the-scene).

## Before the sitting

These are the agent's, from the checkout, on merged `main`, once the ticket's own work is merged. Begin each command and script below with these, since an agent's shell can forget them, with the ticket's number for `NUMBER`. A rerun adds a letter, as in `sitting-118b`, for a table of its own:

```sh
table=sitting-NUMBER data=~/.local/share/campaign-unfolded; RECORD=~/.local/share/campaign-$table
SITUATION=$data/rehearsal/$table.json
```

### Make both clients ready

1. Make the run's private folder, and build:

   ```sh
   install -d -m 700 "$RECORD" && touch "$RECORD/before"
   cargo build --locked -p campaign-table -p campaign-window
   ```
2. `scripts/check-clients claude`, then `scripts/check-clients codex`. Each records its check only when it passes against a stand-in model, spending no quota, and refuses a client that is not at its pin: [move the pin](../agents/clients.md#moving-a-pin), pull the merged move and start again.
3. Hand over [the owner's step 1](#1-agree-and-check-the-accounts). The agent cannot see the accounts.
4. Both clients must be ready. Keep the output, which holds each client's version, model and effort:

   ```sh
   target/debug/campaign-table --readiness | tee "$RECORD/readiness.txt"
   ```

### Prepare privately

1. Run the [party archive inventory](../foundation/private-data.md#inspecting-a-private-party-archive) on the archive the owner designates. It must pass.
2. Write the situation file in free play's form, readable only by the owner (`chmod 600`), at `$SITUATION`. Choose a new situation, neither an earlier sitting's nor one the speech samples answer. The owner sees its framing and what it says that each character senses, and nothing else of it. Its shape, with placeholders:

   ```json
   {
     "id": "SHORT-ID",
     "title": "TITLE",
     "archive": "/path/to/party.zip",
     "framing": "What the GM sets before the party.",
     "common": ["SHARED-DOCUMENT.md"],
     "pcs": [
       {
         "seat": "pc1",
         "name": "FULL NAME",
         "dossier": "DOSSIER.md",
         "quick_guide": "SECTION TITLE",
         "sheet": "Character sheet",
         "relationships": "SECTION TITLE",
         "voice": "SECTION TITLE",
         "samples": ["SAMPLE TITLE"],
         "senses": "What they sense beyond the ordinary, or short of it."
       }
     ],
     "preparation": [
       "Where each character starts: PLACE for whom, together or apart.",
       "What a non-player character wants, and what they will and will not say.",
       "What is true that the party does not know yet.",
       "What is uncertain and worth attempting."
     ],
     "secrets": [{"holder": "gm", "fact": "What the GM alone knows."}]
   }
   ```

   - `archive`, `common`, `pcs` and `secrets` are as G1's rehearsal reads them, in the [private rehearsal runbook](private-rehearsal.md#prepare-privately). `common` names the documents of the archive's `shared` folder every seat is given: leave out anything belonging to the expedition, such as its opening. The table refuses an empty `common`. When the only shared document ends by pointing at where the expedition's opening begins, name it anyway, and set the framing's time apart from that moment. Every seat then sees that pointer, as in G1's rehearsal, so say so with the owner's step 2, for them to accept. `pcs` lists every dossier of the archive's `players` folder once, and names the sections and speech samples each PC's seat is given.
   - `preparation` is the GM's, in place of G1's `first` and `steps`. It holds no decisions: the GM opens each beat from these notes, and each PC says what they attempt. The table refuses a situation that gives both decisions and a preparation, or neither, and a preparation with no note or a blank one.
   - The preparation says where each character starts, together or apart. The GM opens the first beat by placing every one of them, and has only these notes and the framing to do it from.
   - `senses`, for each PC, is what that character senses beyond the ordinary, such as seeing in the dark, or short of it, such as a deaf ear. You write it from that character's own dossier, in a sentence or two, and add nothing the owner did not write there. Take the sense and leave the rest of the dossier out: this text reaches the GM's seat. Leave `senses` out for a character whose dossier says nothing of the kind, and the GM is told that nothing beyond the ordinary is written. The table refuses a blank one, and any in a situation of decisions.
   - Keep the expedition's opening out of the framing, the preparation, the senses and the secrets too.

   The GM's seat is given the framing, the common history, the preparation, what each PC senses and the GM's secrets, and never the rest of a PC's dossier or anything of the archive's `gm` folder. Each PC's seat is given the common history and, from its own dossier alone, the sections and samples the situation names, the samples marked as illustrations; it reads the rest of its own dossier when it asks.

   The repository's public sample, [`table/tests/free-play-rehearsal/situation.json`](../../table/tests/free-play-rehearsal/situation.json), is a whole situation in this form for the public scene's three stand-in characters, with its invented archive's documents in the `party` folder beside it. The tests pack it outside the checkout, prepare it and play a beat of it with scripted seats.

   A second public situation, [`apart.json`](../../table/tests/free-play-rehearsal/apart.json) beside it, starts with the party in two places, for the same three characters and from the same archive. Its preparation also lists the scene's secret passages: who is told each, what it gives away, and what the others perceive instead. Those lines are what a GM's passages are judged against [after a run](divided-scene.md#judging-the-gms-passages). The tests prepare it and play its first beat the same way.
3. Have the owner read and correct what each character senses. Write `$RECORD/senses.md`, readable only by the owner (`chmod 600`): the framing, then each character's name with their `senses`, or that nothing beyond the ordinary is written. Hand it over with [the owner's message](#read-what-each-character-senses), and copy each correction into the situation file.
4. Prepare the situation at the store that the table's name gives:

   ```sh
   target/debug/campaign-table --prepare-rehearsal "$SITUATION" --store "$data/$table.sqlite"
   ```

   It says `The rehearsal is prepared for free play:` with counts, and then for how many PCs `senses` is written. It shows no title, heading or passage. It records the SHA-256 of the archive and of the situation in `$table.prepared.json`, beside the store. After a change to either file, prepare again. Once the table has been played, a changed preparation needs a table of another name.

### Set the table up

1. Hand over [the owner's step 2](#2-choose-who-plays).
2. `--set-up` also starts the sitting, so the owner runs it, as [step 3](#3-start). Fill in the line and try it without a display first:

   ```sh
   env -u DISPLAY target/debug/campaign --set-up "$table" --rehearsal "$SITUATION" --play MINE \
     --hand-over gm=CLIENT --hand-over OTHER=CLIENT --hand-over OTHER=CLIENT --hand-over OTHER=CLIENT
   ```

   It must end with `There is no display for the window: DISPLAY is not set. Start campaign from a terminal on your desktop.` The situation, the archive and the seats' names have then passed, and nothing was started or set up. Any other refusal is in the line or in the preparation.
3. Hand over steps 3, 4 and 5, each as a message of its own.

## During the sitting

- Until the scene has ended, build nothing, pull nothing and run no other agent. The sitting runs the checkout's programs, and agents spend the same weekly limit.
- Before you hand over step 3, and again before step 6, start [the watch on the clients' windows](#watch-the-clients-windows). Otherwise leave those windows alone: attach to none, type in none and print none.
- Within five minutes of each start, run [Which models answered](#which-models-answered) with `since` set to that start. Every handed-over seat must have a line with replies, all by its own model. In #118 the GM asked for the wrong Opus from its first reply, and played an hour on it before anyone looked.
- Leave the journal and the drafts alone. The journal is the owner's, and no agent opens it.
- Note when the owner starts, leaves, returns and ends, in UTC.
- When the owner has left, run [Nothing left running](#nothing-left-running) and [Each seat's inspection](#each-seats-inspection). Then hand over step 6, and step 7 as a message of its own.

### Watch the clients' windows

The clients run where nobody sees them, and a client that stops at a prompt of its own only looks slow at the table. This loop reads each client's window about once a minute, touches nothing and calls no model. It prints the time, the seat and the kind of prompt, and none of the window's words, which would spoil the scene for an owner who reads your output. Run it in Bash as a background task that wakes you at each line, such as Claude Code's Monitor, which ends after 30 minutes at most, so start it again each time it does:

```sh
looks() {
  for server in "${TMUX_TMPDIR:-/tmp}/tmux-$(id -u)"/seats-"$table"-*; do
    on=(tmux -L "${server##*/}")
    "${on[@]}" list-windows -a -F '#{window_id} #{window_name}' 2>/dev/null |
      while read -r window seat; do
        if text=$(set -o pipefail; "${on[@]}" capture-pane -p -J -t "$window" 2>/dev/null | tr -s '[:space:]' ' ')
        then echo "$seat: read"; else echo "$seat: CANNOT BE READ"; fi
        while IFS=: read -r kind phrases; do
          command grep -qE -- "$phrases" <<< "$text" && echo "$seat: $kind"
        done <<'KINDS'
sign-in:Login expired ·|Please run /login|Not logged in( ·|[.] Run)|Select login method|access token could not be refreshed|log out and sign in again|Sign in with ChatGPT
update:Update (available|installed)|Auto-update failed|Update now [(]runs|Skip until next version
limit:You.ve hit your ([a-z0-9-]+ )*limit ·|You.ve hit your usage limit[.]|Usage limit reached ·
offer of credits or extra usage:/usage-credits|/upgrade|chatgpt[.]com/(explore|settings/usage)|purchase more credits|out of (usage )?credits
KINDS
      done
  done | sort
}
before=
while :; do
  now=$(looks) at=$(date -u +%H:%M)
  diff <(echo "$before") <(echo "$now") |
    sed -n "s/^> \(.\)/$at \1/p; s/^< \(.\)/$at no longer \1/p"
  before=$now
  sleep 60
done
```

Each handed-over seat must have its line ending in `read` within a minute or so of its client's start: until then nothing watches it. After that a line comes only when something changes. Pass on to the owner only the seat and the kind:

- **sign-in** or **update**: the run stops. Ask the owner to press **Leave for now**.
- **limit**: the seat plays nothing more until its limit resets, and the owner may leave for now meanwhile.
- **offer of credits or extra usage**: see [what stops the run](#what-stops-the-run).
- **CANNOT BE READ**, or a seat **no longer** read while the owner plays: its window has closed. The panel shows the seat as empty, and the owner can bring it back.

Most phrases for a sign-in, a limit and an offer are those the clients showed [against stand-in models](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md#at-a-usage-limit-or-a-refused-sign-in). The others, and every one for an update, were only read in the programs of Claude Code 2.1.358 and Codex 0.180.0 on 2026-12-27. A provider may word them otherwise, and such a prompt goes unseen. End the loop once the clients are closed.

## After the run

Run these once the owner has closed the window. Each writes what it finds to `$RECORD` or prints no words of the party's.

### Nothing left running

```sh
for p in /proc/[0-9]*; do
  { tr '\0' '\n' < "$p/environ" | grep -qE "^HOME=.*/${table}[.]seats/" &&
      echo "still runs: ${p#/proc/} $(cat "$p/comm")"; } 2>/dev/null
done
pgrep -x -a 'campaign|campaign-seat|campaign-window'
for server in "${TMUX_TMPDIR:-/tmp}/tmux-$(id -u)"/seats-"$table"-*; do
  tmux -L "${server##*/}" list-windows -a 2>/dev/null
done
```

It must print nothing. The first loop finds the seats' clients and their tool servers, by the home the launcher gave them. The second line names the programs of any table: end only this one's.

### Each seat's inspection

```sh
for file in "$data/$table".*.seat; do
  seat=$(basename "$file" .seat)
  if target/debug/campaign-seat --inspect "$file" > "$RECORD/inspect-$seat.txt" 2>&1
  then echo "$seat: passed"; else echo "$seat: FAILED"; fi
done
```

Every seat must pass, and there must be a line for each of the four. A report quotes what was whispered to its seat, so it can spoil the scene for the owner: tell them the seat and the kind of finding, never the words.

### What woke each seat

```sh
target/debug/campaign-table --waits --store "$data/$table.sqlite" > "$RECORD/waits.txt"
```

Only [the listed events](free-play-sitting.md#the-listed-events) may wake a seat. `--beats` reports the public scene alone, so a private sitting has no report by beats.

### The archive, the versions and the other tables

```sh
jq -r '"\(.archive_sha256)  \(.archive)\n\(.situation_sha256)  \(.situation)"' \
  "$data/$table.prepared.json" | sha256sum --check --quiet && echo "archive and situation unchanged"
command claude --version; command codex --version
find "$data" -maxdepth 1 -name '*.sqlite' -newer "$RECORD/before" ! -name "$table.sqlite"
```

The versions must be those in `readiness.txt`: a client can update itself during a run without asking. The last command must name no store: no other table's history changed.

### Which models answered

Run it during the run too, as [During the sitting](#during-the-sitting) says. It prints one line for each conversation of each seat, and none of its words.

```sh
for talk in "$data"/clients/claude/projects/*-"$table"-seats-*/*.jsonl; do
  [ -e "$talk" ] || continue
  seat=${talk%/*}
  jq -nrR --arg seat "${seat##*-seats-}" --arg since "${since:-}" '
    [inputs | fromjson? | select((.timestamp // "none") >= $since)] as $rows
    | ($rows | map(select(.type == "assistant" and .message.model != "<synthetic>"))
      | unique_by(.message.id) | group_by([.message.model, .effort])
      | map("\(.[0].message.model) at \(.[0].effort) (\(length))") | join(", ")) as $replies
    | ($rows | map(select(.type == "cost-state") | .modelUsage | keys[]) | unique | join(", ")) as $totals
    | "Claude Code, \($seat): replies by \($replies); \($rows | map(select(.type == "ai-title")) | length) titles; totals name \(if $totals == "" then "none kept" else $totals end)"
  ' "$talk"
done
find "$data/clients/codex/seats" -path "*/$table.*/sessions/*" -name 'rollout-*.jsonl' |
  while read -r talk; do
    seat=${talk#*/codex/seats/"$table".}
    jq -nrR --arg seat "${seat%%/*}" --arg since "${since:-}" '
      [inputs | fromjson? | select(.type == "token_usage_record" and .timestamp >= $since) | .payload]
      | unique_by(.response_id) | group_by(.model) | map("\(.[0].model) (\(length))") | join(", ")
      | "Codex, \($seat): replies by \(.)"' "$talk"
  done
```

Every handed-over seat must have a line with replies. During the run, set `since` first, on a line of its own, to the UTC time of the owner's last start, such as `since=2026-12-22T16:59`: a seat goes on with its own conversation when the owner comes back, and its earlier replies would pass for new ones. It limits the replies alone, since the records of titles and totals carry no time. After the run leave it out, for the whole sitting. Claude Code records the model that answered, and Codex the one it asked.

- **The seat's own model.** Every reply must be by the model that `readiness.txt` gives the seat, and at its effort on Claude Code. Anything else [stops the run](#what-stops-the-run). In #118 the profile still asked for `opus`, and [one of two seats played on Opus 5.5](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md#how-a-session-starts) until the break. It has named the model in full since, and in the two runs of 2026-12-27 for #222 every reply of a Claude Code seat was by it.
- **No call beside the turns.** A Claude Code seat must have 0 titles, and its totals must name its own model alone: the profile turns off [the call that names a session](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md#what-the-subscription-adds). The totals alone do not show it, since a call to the seat's own model would not stand out there. They are kept as the client ends, so `none kept` is expected until the owner first leaves.

After the run, bring unfolded-tabletop's [Agent clients](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md) up to date with both answers.

## What to record

**Privately**, in `$RECORD`: the date, the table's commit (`git rev-parse HEAD`), the four outputs above, anything that stopped the run, and the owner's judgement if they want it kept there.

**On the ticket**, naming no character, situation or passage:

- each client's version, model and effort, before and after, and that the owner checked each account, with the date;
- when the owner started, left, returned and ended;
- the inspections, the processes left running, any wake outside the listed events, and whether the archive's digest and the other tables stayed as they were;
- the models that answered at each seat, and the titles and totals of each Claude Code seat's conversations;
- any warning, update, offer or stop, with its reason;
- what the owner chooses to report of their judgement.

## The older route, from the console

These are the steps #56's runbook gave, with a console open beside the window. The record of its rehearsal does not say how the sessions were started, and says that the owner ended it with `/quit` and closed them by hand, which step 4 avoids. Prepare as above, at a store of its own.

1. **Start the table,** playing a PC at the console. In free play the console does not play the GM, so its seat must be handed over:

   ```sh
   S="$data/free-play-rehearsal.sqlite"
   target/debug/campaign-table --rehearsal "$SITUATION" --store "$S" --seat pc1 \
     --hand-over gm=claude --hand-over pc2=codex --hand-over pc3=claude --hand-over pc4=codex
   ```
2. **Start the sessions,** in another terminal: `scripts/seat-windows open --store "$S"`. It types each Claude Code seat's opening line and prints whether each seat's inspection passed. Type nothing else into a seat's window.
3. **Open the window** once the console shows `Beat 1 opens.`: type `/window`. The console says `You play NAME in the window now. Close the window to play here.` From then on it refuses a say, a question, an answer, a roll, a withdrawal and `/dossier`. `/seats`, `/hand-over`, `/take-back`, `/stop` and `/quit` still work there. If the window program is not built, the console says how to build it.
4. **Stop** in this order: `/stop` at the console, which ends the scene and tells every seat; a minute for each session to read it; `scripts/seat-windows close --store "$S"`; close the window; `/quit`. While a seat is handed over and the scene is open, the first `/quit` leaves nothing and says that `/stop` ends the scene for the party. A second `/quit` in a row leaves the scene where it is and the seats' sessions open.

The window's hold on the PC ends in these ways. A window left open says why, and the table refuses whatever it sends.

| You | The window says | Then |
| --- | --- | --- |
| Close the window | Nothing: its process has ended. | The console says `The window no longer plays NAME: you play NAME here again.` |
| Type `/window` again | `Another window was opened: this one no longer plays NAME.` | The new window plays your PC once it joins. |
| `/sit SEAT` at the console, your own PC's seat too, or `/take-back` of a PC's seat | `You sat at the console: this window no longer plays NAME.` | The console plays that seat. |
| Hand your PC's seat over | `NAME's seat was handed over: this window no longer plays it.` | The new controller plays it. |
| `/quit` at the console, typed twice in a row while seats are handed over and the scene is open | `The table has closed.` | Nothing more happens at the table. |

A launch file joins only while its offer stands: after the window closes or another is opened, type `/window` again. The console keeps what the window prints in `free-play-rehearsal.window.log`, beside the store.
