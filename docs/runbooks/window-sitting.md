# Live run: a sitting at the window with both clients

This is the live evidence for [ticket #117](https://github.com/joeloverbeck/campaign-unfolded/issues/117), step 1 of the proof of [a sitting at the window from start to stop](https://github.com/joeloverbeck/campaign-unfolded/issues/105): the public scene of free play, started with [the one command](../../README.md#sit-at-the-window-with-one-command), left, returned to and ended from the window, with both real clients. A live-run driver, an agent, does all of it, so that the owner's own sitting is not the first try. Run it only under the owner's activation of #117, since every seat's turn spends the owner's subscription.

| | |
| --- | --- |
| **Decision** | Whether real clients can be started, continued, brought back and closed this way. Closing #117 is the owner's acceptance of how a sitting starts and stops. |
| **Why live** | Tests use stand-in clients. Stand-ins cannot show how Claude Code and Codex continue a session, take a typed line or end. |
| **Burden** | One run of about 30 minutes, after about 30 minutes of setup. The driver's attention throughout. The owner's for the two checks of [the setup](#set-up-once) that are theirs, and for reading one report. |
| **Ceiling** | One run of about 30 minutes, counted from the first start to the end of the last command, and one repeat. At 30 minutes, go to [step 8](#8-end-the-scene) from wherever the run stands. |
| **Stop** | The first of [what stops the run](#what-stops-the-run). |

## The seats and the window

The driver plays Ilse Varrow at the window. Claude Code plays the GM and Garrow Teague, and Codex plays Maren Esk, as in the README's example.

The window runs at its agent seat: the same window program without a display, which answers requests on a socket in the words it shows. The driver reads the panel as text, names the control to press and types key by key, and each request is refused with a reason when it does not land. On a display that Xvfb serves, the driver would have to read pictures and aim a pointer. Neither opens anything on the owner's desktop.

**What this leaves unproved.** The window on a display: that the table wakes a sleeping window, real keys and a real pointer, full screen, and closing it from the desktop. #118 is the owner's own sitting. The check for a display passes on a stand-in name. The run keeps its list of tables and its look in a folder of its own, so it does not show the bare command opening the owner's last table.

## What stops the run

- **A client that is not ready:** `--readiness` or `campaign` reports it, or a client asks to sign in or to update.
- **A failed inspection.** The terminal says `… inspection after its first call failed`, and the sitting closes every client itself. The window says `The sitting has stopped`, also when it had not yet joined the table, and still shows the scene. Press `close-window`. Read the report with the command the terminal names, and quote only the kind of finding. That table fails again at each start.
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

Each client must be the version `GAME` names (`table/src/admission.rs`). Steps 5 and 6 are the owner's. Keep the output of step 7's `--readiness` for the report. Everything up to here calls no model.

Then make the run's own folder, from the checkout, and take the three files the driver uses out of this page:

```sh
RUN=~/.local/share/campaign-117
install -d -m 700 "$RUN"
for file in start window drive; do
  rm -f "${RUN:?}/${file:?}"
  awk -v mark="<!-- file: $file -->" '
    $0 == mark { found = 1; next }
    found == 1 && /^```/ { found = 2; next }
    found == 2 && /^```$/ { exit }
    found == 2' docs/runbooks/window-sitting.md > "$RUN/$file"
  if [[ -s $RUN/$file ]]; then chmod 700 "$RUN/$file"; else echo "FAILED: no $file in this page"; fi
done
touch "$RUN/before"
```

Every command below runs from the checkout, and needs `RUN` set as here. The driver's shell may forget it between commands, so begin each command with `RUN=~/.local/share/campaign-117;`.

**Where everything lies.**

| | |
| --- | --- |
| The store | `~/.local/share/campaign-unfolded/sitting-117.sqlite`, beside the clients' sign-ins, with the window's drafts, journal and reading position, the diagnostics and the seats' records beside it, each named for it |
| The clients' conversations | Under `~/.local/share/campaign-unfolded/clients/`, as for every table |
| The run's records | `~/.local/share/campaign-117/`: `terminal.txt`, the driver's `commands.txt`, the seats' screens, the reports, and the list of tables and the look the run uses in place of the owner's |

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
  [[ -x target/debug/campaign ]] || { echo "FAILED: run this from the checkout, once built." >&2; exit 1; }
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
  [[ $said == *"Watch the windows with"* ]] || { echo "FAILED: no seat was started." >&2; exit 1; }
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

`window` stands for the window program. It runs the real one at its agent seat, and lives as long as it does, as a window on a display would. What it says goes to the store's `.window.log`.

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
if [[ -z $seat ]]; then
  echo "window: the seat's process was not found (its starter ended with $status), so it may still run." >&2
  exit 1
fi
if [[ -n $stopping ]]; then stop; elif ((status != 0)); then exit "$status"; fi
while kill -0 "$seat" 2>/dev/null; do sleep 0.1 & wait $!; done
rm -f "$run/window.sock"
```

`drive` reads and works the window, and shows what the seats' clients did.

<!-- file: drive -->
```python
#!/usr/bin/env python3
"""drive COMMAND: the driver's hands and eyes for a sitting at the window's agent seat. A
command that fails says `FAILED:` and why, and ends with an error. SEAT is gm, garrow or maren.

  look [COUNT]        what the window shows: its panel, rail and composer, and the last
                      COUNT entries of the conversation, 6 by default
  arrived             look every two seconds, for five minutes, until the scene is played
                      with every seat at the table
  until SEAT STATUS   the same, until the window gives SEAT's status as STATUS; SEAT may also
                      be `either`, for one of the two companions. The window tells no say of
                      a companion who is elsewhere, so none is waited for
  turn [COUNT]        wait until something is asked of Ilse, her say, an answer to the GM or a
                      roll, and the GM has answered her questions, or until the scene is over;
                      for nine minutes, and not past the time in the file `ends`; then look
  told WORDS...       wait until the terminal has said each of WORDS since the last start,
                      for 100 seconds, and show what it said; WORDS that begin with 's are
                      to be said of every seat
  press NAME          press a control, by the name `look` gives it
  type FIELD WORDS    type WORDS into a field of the composer
  seats [closed]      each seat's client, its conversations, the lines typed into them, the
                      models that answered, and the tools beyond its seat's own; `closed`
                      once no window may be open
  screens STEP        keep what each seat's window shows in screens/STEP-SEAT.txt
  end SEAT [--kill]   end that seat's client alone, as a client that dropped, and show what
                      it left running
  left                what still runs or lies there of the sitting: nothing, once it is left
"""
import glob, hashlib, json, os, re, signal, socket, subprocess, sys, time
from collections import Counter
from pathlib import Path

RUN = Path(__file__).resolve().parent
NAMES = {"gm": "The GM", "garrow": "Garrow Teague", "maren": "Maren Esk"}
try:
    TABLES = json.loads((RUN / "share/campaign-unfolded/tables.json").read_text())
    SERVER = re.findall("Watch the windows with: tmux -L (.+) attach",
                        (RUN / "terminal.txt").read_text())[-1]
except (FileNotFoundError, IndexError):
    sys.exit("FAILED: no seat has been started from this folder: read terminal.txt.")
TABLE = TABLES["last"]
STORE = Path(TABLES["tables"][TABLE]["store"]).resolve()
MARKS = (f"/{TABLE}.", f"{RUN}/")  # What the sitting's processes name.
# How the sitting panel names a seat that is not at the table, after its name.
AWAY = (" is taking their seat", " is on their way back", "\u2019s seat is empty",
        " could not be brought back")


def fail(why):
    print(f"FAILED: {why}", file=sys.stderr)
    return False


def ask(*requests):
    """The answers of the window's seat to `requests`, sent on one connection."""
    with socket.socket(socket.AF_UNIX) as window:
        window.settimeout(120)
        for _ in range(40):  # A window that is starting listens within seconds.
            if window.connect_ex(str(RUN / "window.sock")) == 0:
                break
            time.sleep(0.5)
        else:
            sys.exit("FAILED: no window answers on window.sock: read terminal.txt.")
        answers, why = [], "it closed"
        try:
            window.sendall("".join(json.dumps(each) + "\n" for each in requests).encode())
            window.shutdown(socket.SHUT_WR)
            answers = [json.loads(line) for line in window.makefile(encoding="utf-8")]
        except OSError as error:  # It ended, or was silent for two minutes.
            why = error
    return answers or sys.exit(f"FAILED: the window gave no answer ({why}): read terminal.txt.")


def settled():
    return ask({"op": "settle"})[0]


def rail(response):
    return {card["name"]: card["status"] for card in response["observation"]["rail"]}


def away(response):
    """What the sitting panel says of the seats that are not at the table. It names each one,
    also a companion's who is elsewhere, whose card in the rail says only that."""
    panel = response["table"]["sitting"]["panel"]
    if panel is None:
        sys.exit("FAILED: the sitting panel is folded, and it alone names every empty seat.")
    return [text for text in panel["texts"] if text.endswith(AWAY)]


def stands(response, seat, status):
    """Whether the window gives `seat` the status `status`: the rail, or the sitting panel for
    a seat that is not at the table. A companion elsewhere has no say to wait for."""
    name = NAMES[seat]
    given = rail(response).get(name)
    return (given == status or given == "elsewhere" and status == "has had their say"
            or any(text.startswith(name) and text.endswith(status) for text in away(response)))


def either(response, status):
    """Whether one of the companions who are there stands at `status`, or nobody is there."""
    there = [seat for seat in ("garrow", "maren")
             if rail(response).get(NAMES[seat]) != "elsewhere"]
    return not there or any(stands(response, seat, status) for seat in there)


def shown(response, count=6):
    """What `response` shows, in lines."""
    seen, sitting = response["observation"], response["table"]["sitting"]
    lines = [f"{seen['state']}, beat {seen['beat']}, {seen['place'] or 'no place'}"]
    if seen["notice"]:
        lines.append(f"notice: {seen['notice']['title']} {seen['notice']['body']}")
    lines += [f"rail: {name}: {status}" for name, status in rail(response).items()]
    look = ("Text", "A\u2212", "A+", "Light", "Dark")
    lines += [f"panel: {text}" for text in (sitting["panel"] or {"texts": []})["texts"]
              if text not in look]
    for act in sitting["acts"]:
        brings = f" ({act['brings']})" if act["brings"] else ""
        lines.append(f"press: {act['choice']}{brings}")
    for entry in seen["stream"][-count:] if count else []:
        lines.append("> " + " | ".join(str(part) for name, part in entry.items()
                                       if part and name != "stands"))
    for name in ("title", "asks", "for", "to", "lost", "hears", "words", "choice", "attempt",
                 "hidden", "count", "ready", "status", "refusal", "trouble", "line", "waits"):
        value = (seen["composer"] or {}).get(name)
        if value not in (None, "", []):
            lines.append(f"composer {name}: {value}")
    return "\n".join(lines)


def press(name):
    kind = "component" if ":" in name else "choice"
    answer = ask({"op": "activate", "revision": settled()["revision"], kind: name})[0]
    print(answer["status"])
    return answer["status"] in ("activated", "exited") or fail(answer.get("error"))


def type_into(field, words):
    """Type key by key, going on from the last key taken when an arriving entry moves the
    window's revision."""
    composer = settled()["observation"]["composer"] or {}
    if composer.get("focus") != field and not press(field):
        return False
    named = {" ": "Space", "\n": "Enter", "\b": "Backspace"}
    keys = [named.get(each, each) for each in words]
    for _ in range(20):
        revision = settled()["revision"]
        answers = ask(*({"op": "key", "key": key, "revision": revision, "focused": field}
                        for key in keys))
        taken = sum(answer["status"] == "pressed" for answer in answers)
        refused = next((answer for answer in answers if answer["status"] != "pressed"), None)
        keys = keys[taken:]
        if not keys:
            return True
    return fail(f"{len(keys)} keys were not taken: {refused.get('error')}")


def until(holds, what):
    """Look until the scene is played and `holds`. A sitting that stopped or ended is not
    played again."""
    since, state = time.monotonic(), "joining"
    while state in ("joining", "playing") and time.monotonic() - since < 300:
        response = settled()
        state = response["observation"]["state"]
        if state == "playing" and holds(response):
            print(shown(response))
            return True
        time.sleep(2)
    print(shown(response))
    return fail(f"the window did not show {what}. Its state is {state!r}.")


def turn(count=6):
    """Wait for what the table asks of Ilse, or the end of play. A question to the GM is
    waited for, and its form is turned back, since it hides what else is asked."""
    form = settled()["observation"]["composer"] or {}
    if form.get("form") == "question":
        if form["words"]:
            return fail("a question stands unsent: send it, or press composer:back.")
        if not press("composer:back"):
            return False
    ends, since = RUN / "ends", time.monotonic()
    last = float(ends.read_text()) if ends.exists() else float("inf")
    while time.monotonic() - since < 540:
        response = settled()
        seen = response["observation"]
        asks = (seen["composer"] or {}).get("form") in ("say", "clarification", "check")
        answering = any("to answer" in each for each in seen["waiting"])
        if asks and not answering or seen["state"] not in ("joining", "playing"):
            print(shown(response, count))
            return True
        if time.time() > last:
            print(shown(response, count))
            return fail("the time in the file `ends` has come: end the scene.")
        time.sleep(2)
    print(shown(response, count))
    return fail("nothing was asked of Ilse in nine minutes.")


def told(lines):
    wanted = [who + line for line in lines
              for who in (NAMES.values() if line.startswith("'s ") else [""])]
    for _ in range(200):
        said = (RUN / "terminal.txt").read_text().rpartition("Z $ campaign")[2].partition("\n")[2]
        missing = [line for line in wanted if line not in said]
        if not missing or "campaign ended with status" in said:
            break
        time.sleep(0.5)
    print(said, end="")
    return not missing or fail(f"the terminal did not say: {'; '.join(missing)}")


def tmux(*arguments):
    answer = subprocess.run(["tmux", "-L", SERVER, *arguments], text=True, capture_output=True)
    if answer.returncode:
        sys.exit(f"FAILED: the seats' tmux server gave no answer: {answer.stderr.strip()}")
    return answer.stdout


def gone(server):
    """Whether no tmux server `server` runs, in tmux's own words for that."""
    answer = subprocess.run(["tmux", "-L", server, "list-sessions"], text=True, capture_output=True)
    return "no server running" in answer.stderr or "No such file" in answer.stderr


def panes():
    """Each seat with a window open, and the launcher that runs in it."""
    listed = tmux("list-panes", "-s", "-t", "=seats", "-F", "#{window_name} #{pane_pid}")
    return {seat: int(pid) for seat, pid in map(str.split, listed.splitlines())}


def folders():
    """Each seat's folder, by the seat and its controller's number."""
    found = [each for each in STORE.with_suffix(".seats").glob("*-*/") if each.is_dir()]
    return {tuple(each.name.rsplit("-", 1)): each for each in sorted(found)}


def launch(seat, number):
    return json.loads(STORE.with_name(f"{STORE.stem}.{seat}.{number}.seat").read_text())


def places():
    """What lies outside the store while the sitting runs: its sockets and each client's
    runtime folder, which the table names for the seat's folder."""
    found = [RUN / "window.sock"]
    for (seat, number), folder in folders().items():
        name = hashlib.sha256(str(folder).encode()).hexdigest()[:8]
        found += [Path(launch(seat, number)["socket"]), Path(f"/tmp/seat-{name}")]
    return sorted(set(found))


def conversations(seat, number, folder):
    """The files the seat's client keeps its conversations in, the last written last."""
    clients = STORE.parent / "clients"
    if launch(seat, number)["client"] == "claude":
        name = re.sub("[^A-Za-z0-9]", "-", str(folder))
        found = (clients / "claude/projects" / name).glob("*.jsonl")
    else:
        found = (clients / f"codex/seats/{TABLE}.{seat}/sessions").rglob("rollout-*.jsonl")
    return sorted(found, key=lambda each: each.stat().st_mtime)


def records(conversation):
    """Its whole lines: the client may be writing the last."""
    lines = conversation.read_text(errors="replace").split("\n")[:-1]
    return [(each, each.get("payload") or {}) for each in map(json.loads, lines)]


def typed(kept):
    """The lines given to the client as its user's words."""
    for record, payload in kept:
        if payload.get("type") == "item_completed" and payload["item"]["type"] == "UserMessage":
            yield "".join(part.get("text", "") for part in payload["item"]["content"])
        if record["type"] == "user" and not record.get("isMeta"):
            content = record["message"]["content"]
            parts = [{"type": "text", "text": content}] if isinstance(content, str) else content
            yield from (part["text"] for part in parts if part["type"] == "text")


def models(kept):
    """The replies by model, and the other models in the totals Claude Code keeps as it ends.
    One reply can span many records, and a conversation without totals says nothing of other
    models."""
    answers, totals = {}, None
    for record, payload in kept:
        if record["type"] == "assistant" and record["message"]["model"] != "<synthetic>":
            answers[record["message"]["id"]] = record["message"]["model"]
        if record["type"] == "token_usage_record":
            answers[payload["response_id"]] = payload.get("model", "a model not named")
        if record["type"] == "cost-state":
            totals = (totals or set()) | set(record["modelUsage"])
    counts = Counter(answers.values())
    others = "not kept" if totals is None else ", ".join(sorted(totals - set(counts))) or "none"
    return ", ".join(f"{model} ({count})" for model, count in counts.items()), others


def tools(kept):
    """The tools the client was offered, none unless every request's are kept, and those it
    called."""
    offered, called, requests, shapes = set(), set(), set(), set()
    for record, payload in kept:
        kind = payload.get("type") or ""
        if record["type"] == "api-request":
            requests.add(record["shapeHash"])
        if record["type"] == "api-request-shape":
            shapes.add(record["shapeHash"])
            offered |= {tool["name"] for tool in record["shape"]["tools"]}
        if record["type"] == "attachment":  # Tools named to the model, and not yet given.
            offered |= set(record["attachment"].get("addedNames", []))
        if record["type"] == "assistant":
            called |= {part["name"] for part in record["message"]["content"]
                       if part["type"].endswith("tool_use")}
        if kind == "additional_tools":
            requests.add(kind)
            shapes.add(kind)
        if record["type"] == "session_meta" or kind == "additional_tools":
            for group in payload.get("dynamic_tools") or payload.get("tools") or []:
                offered |= {f"{group.get('name')}.{tool.get('name')}"
                            for tool in group.get("tools") or [{}]}
        if record["type"] == "response_item" and kind.endswith("_call"):
            called.add(f"{payload.get('namespace')}.{payload.get('name', kind)}")
    return offered if requests and requests <= shapes else set(), called


def beyond(names):
    others = (name for name in names if not re.match("(mcp__)?campaign[-_]seat", name))
    return ", ".join(sorted(others)) or "none"


def at(seconds):
    return time.strftime("%H:%M:%SZ", time.gmtime(seconds))


def seats(closed):
    open_now = {} if closed and gone(SERVER) else panes()
    known, missing = processes(*MARKS)[0], []
    for seat in NAMES:
        if closed and seat in open_now:
            missing.append(f"the end of {seat}'s window")
        if not closed and not known.keys() & children(open_now.get(seat)):
            missing.append(f"a client of {seat}'s that `left` would see")
        if seat not in [each for each, _ in folders()]:
            missing.append(f"a folder of {seat}'s")
    for (seat, number), folder in folders().items():
        started = json.loads(folder.with_suffix(".started.json").read_text())
        words = started["args"]
        goes_on = "--continue" in words or words[:2] == ["resume", "--last"]
        print(f"{folder.name}: {launch(seat, number)['client']} last asked to "
              f"{'continue' if goes_on else 'start afresh'} at {at(started['at'])}; "
              f"window {'open' if seat in open_now else 'closed'}")
        found = conversations(seat, number, folder)
        if not found:
            missing.append(f"a conversation of {folder.name}'s")
        for each in found:
            kept = records(each)
            lines, (offered, called) = list(typed(kept)), tools(kept)
            print(f"  conversation {each.name}: {each.stat().st_size} bytes, last written "
                  f"{at(each.stat().st_mtime)}")
            print("".join(f"    typed: {line!r}\n" for line in lines), end="")
            answered, others = models(kept)
            print(f"    replies by model: {answered or 'not known'}; "
                  f"others in its totals: {others}")
            print(f"    beyond its seat's own tools: offered {beyond(offered)}; "
                  f"called {beyond(called)}")
            if not lines:
                missing.append(f"a typed line in {each.name}")
            if not answered:
                missing.append(f"a model's answer in {each.name}")
            if not offered:
                missing.append(f"the tools offered in {each.name}")
    return not missing or fail(f"not found: {'; '.join(missing)}")


def screens(step):
    (RUN / "screens").mkdir(exist_ok=True)
    open_now, blank = panes(), []
    for seat in NAMES:
        screen = tmux("capture-pane", "-p", "-J", "-S", "-", "-t", f"=seats:={seat}") \
            if seat in open_now else ""
        if screen.strip():
            (RUN / f"screens/{step}-{seat}.txt").write_text(screen)
            print(RUN / f"screens/{step}-{seat}.txt")
        else:
            blank.append(seat)
    return not blank or fail(f"no window, or an empty one: {', '.join(blank)}")


def children(pid):
    return {int(each) for path in glob.glob(f"/proc/{pid}/task/*/children")
            for each in Path(path).read_text().split()}


def end(seat, kill):
    """The launcher in the seat's window waits for its one child, the client."""
    clients = children(panes().get(seat))
    if len(clients) != 1:
        return fail(f"{seat} has {len(clients)} clients running, not one: nothing was ended.")
    client = clients.pop()
    print(f"ending process {client}")
    os.kill(client, signal.SIGKILL if kill else signal.SIGTERM)
    for _ in range(50):
        if seat not in panes():
            break
        time.sleep(0.2)
    else:
        return fail(f"{seat}'s window is still open after 10 seconds.")
    print(f"{seat}'s client has ended, and its window has closed.")
    time.sleep(2)
    own, others = processes(f"/{TABLE}.{seat}", f"/{TABLE}.seats/{seat}-")
    print("".join(f"{each}\n" for each in others), end="")
    return not own or fail(f"of {seat}'s client there still runs {'; '.join(own.values())}")


def processes(*names):
    """The sitting's processes that name one of `names`, by number: in the home or data folder
    it gave them, or in the command line of a client or of a program of Campaign's or the
    run's. Then the others that name one in their command line or work in such a folder, as an
    editor or a shell may. Neither has tmux's own, this process or those that started it."""
    name = b"(%s)" % b"|".join(re.escape(os.fsencode(each)) for each in names)
    given = re.compile(rb"(^|\0)(HOME|XDG_DATA_HOME)=[^\0]*" + name)
    ours = re.compile(rb"([^\0]*/)?(claude|codex|campaign)[^\0/]*\0|bash\0[^\0]*/(start|window)\0")
    mine, pid = set(), os.getpid()
    while pid > 1:
        mine.add(pid)
        pid = int(Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[1])
    own, others = {}, []
    for folder in Path("/proc").glob("[0-9]*"):
        pid = int(folder.name)
        try:
            if pid in mine or (folder / "comm").read_text().startswith("tmux"):
                continue
            words, environment, place = (folder / "cmdline").read_bytes(), b"", b""
            try:
                environment = (folder / "environ").read_bytes()
                place = os.fsencode(os.readlink(folder / "cwd")) + b"/"
            except PermissionError:
                pass
        except (FileNotFoundError, ProcessLookupError):
            continue
        line = f"process {pid}: {os.fsdecode(words).replace(chr(0), ' ')[:150]}"
        if given.search(environment) or ours.match(words) and re.search(name, words):
            own[pid] = line
        elif re.search(name, words + b"\0" + place):
            others.append(f"not the sitting's, leave it: {line}")
    return own, others


def left():
    own, others = processes(*MARKS)
    found = [*own.values()]
    found += [f"tmux server {each}" for each in (SERVER, "drive-117") if not gone(each)]
    found += [f"still there: {each}" for each in places() if each.exists()]
    print("".join(f"{each}\n" for each in found + others), end="")
    seen = (RUN / "seen").read_text().splitlines()
    unseen = [str(each) for each in places() if str(each) not in seen]
    if found:
        return fail(f"of {TABLE} there is left what stands above.")
    print(f"Nothing of {TABLE} runs or lies there.")
    return not unseen or fail("never seen while the sitting ran, so its absence shows "
                              f"nothing: {' '.join(unseen)}")


def main(arguments):
    with open(RUN / "commands.txt", "a") as log, open(RUN / "seen", "a") as seen:
        print(at(time.time()), *arguments, file=log)
        seen.writelines(f"{each}\n" for each in places() if each.exists())
    match arguments:
        case ["look", *count]:
            print(shown(settled(), *map(int, count)))
        case ["arrived"]:
            return until(lambda response: not away(response), "every seat at the table")
        case ["until", "either", status]:
            return until(lambda response: either(response, status),
                         f"a companion as {status!r}")
        case ["until", seat, status] if seat in NAMES:
            return until(lambda response: stands(response, seat, status),
                         f"{NAMES[seat]} as {status!r}")
        case ["turn", *count]:
            return turn(*map(int, count))
        case ["told", _, *_]:
            return told(arguments[1:])
        case ["press", name]:
            return press(name)
        case ["type", field, words]:
            return type_into(field, words)
        case ["seats", *closed] if closed in ([], ["closed"]):
            return seats(bool(closed))
        case ["screens", step]:
            return screens(step)
        case ["end", seat, *kill] if kill in ([], ["--kill"]):
            return end(seat, bool(kill))
        case ["left"]:
            return left()
        case _:
            return fail(f"no such command.\n{__doc__}")
    return True


sys.stdout.reconfigure(line_buffering=True)
sys.exit(0 if main(sys.argv[1:]) else 1)
```

## The run

Run each block whole, with the longest timeout your shell gives, since one wait can take five minutes. A command that fails says `FAILED:` and why, and the commands joined to it by `&&` do not run: see what the window and the terminal show, and go on by hand from there where the steps still can. `"$RUN/drive" look` shows the window, and `tail -30 "$RUN/terminal.txt"` the terminal. Write down what each step asks before you go on.

**Each seat, at each step.** `"$RUN/drive" seats` shows, for each seat, how the launcher last started its client, every conversation the client keeps for the seat, every line given to it as its user's words, the models that answered, and the tools beyond its seat's own. Keep its output for the report.

| | Went on with its own session | Got a fresh one |
| --- | --- | --- |
| **`seats`** | The conversation named before is the only one, and has grown | A second conversation, with another name |
| **The seat's screen**, from `"$RUN/drive" screens STEP` | What was said before stands above the returning line | Nothing stands above it |
| **The terminal** | `Continuing X's … session.` or `continuing its session` | Claude Code is expected to end when it has nothing to continue. The terminal then says that the session `could not be continued` and that one fresh session starts. |

Judge Codex by the first two rows alone. By its source it does not end when it finds nothing to continue: it starts a fresh conversation, takes the returning line there, and the terminal still says `Continuing`.

**Codex's titles.** Codex also asks a model for a title for each new conversation, from its first line, and no setting stops it. One such call for each fresh Codex conversation is expected, on the plan's quota, and is no finding. It keeps no file ([0.177.4](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/tui/src/temporary_structured_request.rs#L138) and [0.179.0](https://github.com/openai/codex/blob/rust-v0.179.0/codex-rs/tui/src/temporary_structured_request.rs#L138) start it as `ephemeral`), so a second conversation under `seats` is still the sign of a fresh session.

**A line typed wrongly.** Each client is given one line at each start: `Take your seat at the table: call get_context.` in a fresh session and `Return to the table: call get_context.` in a continued one. Anything else under `typed:`, a line that is missing or there twice, and a line left standing at a client's prompt on its screen is a finding. A line that begins `[Request interrupted by user` is Claude Code's own mark of a turn that was cut short, as its conversations of [#16's interruption leg](https://github.com/joeloverbeck/campaign-unfolded/issues/16) hold it, and no typed line.

**Tools.** `--help` of Claude Code 2.1.358 says that `--strict-mcp-config` leaves the client's built-in tool servers in place. `seats` is where one would show: it lists each tool, beyond the seat's own, that the client's conversation says it was offered or called. Expected are `EndConversation` on [Claude Code](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md#what-the-subscription-adds), and on Codex the three for MCP resources under `functions` and the six of its own threads under `codex_tui`, which [no setting removes](https://github.com/joeloverbeck/unfolded-tabletop/blob/b74752cdd43c7fb92c005fb645b303f096f00d44/docs/agents/clients.md#its-thread-tools-and-a-home-for-each-seat). Any other, and any call of one, is a finding.

**Models.** `--readiness` gives the model a seat is set to play on, and `replies by model:` counts what the client recorded for each reply. Any model but the seat's own is a finding. Claude Code records the model that answered, and Codex the one it asked. When the server names another, [Codex's source](https://github.com/openai/codex/blob/rust-v0.179.0/codex-rs/core/src/session/mod.rs#L5439) has it warn in the seat's window that the request `was routed to` another model, so look for that in the kept screens. That was read and not run.

**Models beside the turns.** Claude Code's own totals, kept as it ends, also name the models it called beside the seat's turns. Any but the seat's own is a finding. The run of 2026-12-21 showed `claude-haiku-5-5` there, and the profile has turned off the call it very likely came from since ([#152](https://github.com/joeloverbeck/campaign-unfolded/issues/152)). The sitting of 2026-12-22 ([#118](https://github.com/joeloverbeck/campaign-unfolded/issues/118)) showed no Haiku model there. A Codex conversation names no model called beside the seat's turns, and Claude Code's has no totals before the client first ends: `not kept` leaves such models unknown.

`drive` reads the form that conversations of Codex 0.177.3, 0.177.4 and 0.179.0 and of Claude Code 2.1.346, 2.1.348 and 2.1.353 have. If it says `not found:` of a typed line that a client's screen shows, of a model's answer though its seat has called the table, or of the tools offered, that client now keeps another form: judge the lines by the screens, and report the models and the tools as not known.

**What woke each seat.** `campaign-table --waits`, in [step 9](#9-after-the-run), gives each wake with its time and cause, and `commands.txt` the time of each of your commands, which places the wake in its step. Only [the listed events](free-play-sitting.md#the-listed-events) may wake a seat, and the table closing or the client ending is no wake. The report's session numbers are no sign of a fresh session: a client that comes back in its own session may keep its number or get another. A wait `answered at once: woken` names no cause. Something was already there for the seat: work, such as a second question, the answer to its own question, or the end of the scene. The other seats' calls just before it show which, or your own in `commands.txt`, since `--waits` leaves out what you do at the window.

### 1. Start

```sh
date -u +%FT%TZ
"$RUN/start" --set-up sitting-117 --free-play --play ilse \
  --hand-over gm=claude --hand-over garrow=claude --hand-over maren=codex \
  --store ~/.local/share/campaign-unfolded/sitting-117.sqlite &&
"$RUN/drive" arrived &&
"$RUN/drive" told "'s inspection after its first call passed." "'s client is up."
"$RUN/drive" seats; "$RUN/drive" screens 1-started
```

Write down the start time, which begins the 30 minutes, and each seat's conversation.

### 2. Play beat 1

Play Ilse in character, and pass in each beat: an attempt would add clarifications and checks, which this run does not judge. Steer no other seat.

```sh
"$RUN/drive" until gm "opened beat 1" &&
"$RUN/drive" type composer:words "Is anyone awake in there?" &&
"$RUN/drive" press composer:pass &&
"$RUN/drive" look
```

The words are an example. Letters, digits, spaces and `! @ ( ) , . ' " ; : / ? -` can be typed. See that `composer words` is what you meant and `composer ready` is `True`, then:

```sh
"$RUN/drive" press composer:send
```

### 3. Leave in the middle of beat 2

```sh
"$RUN/drive" until gm "opened beat 2" &&
"$RUN/drive" type composer:words "Hold the lantern low." &&
"$RUN/drive" until either "has had their say" && {
  "$RUN/drive" seats; "$RUN/drive" screens 3-leaving
  "$RUN/drive" press leave-for-now
} &&
"$RUN/drive" told "Everything is saved and closed" "campaign ended with status 0."
```

This leaves Ilse's say unsent, and leaves as soon as one companion has had their say, even if the other is still thinking: that is how an owner leaves. A companion the rail shows as `elsewhere` is not waited for, since the window tells no say of theirs; with both elsewhere, it leaves at once. Write down the rail's status of each seat as you left, each seat's conversations, and any seat whose client `did not end at Ctrl-C`.

### 4. See that nothing is left

```sh
"$RUN/drive" left
```

See `Nothing of sitting-117 runs or lies there.` Otherwise write down each line, then end each process on a line that begins `process` with `kill` and its number. A process that is `not the sitting's` only names its files or works in its folder, as an editor or a shell of the owner's or yours may: leave it. For a process that names neither, look at what started since the run did, and write it down without ending it, since the owner's own sessions and yours are in the same list:

```sh
ps -u "$USER" -o pid,ppid,lstart,args | grep -E '[c]laude|[c]odex|[c]ampaign-' | cut -c1-180
```

### 5. Come back

```sh
"$RUN/start" &&
"$RUN/drive" arrived &&
"$RUN/drive" told "'s inspection after its first call passed." "'s client is up."
"$RUN/drive" seats; "$RUN/drive" screens 5-returned
```

See beat 2 still open, `Ilse Varrow: say owed`, what was said before you left, and your unsent words under `composer words`. Write down, for each seat, whether it [went on with its own session or got a fresh one](#the-run), and the lines typed.

### 6. Finish beat 2

```sh
"$RUN/drive" press composer:pass &&
"$RUN/drive" press composer:send &&
"$RUN/drive" until gm "opened beat 3"
```

Two beats are now played.

### 7. End one client of each kind, and bring it back

Garrow's first, which is Claude Code:

```sh
"$RUN/drive" look; "$RUN/drive" seats
"$RUN/drive" end garrow
"$RUN/drive" told "Garrow Teague's client has ended" &&
"$RUN/drive" until garrow "seat is empty" &&
"$RUN/drive" press bring-back &&
"$RUN/drive" told "Garrow Teague is back at the table." &&
"$RUN/drive" arrived
"$RUN/drive" seats; "$RUN/drive" screens 7-garrow
```

`end` sends SIGTERM to the one process that the launcher in the seat's window waits for, which is the client, and to nothing else: the table and the other seats see a client that dropped. It then names any process of that client still running, which is a finding. End only a client whose seat has arrived: one that has not called the table since it started gets a fresh session at once, without a press. If the window is still open after 10 seconds, write that down and run `"$RUN/drive" end garrow --kill`.

See `Garrow Teague’s seat is empty` and `press: bring-back (Garrow Teague)` in the window before the press. While Garrow is elsewhere the panel alone says so, and his card in the rail stays `elsewhere`. No other seat may be empty.

Then the same for Maren's, which is Codex, with `maren` in place of `garrow` and `Maren Esk` in place of `Garrow Teague`. Bring one seat back before you end the next: with two empty at once, the agent seat refuses to press either of two controls of one name. If a second client ends by itself, press `leave-for-now` and do step 5 again, which brings every seat back. Write down for each what its rail showed as you ended it, and whether it went on with its own session or got a fresh one.

### 8. End the scene

```sh
"$RUN/drive" until garrow "has had their say" &&
"$RUN/drive" until maren "has had their say" && sleep 20
"$RUN/drive" screens 8-ending
"$RUN/drive" press end-scene &&
"$RUN/drive" look 0
```

Leave Ilse's say owed, so that both companions and the GM are waiting for the table when the end comes. For a companion elsewhere the window does not tell whether they have had their say: `until` goes on without it, and their screen in `8-ending` shows whether they were waiting. At the ceiling, begin with `screens` instead. See the window ask whether to end it for the whole party, then:

```sh
"$RUN/drive" press end-it-for-everyone &&
"$RUN/drive" told "Every seat's client is closed."
"$RUN/drive" look 2; "$RUN/drive" seats closed
"$RUN/drive" press close-window &&
"$RUN/drive" told "Everything is closed, and the scene has ended" "campaign ended with status 0."
date -u +%FT%TZ
```

See in the terminal how each seat's client closed: `its session has read the ending` is what the design expects, and any other reason is a finding.

### 9. After the run

```sh
S=~/.local/share/campaign-unfolded/sitting-117.sqlite
"$RUN/drive" left
"$RUN/drive" seats closed > "$RUN/seats.txt"
target/debug/campaign-table --free-play --beats --store "$S" > "$RUN/beats.txt" &&
target/debug/campaign-table --waits --store "$S" > "$RUN/waits.txt" &&
CHANGED=$(find ~/.local/share/campaign-unfolded -type f -newer "$RUN/before" \
  ! -path '*sitting-117*' ! -path '*/clients/*') &&
echo "The owner's files that changed: ${CHANGED:-none}"
```

See nothing left, as in step 4, and `The owner's files that changed: none`. Those are the kept look, the list of tables and every other table. If it names a table that the owner played meanwhile, say so. `clients/` is left out because the two clients keep their own state there for every table.

Leave the store and the run's folder where they are. The conversations are private: post none of them.

## What to record

Post one comment on #117, and no private path or conversation text beyond the public scene:

- Each client's version, model and effort from `--readiness`, and that the owner checked each account's billing, with the date.
- For each seat, the models that answered with their counts, and any other in its client's own totals, from `seats`.
- The start and end times, the beats played, and whether this was the run or the repeat.
- For each seat at each of steps 1, 3, 5, 7 and 8, one row: its own session or a fresh one, and which of [the signs](#the-run) showed it; any line typed wrongly; what woke it since the row before; how its client closed; any process left running.
- Any wake outside the listed events, from `waits.txt`.
- For each seat, the tools beyond its own that its client was offered and called, or that they are not known.
- Every seat's client that did not end at Ctrl-C, that was killed, or that did not read the ending.
- Any warning, update, offer or interruption, and any stop with its reason.
- Whether the owner's look and other tables stayed as they were, from step 9.
- [What the agent seat leaves unproved](#the-seats-and-the-window).
