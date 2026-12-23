# Each character's perspective: further states of the accepted window

These boards are for the next spec, [each character's perspective](../../../docs/foundation/playing.md#each-characters-perspective), in which each player is told only what their own character perceives. They ask: what does the accepted window show when the party divides?

They offer no alternatives. On 23 December 2026 the owner decided that the directions already accepted cover this: [the script table](../01-conversation/README.md#g-the-script-table-selected) and [the notebook and the sitting](../02-journal/README.md#f-the-notebook-and-the-sitting-selected). Everything not named below stands as those rounds have it. The owner approved these boards the same day.

## The moments shown

The boards continue the earlier rounds' public scene, *The Ford at Hollin's Reach*. You are playing Ilse Varrow. Every line is original to these studies.

| Moment | Dark | Light |
|---|---|---|
| **Together**, beat 4. The whole party is at the landing, and Ilse is writing a question. | [dark](together-dark.png) | [light](together-light.png) |
| **Apart**, beat 6. Garrow has gone up the bank. Ilse and Maren are at the landing. | [dark](apart-dark.png) | [light](apart-light.png) |
| **Alone**, beat 9. Ilse is on the raft, and has had her say. | [dark](alone-dark.png) | [light](alone-light.png) |

![The party apart, in the dark theme](apart-dark.png)

![The party together, in the light theme](together-light.png)

![Ilse alone, in the dark theme](alone-dark.png)

## What is new

- **Where you are** stands under the scene's name and in each beat's rule.
- **A companion elsewhere** keeps their place in the rail's order, faded, without a card or a say.
- **What only you notice** has the broken outline and the lock that a whisper to you has.
- **Words from another place** come under the speaker's name with a faded token, the place they came from, and a mark of a sound. A sound without words comes from the GM with the same mark.
- **A whisper beside you** is one line: who whispers to whom, and that you cannot make out the words. What you can see of that companion's attempt stands under it.
- **An attempt has two fields** in the composer: what the companions here see you do, and what only the GM is told. Either will do alone. In the conversation, your own hidden part stands under your attempt in the broken outline.
- **A question** is always between you and the GM, so its switch is gone.
- **Your own roll** says that only you and the GM see it. A companion's roll is not shown at all.
- **A pass** is shown to you alone.
- **Waiting** names nobody in the composer, and says the same until something reaches you. The rail still shows whether a companion beside you owes a say. A beat in which nothing changed for you says so in one line.
- **“Whisper to…”** replaces “Privately to…”.

The order of says, which the first round wrote as “said first”, is not shown. It would count companions who are elsewhere.

## What the studies do not show

- **A companion in hiding, or one who slipped away unnoticed.** The window shows them as your character believes, so these look like the states above.
- **The dice tray open, and the GM's clarification.** They stay as [the first round](../01-conversation/README.md) drew them, for that player alone.
- **An attempt with only a hidden part.** The first field is then empty.
- **An attempt while you are alone.** It has one field, because nobody but the GM would read the other.
- **Other sizes.** The boards are 3072×1728, the owner's display at scale 2.

## Sources and exports

| File | What it is | Made with |
|---|---|---|
| `elements/` | The two marks these boards add, in both themes, with their `.vectorcraft` sources: something heard, and a whisper. | VectorCraft CLI 0.25.3 |
| `perspective.figcraft` | Every board, with live text. | FigCraft CLI 0.20.0 |
| `*-dark.png`, `*-light.png` | The boards exported at their own size. | FigCraft CLI 0.20.0 |
| `build/` | The scripts that built all of it, over the build scripts of both earlier rounds. | Python 3 |

The versions are what each editor reported on 2026-12-23.

### Build scripts

Run the scripts from this folder's `tmp/` folder, which Git ignores:

```sh
mkdir -p tmp && cd tmp
python3 ../build/gen_marks.py marks.json
python3 ../../01-conversation/build/mcp_client.py vectorcraft marks.json
python3 ../build/name_marks.py
python3 ../build/build_boards.py nosave apart     # previews in tmp/; `save` writes the study file and the stills
```

`build_boards.py save` with no names builds all three boards. With names it writes a study file that holds only those. `name_marks.py` names the marks by their order in `gen_marks.py`, so a new mark goes into both.
