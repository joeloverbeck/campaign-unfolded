# Campaign artwork

Launch a development session from the checkout root with `vectorcraft-cli`, `figcraft-cli` and `effectcraft-cli` on your PATH. Claude Code reads the project’s [.mcp.json](../.mcp.json). Codex reads [.codex/config.toml](../.codex/config.toml) in a trusted checkout. Start a fresh session to load changed registrations and approve the project servers if your client prompts.

The three editors run over stdio with the checkout as their read root and `art/` as their write root. Save editable studies and their review exports together here, using original or redistribution-cleared material. Private campaign sources and artwork belong in the configured private data directory outside the checkout. Live GM and PC profiles must exclude these development servers. [Private data and seat isolation](../docs/foundation/private-data.md)

For design work, follow the [pre-spec visual review](../docs/foundation/engineering.md#visual-direction-before-a-spec). Each review is a folder under `rounds/`, whose README shows the alternatives and records the owner's choice. The first is [the table in conversation](rounds/01-conversation/README.md), and the second is [the journal and the sitting](rounds/02-journal/README.md). A folder can also hold further states of an accepted direction, with no alternatives, as [each character's perspective](rounds/03-perspective/README.md) does. Typefaces that a study's FigCraft file needs are in [`fonts/`](fonts/README.md), with their licences.

## Build scripts

A round's studies can be built by scripts kept beside them, which drive the same three editors over stdio. The first round's are in [rounds/01-conversation/build](rounds/01-conversation/build/), and [its notes](rounds/01-conversation/README.md#build-scripts) say how to run them. The second round's, in [rounds/02-journal/build](rounds/02-journal/build/), reuse the first's, and those in [rounds/03-perspective/build](rounds/03-perspective/build/) reuse both.

## Editor pitfalls

What the first round met, on 2026-12-15:

- **Listing commands:** pass `brief: true` (EffectCraft: `compact: true`), then filter by the exact id of the command you need. A FigCraft listing for `font` without it came to 22,000 characters.
- **Colours:** give VectorCraft `#RRGGBB`. It refused the eight-digit `#00000066`. FigCraft's instructions accept both forms.
- **VectorCraft's `document.export`** refused an `options` parameter. Its error names `document.formats` for what each format takes.
- **FigCraft's `export`** failed when the target folder did not exist. Create the folder first.
- **Previews:** `art/` is the write root of all three editors, and EffectCraft refused a preview path outside it. Send previews to the round's `tmp/` folder, which Git ignores.
- **EffectCraft's anchor** is the property `transform/anchor`. It refused `transform/anchorPoint`.
- **EffectCraft project files** save absolute paths. Write them relative to the project's folder before committing, as the first round's `finish_project.py` does. The editor reopened such a project with no missing file. `scripts/check-docs` fails on a home path in a file under `art/`, and does not look inside a packed file such as a `.figcraft` study.
