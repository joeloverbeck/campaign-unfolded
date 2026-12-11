# Campaign Unfolded

A traditional tabletop RPG for Ubuntu, designed for a human player who wants to sit down with the same companions again and discover what the GM has in store. You create the characters and choose whom to play. Independent Claude Code or Codex sessions take the other seats and run the adventure. The table remembers what each character did, lost, promised and learned.

The first target is a bounded expedition to **Weatherstone** using **Forbidden Lands, first edition**. A retreat can end the expedition. Its consequences carry into the next adventure. The application is public and the owner supplies the books and campaign privately.

**Project stage.** This repository holds the founding decisions and the first text table from the [G1 seat trial](https://github.com/joeloverbeck/campaign-unfolded/issues/11). The table plays one short original scene at a console. Agent seats are not yet reachable from Codex or Claude Code.

- For the intended experience and scope, read [Product and scope](docs/foundation/product.md).
- To design a change, open the [foundation index](docs/foundation/README.md) and [Unfolded reuse policy](docs/foundation/engineering.md).
- For the next source and feasibility decisions, read [The first expedition](docs/foundation/first-expedition.md) and [Release gates](docs/foundation/gates.md).
- For work selection and publication, see [GitHub Issues](https://github.com/joeloverbeck/campaign-unfolded/issues), [pull requests](https://github.com/joeloverbeck/campaign-unfolded/pulls) and the [root agent instructions](CLAUDE.md).

## Play the original scene

You need Ubuntu with `rustup` and a C compiler (`build-essential`). The checkout's `rust-toolchain.toml` selects Rust 1.100.0. The scene is original and needs no private input. From the checkout, run:

```sh
cargo run --locked -p campaign-table -- --pc ilse
```

Before you type, the table shows the PC you are playing, who can hear you and the decision that needs your response. Type what your PC says, `/choose N` to answer with option N, `/stop` to end the scene for the party or `/quit` to leave. Use `--pc garrow` to play the other PC.

The table lives at `$XDG_DATA_HOME/campaign-unfolded/original-scene.sqlite`, or under `~/.local/share` when `XDG_DATA_HOME` is unset. Only you can read it. A later launch resumes the same table, including an open decision. Use `--store PATH` to keep a table elsewhere. A new path starts the scene afresh.

The seat-bound MCP tools (`get_context`, `speak` and `choose_option`) and a seat claim through `unfolded-agent-players` are exercised in the workspace tests through the table's in-process entry point. Codex and Claude Code sessions cannot join a running table yet. Its local socket waits for the shared transport to be separated from Bevy upstream.

## Preparation and checks

Use the [party archive inventory](docs/foundation/private-data.md#inspecting-a-private-party-archive) for a spoiler-free readback of an owner-supplied ZIP. Its regression tests run on invented documents with `cargo test --locked --manifest-path tools/party-readback/Cargo.toml`.

Run `scripts/check-workspace` to check the Rust workspace. It runs formatting, Clippy and the tests. It also confirms that every unfolded-tabletop package comes from one revision and that nothing in the workspace reaches Bevy.

Run `scripts/check-docs` with Lychee 0.24.2 on your path to check local links and heading anchors in the project's Markdown. CI installs the pinned Linux release and runs the same command. All three checks run without private inputs.

## Licensing and upstream material

Original repository material uses the [MIT license](LICENSE). The constitution is adopted from [principles-for-repos, revision 2026-11-28.1](https://github.com/joeloverbeck/principles-for-repos/tree/d46a230a7b0da7519df20d6c8b56e4942c4be2ca/docs/principles), using its [upstream MIT option](https://github.com/joeloverbeck/principles-for-repos/blob/94ec814baf5f97e2263f54ccd32d43abb4715220/LICENSE-MIT). Game titles identify the intended private play material. Rights and provenance for each game component are assessed separately at G0.

The engineering and productivity skills in `.claude/skills/` come from [Matt Pocock's skills at de544d8](https://github.com/mattpocock/skills/tree/de544d8daf3a6da0c6e55fee8b0c136bef0b1b8e/skills) with their [upstream MIT notice](LICENSE-mattpocock-skills). Codex discovers the same files through `.agents/skills`.
