# Live run: a sitting at the window with both clients

This is the live evidence for [ticket #117](https://github.com/joeloverbeck/campaign-unfolded/issues/117), step 1 of the proof of [a sitting at the window from start to stop](https://github.com/joeloverbeck/campaign-unfolded/issues/105): the public scene of free play, started with [the one command](../../README.md#sit-at-the-window-with-one-command), left, returned to and ended from the window, with both real clients. A live-run driver, an agent, does all of it, so that the owner's own sitting is not the first try. Run it only under the owner's activation of #117, since every seat's turn spends the owner's subscription.

| | |
| --- | --- |
| **Decision** | Whether real clients can be started, continued, brought back and closed this way. Closing #117 is the owner's acceptance of how a sitting starts and stops. |
| **Why live** | The sitting's tests do each of these steps with stand-in clients. Stand-ins cannot show how Claude Code and Codex continue a session, take a typed line or end. |
| **Burden** | One run of about 30 minutes, after about 30 minutes of setup. The driver's attention throughout. The owner's for the two checks of [the setup](#set-up-once) that are theirs, and for reading one report. |
| **Ceiling** | One run of about 30 minutes, counted from the first start to the end of the last command, and one repeat. At 30 minutes, go to [step 8](#8-end-the-scene) from wherever the run stands. |
| **Stop** | The first of [what stops the run](#what-stops-the-run). |

## The seats and the window

The driver plays Ilse Varrow at the window. Claude Code plays the GM and Garrow Teague, and Codex plays Maren Esk, as in the README's example.

The window runs at its agent seat: the same window program without a display, which answers requests on a socket in the words it shows. The driver reads the panel as text, names the control to press and types key by key, and each request is refused with a reason when it does not land. On a display that Xvfb serves, the driver would have to read pictures and aim a pointer. Neither opens anything on the owner's desktop.

**What this leaves unproved.** The window on a display: that the table wakes a sleeping window, real keys and a real pointer, full screen, and closing it from the desktop. `scripts/real-window` checks the first two on Xvfb, and #118 is the owner's own sitting. The check for a display passes on a stand-in name. The run keeps its list of tables and its look in a folder of its own, so it does not show the bare command opening the owner's last table.

## What stops the run

- **A client that is not ready:** `--readiness` or `campaign` reports it, or a client asks to sign in or to update.
- **A failed inspection.** The terminal says `… inspection after its first call failed`, and the sitting closes every client itself. Press `close-window`. Read the report with the command the terminal names, and quote only the kind of finding. That table fails again at each start.
- **A wake outside the listed events**, as in [the free play sitting](free-play-sitting.md#the-listed-events). You see it only in [step 9](#9-after-the-run), so it stops the repeat.
- **Anything that would charge beyond the plan.** An offer of credits or extra usage is not a stop while extra usage is off, as in [the free play sitting](free-play-sitting.md): decline it, record it, and go on.
- **The ceiling.**

A seat that could not be brought back, a line typed wrongly or a process left running is what this run is here to find. Record it, and go on where the steps still can.

To stop, press `end-scene` and `end-it-for-everyone` as in [step 8](#8-end-the-scene). If the window does not answer, `tmux -L drive-117 send-keys -t sitting C-c` leaves the sitting as closing the window does. Then do [step 9](#9-after-the-run) whatever happened. The window at its agent seat ends by itself after 30 minutes without a request, which leaves the sitting too, so do not go away in the middle of a run.

## Set up once

Follow [the free play sitting's setup](free-play-sitting.md#set-up-once), steps 1 to 7, with this build in place of its step 1, and one sitting in place of its two:

```sh
cargo build --locked -p campaign-table -p campaign-window
```

Each client must be the version `PINNED` names (`table/src/admission.rs`). Steps 5 and 6 are the owner's. Keep the output of step 7's `--readiness` for the report. Everything up to here calls no model.

Then make the run's own folder, from the checkout, and take the three files the driver uses out of this page:

```sh
RUN=~/.local/share/campaign-117
install -d -m 700 "$RUN"
for file in start window drive; do
  awk -v mark="<!-- file: $file -->" '
    $0 == mark { found = 1; next }
    found == 1 && /^```/ { found = 2; next }
    found == 2 && /^```$/ { exit }
    found == 2' docs/runbooks/window-sitting.md > "$RUN/$file"
  chmod 700 "$RUN/$file"
done
touch "$RUN/before"
```

Every command below runs from the checkout, and needs `RUN` set as here. The driver's shell may forget it between commands, so begin each command with `RUN=~/.local/share/campaign-117;`.

**Where everything lies.**

| | |
| --- | --- |
| The store | `~/.local/share/campaign-unfolded/sitting-117.sqlite`, beside the clients' sign-ins, with the window's drafts, journal and reading position, the diagnostics and the seats' records beside it, each named for it |
| The clients' conversations | Under `~/.local/share/campaign-unfolded/clients/`, as for every table |
| The run's records | `~/.local/share/campaign-117/`: `terminal.txt`, the seats' screens, the reports, and the list of tables and the look the run uses in place of the owner's |

For the repeat, make a second folder with the same commands and `RUN=~/.local/share/campaign-117-repeat`, use that `RUN` in every step, and write `sitting-117-repeat` for `sitting-117` in steps 1 and 9. A store is never reused.

### The driver's files

`start` runs `campaign` in a terminal of the driver's own, a tmux session, and keeps what it shows in `terminal.txt`, each line with its time in UTC. `campaign` keeps its list of tables and the window its look under `XDG_DATA_HOME`, so `start` names a folder of the run's own there, and the owner's list and look stay as they are. The clients' sign-ins and checks are read beside the store, so they are the owner's.

<!-- file: start -->
```bash
#!/usr/bin/env bash
# start ARGUMENTS: run `campaign ARGUMENTS`, from the checkout, in the tmux session `sitting`
# on the server drive-117, and show what it says until it starts the seats or ends.
set -euo pipefail
run=$(dirname "$(realpath "$0")")
if [[ ${1:-} != --inside ]]; then
  [[ -x target/debug/campaign ]] || { echo "Run this from the checkout, once built." >&2; exit 1; }
  touch "$run/terminal.txt"
  before=$(wc -l < "$run/terminal.txt")
  tmux -L drive-117 -f /dev/null new-session -d -s sitting -x 200 -y 50 \
    -- "$run/start" --inside "$@"
  for _ in {1..120}; do
    said=$(tail -n "+$((before + 1))" "$run/terminal.txt")
    [[ $said == *"Watch the windows with"* || $said == *"campaign ended with status"* ]] && break
    sleep 0.5
  done
  echo "$said"
  [[ $said == *"Watch the windows with"* ]]
  exit
fi
shift
unset WAYLAND_DISPLAY
export XDG_DATA_HOME=$run/share DISPLAY=localhost:0 CAMPAIGN_WINDOW_PROGRAM=$run/window
stamped() {
  trap '' INT
  while IFS= read -r line; do TZ=UTC printf '%(%FT%TZ)T %s\n' -1 "$line"; done |
    tee -ai "$run/terminal.txt"
}
echo "\$ campaign $*" | stamped
set +e
target/debug/campaign "$@" 2>&1 | stamped
echo "campaign ended with status ${PIPESTATUS[0]}." | stamped
```

`window` stands for the window program. It runs the real one at its agent seat, and lives as long as it does, as a window on a display would.

<!-- file: window -->
```bash
#!/usr/bin/env bash
# window ARGUMENTS: the real window at an agent seat on window.sock. The command that starts
# a seat returns once the seat is ready, so this waits for the seat's own process, and a stop
# ends that process too. A seat runs only as it is asked and may not heed a stop: it is
# killed after two seconds. The window saves what it keeps as it changes. A seat that was
# stopped leaves its socket's file, which this removes.
run=$(dirname "$(realpath "$0")")
seat= stopping=
stop() {
  stopping=1
  [[ -n $seat ]] || return
  kill -TERM "$seat" 2>/dev/null
  (for _ in {1..20}; do sleep 0.1; kill -0 "$seat" 2>/dev/null || exit; done
   kill -KILL "$seat" 2>/dev/null) &
}
trap stop TERM INT HUP
env -u DISPLAY -u WAYLAND_DISPLAY target/debug/campaign-window "$@" \
  --agent-seat --seat-size 1280x720 --socket "$run/window.sock" &
starter=$!
while kill -0 "$starter" 2>/dev/null; do
  [[ -n $seat ]] || seat=$(cat /proc/"$starter"/task/*/children 2>/dev/null | tr ' ' '\n' | grep -m 1 .)
  sleep 0.05
done
wait "$starter"
status=$?
[[ -n $seat ]] || exit 1
if [[ -n $stopping ]]; then stop; elif ((status != 0)); then exit "$status"; fi
while kill -0 "$seat" 2>/dev/null; do sleep 0.1 & wait $!; done
rm -f "$run/window.sock"
```

`drive` reads and works the window, and shows what the seats' clients did.

<!-- file: drive -->
```python
#!/usr/bin/env python3
"""drive COMMAND: the driver's hands and eyes for a sitting at the window's agent seat.

  look [COUNT]        what the window shows: its panel, rail and composer, and the last
                      COUNT entries of the conversation, 6 by default
  until WORDS         look every two seconds until the window shows WORDS, for five minutes
  arrived             the same, until every seat has called the table and none is empty
  told WORDS          wait until the terminal has said WORDS since the last start, for 100
                      seconds, and show what it said
  press NAME          press a control, by the name `look` gives it
  type FIELD WORDS    type WORDS into a field of the composer
  seats               each seat's client, its conversations and the lines typed into them
  screens STEP        keep what each seat's window shows in screens/STEP-SEAT.txt
  end SEAT [--kill]   end that seat's client alone, as a client that dropped, and show what
                      it left running
  left                what still runs or lies there of the sitting: nothing, once it is left
"""
import glob, hashlib, json, os, re, signal, socket, subprocess, sys, time
from pathlib import Path

RUN = Path(__file__).resolve().parent
if not (RUN / "share/campaign-unfolded/tables.json").exists():
    sys.exit("No sitting has started from this folder: read terminal.txt.")
TABLES = json.loads((RUN / "share/campaign-unfolded/tables.json").read_text())
TABLE = TABLES["last"]
STORE = Path(TABLES["tables"][TABLE]["store"]).resolve()
SERVER = f"seats-{TABLE}-{hashlib.sha256(str(STORE).encode()).hexdigest()[:8]}"


def ask(*requests):
    """The answers of the window's seat to `requests`, sent on one connection."""
    with socket.socket(socket.AF_UNIX) as window:
        window.settimeout(120)
        for _ in range(40):  # A window that is starting listens within seconds.
            if window.connect_ex(str(RUN / "window.sock")) == 0:
                break
            time.sleep(0.5)
        else:
            sys.exit("No window answers on window.sock: read terminal.txt.")
        window.sendall("".join(json.dumps(each) + "\n" for each in requests).encode())
        window.shutdown(socket.SHUT_WR)
        return [json.loads(line) for line in window.makefile(encoding="utf-8")]


def settled():
    return ask({"op": "settle"})[0]


def shown(response, count=6):
    """What `response` shows, in lines."""
    seen, sitting = response["observation"], response["table"]["sitting"]
    lines = [f"{seen['state']}, beat {seen['beat']}"]
    if seen["notice"]:
        lines.append(f"notice: {seen['notice']['title']} {seen['notice']['body']}")
    lines += [f"rail: {card['name']}: {card['status']}" for card in seen["rail"]]
    look = ("Text", "A\u2212", "A+", "Light", "Dark")
    lines += [f"panel: {text}" for text in (sitting["panel"] or {"texts": []})["texts"]
              if text not in look]
    for act in sitting["acts"]:
        brings = f" ({act['brings']})" if act["brings"] else ""
        lines.append(f"press: {act['choice']}{brings}")
    for entry in seen["stream"][-count:] if count else []:
        lines.append("> " + " | ".join(str(part) for part in entry.values() if part))
    for name in ("title", "words", "choice", "ready", "status", "refusal", "waits"):
        value = (seen["composer"] or {}).get(name)
        if value not in (None, "", []):
            lines.append(f"composer {name}: {value}")
    return "\n".join(lines)


def press(name):
    kind = "component" if ":" in name else "choice"
    answer = ask({"op": "activate", "revision": settled()["revision"], kind: name})[0]
    print(answer["status"], answer.get("error") or "")
    return answer["status"] in ("activated", "exited")


def type_into(field, words):
    """Type key by key, going on from the last key taken when an arriving entry moves the
    window's revision."""
    if settled()["observation"]["composer"].get("focus") != field and not press(field):
        return False
    keys = [{" ": "Space", "\n": "Enter"}.get(each, each) for each in words]
    for _ in range(20):
        revision = settled()["revision"]
        answers = ask(*({"op": "key", "key": key, "revision": revision, "focused": field}
                        for key in keys))
        taken = sum(answer["status"] == "pressed" for answer in answers)
        refused = next((answer for answer in answers if answer["status"] != "pressed"), None)
        keys = keys[taken:]
        if not keys:
            return True
    print(f"{len(keys)} keys were not taken: {refused.get('error')}")
    return False


def until(holds, what):
    for _ in range(150):
        response = settled()
        if holds(response):
            print(shown(response))
            return True
        time.sleep(2)
    print(f"{shown(response)}\n\nFive minutes went by without {what}.")
    return False


def told(words):
    for _ in range(200):
        said = (RUN / "terminal.txt").read_text().rpartition("Z $ campaign")[2]
        if words in said:
            print(said.partition("\n")[2], end="")
            return True
        time.sleep(0.5)
    print(f"{said}\nThe terminal did not say {words!r} in 100 seconds.")
    return False


def everyone_is_there(response):
    away = ("taking their seat", "seat is empty", "on their way back")
    return not any(card["status"] in away for card in response["observation"]["rail"])


def tmux(*arguments):
    return subprocess.run(["tmux", "-L", SERVER, *arguments], text=True, capture_output=True)


def panes():
    """Each seat with a window open, and the launcher that runs in it."""
    listed = tmux("list-panes", "-s", "-t", "=seats", "-F", "#{window_name} #{pane_pid}").stdout
    return {seat: int(pid) for seat, pid in (line.split() for line in listed.splitlines())}


def folders():
    """Each seat's folder, one for each controller it has had."""
    found = STORE.with_suffix(".seats").glob("*-*/")
    return sorted((each for each in found if each.is_dir()), key=lambda each: each.name)


def client_of(folder):
    """The client of the seat in `folder`, `claude` or `codex`, as its launch file names it."""
    seat, epoch = folder.name.rsplit("-", 1)
    return json.loads(STORE.with_name(f"{STORE.stem}.{seat}.{epoch}.seat").read_text())["client"]


def conversations(folder):
    """The files the client in `folder` keeps its conversations in, the last written last."""
    clients = STORE.parent / "clients"
    if client_of(folder) == "claude":
        name = re.sub("[^A-Za-z0-9]", "-", str(folder))
        found = (clients / "claude/projects" / name).glob("*.jsonl")
    else:
        seat = folder.name.rsplit("-", 1)[0]
        found = (clients / f"codex/seats/{TABLE}.{seat}/sessions").rglob("rollout-*")
    return sorted(found, key=lambda each: each.stat().st_mtime)


def typed(conversation):
    """The lines given to the client as its user's words."""
    if conversation.suffix == ".zst":
        text = subprocess.run(["zstdcat", conversation], capture_output=True, check=True).stdout
    else:
        text = conversation.read_bytes()
    for line in text.decode(errors="replace").splitlines():
        record = json.loads(line)
        payload = record.get("payload") or {}
        if record.get("type") == "event_msg" and payload.get("type") == "user_message":
            yield payload["message"]
        if record.get("type") == "user" and not record.get("isMeta"):
            content = record["message"]["content"]
            parts = [{"type": "text", "text": content}] if isinstance(content, str) else content
            yield from (part["text"] for part in parts if part.get("type") == "text")


def at(seconds):
    return time.strftime("%H:%M:%SZ", time.gmtime(seconds))


def seats():
    open_now = panes()
    for folder in folders():
        started = json.loads(folder.with_suffix(".started.json").read_text())
        words = started["args"]
        goes_on = "--continue" in words or words[:2] == ["resume", "--last"]
        seat = folder.name.rsplit("-", 1)[0]
        print(f"{folder.name}: {client_of(folder)} last asked to "
              f"{'continue' if goes_on else 'start afresh'} at {at(started['at'])}; "
              f"window {'open' if seat in open_now else 'closed'}")
        found = conversations(folder)
        for each in found:
            print(f"  conversation {each.name}: {each.stat().st_size} bytes, last written "
                  f"{at(each.stat().st_mtime)}")
            for line in typed(each):
                print(f"    typed: {line!r}")
        if not found:
            print("  no conversation found")


def screens(step):
    kept = RUN / "screens"
    kept.mkdir(exist_ok=True)
    for seat in panes():
        screen = tmux("capture-pane", "-p", "-J", "-S", "-", "-t", f"=seats:={seat}").stdout
        (kept / f"{step}-{seat}.txt").write_text(screen)
        print(kept / f"{step}-{seat}.txt")


def children(pid):
    return [int(each) for path in glob.glob(f"/proc/{pid}/task/*/children")
            for each in Path(path).read_text().split()]


def command(pid):
    return Path(f"/proc/{pid}/cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace")


def end(seat, kill):
    """The launcher in the seat's window waits for its one child, the client."""
    launcher = panes().get(seat)
    clients = children(launcher) if launcher else []
    if len(clients) != 1:
        print(f"{seat} has {len(clients)} clients running, not one: nothing was ended.")
        return False
    print(f"ending {clients[0]}: {command(clients[0])[:120]}")
    os.kill(clients[0], signal.SIGKILL if kill else signal.SIGTERM)
    for _ in range(50):
        if seat not in panes():
            time.sleep(2)
            remaining = running(f"/{TABLE}.{seat}", f"/{TABLE}.seats/{seat}-")
            print(f"{seat}'s client has ended, and its window has closed.")
            print("\n".join(remaining) or f"Nothing of {seat}'s client runs.")
            return True
        time.sleep(0.2)
    print(f"{seat}'s window is still open after 10 seconds.")
    return False


def running(*names):
    """Processes that hold one of `names` in their command line, environment or working
    folder, but for tmux's own, this one and those that started it."""
    names, mine, pid = [name.encode() for name in names], set(), os.getpid()
    while pid > 1:
        mine.add(pid)
        pid = int(Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[1])
    found = []
    for folder in Path("/proc").glob("[0-9]*"):
        pid = int(folder.name)
        try:
            if pid in mine or folder.stat().st_uid not in (os.getuid(), 0):
                continue
            if (folder / "comm").read_text().startswith("tmux"):
                continue
            about = (folder / "cmdline").read_bytes()
            if not about:
                continue
            try:
                about += (folder / "environ").read_bytes()
                about += os.fsencode(os.readlink(folder / "cwd")) + b"/"
            except PermissionError:
                pass
            if any(name in about for name in names):
                found.append(f"process {pid}: {command(pid)[:150]}")
        except (FileNotFoundError, ProcessLookupError):
            continue
    return found


def left():
    found = running(f"/{TABLE}.", f"{RUN}/")
    for server in (SERVER, "drive-117"):
        if subprocess.run(["tmux", "-L", server, "list-sessions"], capture_output=True).returncode == 0:
            found.append(f"tmux server {server}")
    places = [STORE.with_suffix(".sock"), RUN / "window.sock"]
    places += [Path("/tmp/seat-" + hashlib.sha256(str(each).encode()).hexdigest()[:8])
               for each in folders()]
    found += [f"still there: {each}" for each in places if each.exists()]
    print("\n".join(found) or f"Nothing of {TABLE} runs or lies there.")
    return not found


def main(arguments):
    match arguments:
        case ["look"]:
            print(shown(settled()))
        case ["look", count]:
            print(shown(settled(), int(count)))
        case ["until", words]:
            return until(lambda response: words in shown(response), repr(words))
        case ["arrived"]:
            return until(everyone_is_there, "every seat at the table")
        case ["press", name]:
            return press(name)
        case ["type", field, words]:
            return type_into(field, words)
        case ["told", words]:
            return told(words)
        case ["seats"]:
            seats()
        case ["screens", step]:
            screens(step)
        case ["end", seat]:
            return end(seat, False)
        case ["end", seat, "--kill"]:
            return end(seat, True)
        case ["left"]:
            return left()
        case _:
            print(__doc__)
            return False
    return True


sys.exit(0 if main(sys.argv[1:]) else 1)
```

## The run

Do each step's command, wait until you see what it names, and write down what it asks before you go on. `"$RUN/drive" look` shows the window, and `tail -30 "$RUN/terminal.txt"` the terminal. A command that fails says why and ends with an error.

**Each seat, at each step.** `"$RUN/drive" seats` shows, for each seat, how the launcher last started its client, every conversation the client keeps for the seat, and every line given to it as its user's words. Run it when a step says so, and keep its output for the report.

| | Went on with its own session | Got a fresh one |
| --- | --- | --- |
| **`seats`** | The conversation named before is the only one, and has grown | A second conversation, with another name |
| **The seat's screen**, from `"$RUN/drive" screens STEP` | What was said before stands above the returning line | Nothing stands above it |
| **The terminal** | `Continuing X's … session.` or `continuing its session` | Claude Code is expected to end when it has nothing to continue. The terminal then says that the session `could not be continued` and that one fresh session starts. |

Judge Codex by the first two rows alone. By its source it does not end when it finds nothing to continue: it starts a fresh conversation, takes the returning line there, and the terminal still says `Continuing`.

**A line typed wrongly.** Each client is given one line at each start: `Take your seat at the table: call get_context.` in a fresh session and `Return to the table: call get_context.` in a continued one. Anything else under `typed:`, a line that is missing or there twice, and a line left standing at a client's prompt on its screen is a finding. Claude Code may keep a mark of its own there when Ctrl-C ends its turn, such as `[Request interrupted by user]`: that is no typed line. If `seats` finds no conversation or no typed line for a client whose screen shows one, that client keeps its record in another form than `drive` reads: judge that seat by its screens, and say so.

**What woke each seat.** `campaign-table --waits`, in [step 9](#9-after-the-run), says it for the whole run. Only [the listed events](free-play-sitting.md#the-listed-events) may, and the table closing or the client ending is no wake. Its sessions are numbered as they first call a running table, so the numbers begin again at each start: they are a further sign for step 7 alone, where a client that went on with its own session keeps its number.

### 1. Start

```sh
date -u +%FT%TZ
"$RUN/start" --set-up sitting-117 --free-play --play ilse \
  --hand-over gm=claude --hand-over garrow=claude --hand-over maren=codex \
  --store ~/.local/share/campaign-unfolded/sitting-117.sqlite
"$RUN/drive" arrived; cat "$RUN/terminal.txt"
"$RUN/drive" seats; "$RUN/drive" screens 1-started
```

See each seat's inspection pass and its client come up in the terminal, and no seat that is `taking their seat`. Write down the start time, which begins the 30 minutes, and each seat's conversation.

### 2. Play beat 1

Play Ilse in character, and pass in each beat: an attempt would add clarifications and checks, which this run does not judge. Steer no other seat.

```sh
"$RUN/drive" until "opened beat 1"
"$RUN/drive" type composer:words "Is anyone awake in there?"
"$RUN/drive" press composer:pass
"$RUN/drive" look
"$RUN/drive" press composer:send
```

The words are an example. Letters, digits, spaces and `! @ ( ) , . ' " ; : / ? -` can be typed. Before `composer:send`, see that `composer words` is what you meant and `composer ready` is `True`.

### 3. Leave in the middle of beat 2

```sh
"$RUN/drive" until "opened beat 2"
"$RUN/drive" type composer:words "Hold the lantern low."
"$RUN/drive" until "has had their say"
"$RUN/drive" seats; "$RUN/drive" screens 3-leaving
"$RUN/drive" press leave-for-now
"$RUN/drive" told "campaign ended with status"
```

Leave Ilse's say unsent, and leave as soon as one companion has had their say, even if the other is still thinking: that is how an owner leaves. Write down the rail's status of each seat as you leave, and each seat's conversations.

See `exited`, then in the terminal `Everything is saved and closed` and `campaign ended with status 0.` Write down any seat whose client `did not end at Ctrl-C`.

### 4. See that nothing is left

```sh
"$RUN/drive" left
```

See `Nothing of sitting-117 runs or lies there.` Otherwise write down each line, then end each process it names with `kill` and its number. `left` finds what names the table or the run's folder in its command line, environment or working folder. For a process that names neither, look at what started since the run did, and write it down without ending it, since the owner's own sessions and yours are in the same list:

```sh
ps -u "$USER" -o pid,ppid,lstart,args | grep -E '[c]laude|[c]odex|[c]ampaign-' | cut -c1-180
```

### 5. Come back

```sh
"$RUN/start"
"$RUN/drive" arrived; "$RUN/drive" told "'s client is up."
"$RUN/drive" seats; "$RUN/drive" screens 5-returned
```

See beat 2 still open, `Ilse Varrow: say owed`, what was said before you left, and your unsent words under `composer words`. Write down, for each seat, whether it [went on with its own session or got a fresh one](#the-run), and the lines typed.

### 6. Finish beat 2

```sh
"$RUN/drive" press composer:pass
"$RUN/drive" press composer:send
"$RUN/drive" until "opened beat 3"
```

Two beats are now played.

### 7. End one client of each kind, and bring it back

Garrow's first, which is Claude Code:

```sh
"$RUN/drive" look; "$RUN/drive" seats
"$RUN/drive" end garrow
"$RUN/drive" told "Garrow Teague's client has ended"; "$RUN/drive" look
"$RUN/drive" press bring-back
"$RUN/drive" told "Garrow Teague is back at the table."
"$RUN/drive" arrived
"$RUN/drive" seats; "$RUN/drive" screens 7-garrow
```

`end` sends SIGTERM to the one process that the launcher in the seat's window waits for, which is the client, and to nothing else: the table and the other seats see a client that dropped. It then names any process of that client still running, which is a finding. End only a client whose seat has arrived: one that has not called the table since it started gets a fresh session at once, without a press. If the window is still open after 10 seconds, write that down and run `"$RUN/drive" end garrow --kill`.

See, in this order, `Only you see this: Garrow Teague's client has ended.` in the terminal, `Garrow Teague’s seat is empty` and `press: bring-back (Garrow Teague)` in the window, and after the press `Garrow Teague is back at the table.` No other seat may be empty.

Then the same for Maren's, which is Codex, with `maren` in place of `garrow` and `Maren Esk` in place of `Garrow Teague`. Bring one seat back before you end the next: with two empty at once, the agent seat refuses to press either of two controls of one name. If a second client ends by itself, press `leave-for-now` and do step 5 again, which brings every seat back. Write down for each what its rail showed as you ended it, and whether it went on with its own session or got a fresh one.

### 8. End the scene

```sh
"$RUN/drive" until "Garrow Teague: has had their say"
"$RUN/drive" until "Maren Esk: has had their say"
sleep 20; "$RUN/drive" screens 8-ending
"$RUN/drive" press end-scene
"$RUN/drive" look 0
"$RUN/drive" press end-it-for-everyone
"$RUN/drive" told "Every seat's client is closed."
"$RUN/drive" look 2; "$RUN/drive" seats
"$RUN/drive" press close-window
"$RUN/drive" told "campaign ended with status"; date -u +%FT%TZ
```

Leave Ilse's say owed, so that both companions and the GM are waiting for the table when the end comes. At the ceiling, begin with `screens` instead. After `end-scene`, see the window ask whether to end it for the whole party. After `end-it-for-everyone`, see in the terminal how each seat's client closed: `its session has read the ending` is what the design expects, and any other reason is a finding. After `Every seat's client is closed.`, close the window, and see `Everything is closed, and the scene has ended` and `campaign ended with status 0.`

### 9. After the run

```sh
S=~/.local/share/campaign-unfolded/sitting-117.sqlite
"$RUN/drive" left
"$RUN/drive" seats > "$RUN/seats.txt"
target/debug/campaign-table --free-play --beats --store "$S" > "$RUN/beats.txt"
target/debug/campaign-table --waits --store "$S" > "$RUN/waits.txt"
find ~/.local/share/campaign-unfolded -type f -newer "$RUN/before" \
  ! -path '*sitting-117*' ! -path '*/clients/*'
```

See nothing left, as in step 4. The last command prints each file of the owner's that changed since setup, the kept look, the list of tables and every other table among them: it must print nothing. If it names a table that the owner played meanwhile, say so. `clients/` is left out because the two clients keep their own state there for every table.

Leave the store and the run's folder where they are. The conversations are private: post none of them.

## What to record

Post one comment on #117, and no private path or conversation text beyond the public scene:

- Each client's version, model and effort from `--readiness`, and that the owner checked each account's billing, with the date.
- The start and end times, the beats played, and whether this was the run or the repeat.
- For each seat at each of steps 1, 3, 5, 7 and 8, one row: its own session or a fresh one, and which of [the signs](#the-run) showed it; any line typed wrongly; how its client closed; any process left running.
- What woke each seat, from `waits.txt`, and any wake outside the listed events.
- Every seat's client that did not end at Ctrl-C, that was killed, or that did not read the ending.
- Any warning, update, offer or interruption, and any stop with its reason.
- Whether the owner's look and other tables stayed as they were, from step 9.
- [What the agent seat leaves unproved](#the-seats-and-the-window).
