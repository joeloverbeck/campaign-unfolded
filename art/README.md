# Campaign artwork

Launch a development session from the checkout root with `vectorcraft-cli`, `figcraft-cli` and `effectcraft-cli` on your PATH. Claude Code reads the project’s [.mcp.json](../.mcp.json). Codex reads [.codex/config.toml](../.codex/config.toml) in a trusted checkout. Start a fresh session to load changed registrations and approve the project servers if your client prompts.

The three editors run over stdio with the checkout as their read root and `art/` as their write root. Save editable studies and their review exports together here, using original or redistribution-cleared material. Private campaign sources and artwork belong in the configured private data directory outside the checkout. Live GM and PC profiles must exclude these development servers. [Private data and seat isolation](../docs/foundation/private-data.md)

For design work, follow the [pre-spec visual review](../docs/foundation/engineering.md#visual-direction-before-a-spec). Each review is a folder under `rounds/`, whose README shows the alternatives and records the owner's choice. The first is [the table in conversation](rounds/01-conversation/README.md). Typefaces that a study's FigCraft file needs are in [`fonts/`](fonts/README.md), with their licences.
