# Campaign artwork

Launch a development session from the checkout root with `vectorcraft-cli`, `figcraft-cli` and `effectcraft-cli` on your PATH. Claude Code reads the project’s [.mcp.json](../.mcp.json). Codex reads [.codex/config.toml](../.codex/config.toml) in a trusted checkout. Start a fresh session to load changed registrations and approve the project servers if your client prompts.

The three editors run over stdio with the checkout as their read root and `art/` as their write root. Save editable studies and their review exports together here, using original or redistribution-cleared material. Private campaign sources and artwork belong in the configured private data directory outside the checkout. Live GM and PC profiles must exclude these development servers. [Private data and seat isolation](../docs/foundation/private-data.md)

For design work, follow the [pre-spec visual review](../docs/foundation/engineering.md#visual-direction-before-a-spec). Each review is a folder under `rounds/`, whose README shows the alternatives and records the owner's choice. The first is [the table in conversation](rounds/01-conversation/README.md). Typefaces that a study's FigCraft file needs are in [`fonts/`](fonts/README.md), with their licences.

## Build scripts

A round's studies can be built by scripts kept beside them, which drive the same three editors over stdio. The first round's are in [rounds/01-conversation/build](rounds/01-conversation/build/), and [its notes](rounds/01-conversation/README.md#build-scripts) say how to run them.

## Editor pitfalls

- **Listing commands:** pass `brief: true` (EffectCraft: `compact: true`), then ask for one command by its exact id. A listing without it returns every parameter of every match.
- **Colours:** VectorCraft takes `#RRGGBB` and refuses eight digits. FigCraft takes both.
- **VectorCraft's `document.export`** takes no `options` parameter. `document.formats` lists what each format takes.
- **FigCraft's `export`** writes into an existing folder. Create the folder first.
- **Previews:** the editors write under `art/` only. Send previews to the round's `tmp/` folder, which Git ignores.
- **EffectCraft's anchor** is the property `transform/anchor`.
- **EffectCraft project files** save absolute paths. Write them relative to the project's folder before committing, as the first round's `finish_project.py` does. `scripts/check-docs` fails on a home path under `art/`.
