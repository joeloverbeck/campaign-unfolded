# Round 2: the journal and the sitting

This round is the [visual direction review](../../../docs/foundation/engineering.md#visual-direction-before-a-spec) for the next spec, *a sitting at the window from start to stop, with a journal* ([#82](https://github.com/joeloverbeck/campaign-unfolded/issues/82) and [#83](https://github.com/joeloverbeck/campaign-unfolded/issues/83)). It asks: where does the owner's journal stand beside the conversation, and where do leaving, ending the scene and an empty seat belong?

**Selection: F, the notebook and the sitting.** The owner selected it on 16 December 2026, after three looks on that day.

1. **A, B and C.** The owner preferred A's journal, because it shows several whole notes at once and the conversation stays in the centre. For leaving, ending and an empty seat they preferred C's panel: it uses a side of the window that stood empty, and it explains each choice.
2. **D and E,** the merges. The owner preferred E's panel, which speaks of seats only when one is missing, but wanted it at the upper right, where D has it.
3. **F** drew that, and the owner selected it.

[A sitting at the window](../../../docs/foundation/playing.md#a-sitting-at-the-window) records what the owner decided about how it behaves.

## The moment shown

Every board continues the first round's public scene, *The Ford at Hollin's Reach*, in the layout that round selected. Every line is original to these studies. You are playing Ilse Varrow in beat 4, and your say is owed. You have selected some of the GM's words about a horn. Garrow's seat has just gone empty. Your journal holds eleven notes, some kept from the conversation and some your own.

Each direction is also drawn in the smallest window, 1280×720 at the window's own scale, in a state of its own: a note being edited, leaving, or ending.

## F. The notebook and the sitting, selected

| Moment | Dark | Light |
|---|---|---|
| A seat has gone empty | [dark](f-notebook-and-sitting-dark.png) | [light](f-notebook-and-sitting-light.png) |
| Everyone is at the table | [dark](f-notebook-and-sitting-everyone-dark.png) | [light](f-notebook-and-sitting-everyone-light.png) |
| A seat still arriving as the sitting starts | [dark](f-notebook-and-sitting-arriving-dark.png) | [light](f-notebook-and-sitting-arriving-light.png) |
| Ending the scene, asked once more | [dark](f-notebook-and-sitting-asked-dark.png) | [light](f-notebook-and-sitting-asked-light.png) |
| The scene has ended | [dark](f-notebook-and-sitting-ended-dark.png) | [light](f-notebook-and-sitting-ended-light.png) |
| The smallest window | [dark](f-notebook-and-sitting-smallest-dark.png) | [light](f-notebook-and-sitting-smallest-light.png) |

![F in the dark theme, with Garrow's seat empty](f-notebook-and-sitting-dark.png)

![F in the light theme, with everyone at the table](f-notebook-and-sitting-everyone-light.png)

- **The journal is A's.** A narrow stitched page on the left holds whole notes, one under another, each under its label. The conversation never moves. [A's clip](a-margin-notebook-keeping.mp4) shows words being kept.
- **The sitting panel** stands at the upper right. It holds leaving, ending, the text size and the theme. It names a seat only while that seat is missing or arriving.
- **The rail** holds the scene and its seats, and nothing else. An empty seat's card turns to a dashed outline there. Its "Bring back" is in the panel.
- **A character sheet,** when it comes, goes below the panel.

The owner saw the first two moments before selecting. For the smallest window the owner had seen D and E, not F. The arriving, asked-again and ended moments were drawn after the selection, from decisions the owner had already made.

## The other directions

| Direction | What it is | Easier | Harder |
|---|---|---|---|
| [A. The margin notebook](a-margin-notebook-dark.png) | F's journal. "Leave" and "End the scene" in the rail, and "Bring back" on the empty seat's card. | Several whole notes in sight; the conversation stays still. | Long notes wrap often. The rail is busy. |
| [B. The open book](b-open-book-dark.png) | A full page facing the conversation, opened and [closed](b-open-book-closed-dark.png). One "Leave the table" button. A strip over the conversation for an empty seat. | Room to read and write. | The conversation moves each time the book opens or closes. No room for a sheet. The strip puts a matter of setup in the conversation. |
| [C. The index and the card](c-index-and-card-dark.png) | One line for each note, with the chosen one open beneath, and a sitting panel at the right. | Many notes found quickly; leaving and ending are explained. | One note readable at a time. The busiest of the three. |
| [D. The notebook and the table](d-notebook-and-table-dark.png) | A's journal with C's whole panel. | Every seat's state in one place. | Repeats the seats the rail already shows. |
| [E. The notebook and the quiet corner](e-notebook-and-corner-dark.png) | A's journal with a smaller panel at the lower right. | The calmest rail. | The owner did not like the panel's place. |

Each of A, B and C has a clip of words being kept, with six of its frames on one sheet: [A](a-margin-notebook-keeping.mp4) ([frames](a-margin-notebook-keeping-frames.png)), [B](b-open-book-keeping.mp4) ([frames](b-open-book-keeping-frames.png)) and [C](c-index-and-card-keeping.mp4) ([frames](c-index-and-card-keeping-frames.png)).

## What the studies do not show

- **The size the window draws today.** The owner's display is 6144×3456 at scale 2, so 3072×1728 logical pixels, and each pixel of a board stands for one of those. The boards give the conversation 1380 of the 3072. The window's constants give it 720 logical pixels at its first text size and 1080 at its largest. This was read from the code, not measured in a running window. The owner decided that the spec brings the window to the boards' size.
- **The journal and the panel folded away,** when the sides are too narrow. The owner accepted that in words, without a drawing.
- **The dice tray open.** It reaches past the conversation on both sides today. With the journal and the panel there it has less room, and the spec decides how it fits.
- **Undoing a deleted note,** and selecting words from the keyboard.

## Sources and exports

| File | What it is | Made with |
|---|---|---|
| `elements/` | The marks this round adds, in both themes, with their `.vectorcraft` sources: keeping, a note, going to a moment, moving, deleting, an empty seat, leaving, ending, the journal, A's stitched spine, B's ribbon and C's tab. | VectorCraft CLI 0.25.3 |
| `journal.figcraft` | Every board, with live text. | FigCraft CLI 0.20.0 |
| `*-dark.png`, `*-light.png` | The boards exported at their own size. | FigCraft CLI 0.20.0 |
| `keeping-words.ecproj` | Three compositions of 3072×1728 at 30 frames a second, for A, B and C. Its footage paths are relative to this folder. | EffectCraft CLI 0.26.0 |
| `motion/` | The footage of the compositions: boards and pieces exported from FigCraft, and `b-column.png`, cut from `b-closed.png` with a script. | FigCraft CLI 0.20.0 |
| `*-keeping.mp4`, `*-keeping-frames.png` | The clips, and six frames of each. | EffectCraft CLI 0.26.0 |
| `build/` | The scripts that built all of it, over the first round's `artmcp.py`, `dsl.py`, `content.py` and `boards.py`. | Python 3 with Pillow |

The versions are what each editor reported on 2026-12-16.

### Build scripts

Run the scripts from this round's `tmp/` folder, which Git ignores:

```sh
mkdir -p tmp && cd tmp
python3 ../build/gen_marks.py marks.json
python3 ../../01-conversation/build/mcp_client.py vectorcraft marks.json
python3 ../build/name_marks.py
python3 ../build/build_boards.py nosave f     # previews in tmp/; `save` writes the study file and the stills
python3 ../build/build_motion.py final
python3 ../build/finish_project.py keeping-words.ecproj 1 2 3
```

| Run, in this order | What it builds |
|---|---|
| `gen_marks.py`, `mcp_client.py`, `name_marks.py` | The marks in `elements/`. `name_marks.py` names them by their order in `gen_marks.py`, so a new mark goes into both |
| `build_boards.py save`, with any of `a b c d e f` | Those directions and their further states, in `journal.figcraft` and as stills |
| `build_motion.py final` | The footage in `motion/`, the three clips and their frame sheets |
| `finish_project.py` | An empty render queue and relative footage paths in the motion project |

`journal_content.py` holds the journal's notes, and `journal.py` the boards.
