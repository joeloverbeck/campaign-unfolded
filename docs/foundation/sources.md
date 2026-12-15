# Source register and evidence limits

The product requirements originated in *Agent RPG — Product Requirements Specification*, v1.0, 11 December 2026 (SHA-256 `f4a21631e2e421bc547322b1a417c094f18ce99be6a45c0129987fc129f651e3`). The canonical project edition is organized by decision in the [foundation index](README.md).

The founding research consulted these sources on 11 December 2026. Publisher statements establish what products contain; comparisons and architecture recommendations are founding design judgments. Official client documentation and local CLI help establish available interfaces, not proof of this application's integration. Some Free League sources were read through search-indexed publisher text after direct retrieval failed; G0 requires the complete actual files.

| Ref | Source | Use and limits |
| --- | --- | --- |
| S01 | [unfolded-tabletop README, examined revision](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/README.md) | Mechanism boundaries, reuse and immutable pin requirements. |
| S02 | [unfolded-tabletop `agent-players/src/folder.rs`](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/agent-players/src/folder.rs) | Existing profile generation, shared folders and explicitly limited sandbox observations. |
| S03 | [unfolded-tabletop `agent-players/src/seats.rs`](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/agent-players/src/seats.rs) | Seat claims, holders, waiting/submission behavior and policy left to the consumer. |
| S04 | [unfolded-tabletop ADR 0001](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/docs/adr/0001-agent-sessions-are-woken.md) | Event-driven waiting intent and measured client behavior; not a new verification of its maximum duration. |
| S05 | [Free League: Forbidden Lands](https://freeleaguepublishing.com/games/forbidden-lands/) | Exploration/survival positioning and continuing-world features. |
| S06 | [Free League: Forbidden Lands free quickstart](https://freeleaguepublishing.com/shop/forbidden-lands/free-quickstart-pdf/) | Complete Weatherstone site and included introductory rules. Full paid core corpus was not reviewed. |
| S07 | [Free League: Dragonbane quickstart](https://freeleaguepublishing.com/shop/dragonbane/quickstart-guide/) | Alternative compact fantasy introduction. |
| S08 | [Mongoose: Traveller Starter Pack](https://www.mongoosepublishing.com/products/starterpack) | Science-fiction introductory adventure alternatives. |
| S09 | [Chaosium: Call of Cthulhu quickstart](https://www.chaosium.com/cthulhu-quickstart/) | Investigative-horror alternative. |
| S10 | [Webb & Cesar, *Uncovering Seams in Distributed Play of Tabletop Role-Playing Games* (2019)](https://ir.cwi.nl/pub/29052/Uncovering-Seams-in-Distributed-Play-of-Tabletop-Role-Playing-Games.pdf) | Qualitative evidence for table communication and private channels; not a universal rule for all groups. |
| S11 | [Fate Core: Using Aspects for Roleplaying](https://fate-srd.com/fate-core/using-aspects-roleplaying) | Example of deliberate player/character knowledge separation. |
| S12 | [Zhu et al., *FIREBALL* (ACL 2023)](https://arxiv.org/abs/2305.01528) | Structured state and dialogue connection; does not establish an autonomous full-campaign GM. |
| S13 | [Wu et al., *LongMemEval* (ICLR 2025)](https://arxiv.org/abs/2410.10813) | Memory evaluation categories and retrieval challenges; not an RPG-specific guarantee. |
| S14 | [OpenAI: Authentication](https://learn.chatgpt.com/docs/auth) | Subscription versus API sign-in distinction. |
| S15 | [Claude Code: Authentication](https://code.claude.com/docs/en/authentication) | Supported sign-ins, credential precedence and fallback concerns. |
| S16 | [OpenAI: MCP](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) | Local MCP configuration and tool-call timeouts. |
| S17 | [Claude Code: MCP](https://code.claude.com/docs/en/mcp) | Local server integration and task/wait behavior, to be verified against pinned versions. |
| S18 | [Forbidden Lands Third-Party Tabletop Module License v1.0, 31 March 2026](https://freeleaguepublishing.com/wp-content/uploads/2026/03/Forbidden-Lands-License-Agreement-version-1.0.pdf) | Distribution scope/limits; not legal certification of this app. |
| S19 | [Free League: Open Game Licenses](https://freeleaguepublishing.com/community-content/free-tabletop-licenses/) | Distinction between game-specific supplement licenses and Year Zero SRD licensing. |
| S20 | [MCP specification: transports, revision 2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) | Standard stdio transport reference. Negotiate and pin the protocol version actually supported by installed clients. |
| S21 | [Official Forbidden Lands character sheets](https://freeleaguepublishing.com/wp-content/uploads/2023/09/Forbidden_Lands_Sheets_Color.pdf) | Confirms relevant character/state categories; not a complete rules definition. |
| S22 | [Official Forbidden Lands errata](https://freeleaguepublishing.com/wp-content/uploads/2023/09/FBL-ENG_errata-1.pdf) | Evidence that printing/errata must be pinned; full source-specific implementation remains G0/G3 work. |
| S23 | [Claude Code CLI reference](https://code.claude.com/docs/en/cli-reference) | Client tool/MCP restriction and session options; effective behavior needs testing. |

The research into pacing free play, on 15 December 2026, read S24–S31 through search results and their excerpts. No page was read in full, and S24–S28 are the basis of [PACE-10 to PACE-13](time-and-recovery.md#free-play). S26 and S27 are each one GM's advice. S28 describes custom, not a published rule. S29–S31 were read for alternatives and none was adopted.

| Ref | Source | Use and limits |
| --- | --- | --- |
| S24 | [D&D Basic Rules, Introduction](https://www.dndbeyond.com/sources/basic-rules/introduction), and an [EN World post](https://www.enworld.org/goto/post?id=7549967) quoting it | Outside combat the players need not take turns. The DM listens to every player and then decides how to resolve their actions. |
| S25 | Dungeon World, [Playing the Game](https://roll20.net/compendium/dw/Playing%20the%20Game) and [The GM](https://roll20.net/compendium/dw/Rules:The%20GM), Roll20 compendium | Play is a conversation with no turns or rounds, and the GM ends a description by asking what the characters do. Speech and action are one contribution. |
| S26 | The Angry GM, [Everyone Doing Everything All At Once](https://theangrygm.com/everything-all-at-once/) and [The Declare-Determine-Describe Cycle](https://theangrygm.com/declare-determine-describe/) | Take one action from each player, even “I wait”, and resolve none until every character is accounted for. |
| S27 | The Alexandrian, [GM Don't List #3: Resolution Dithering](https://thealexandrian.net/wordpress/38926/roleplaying-games/gm-dont-list-3-resolution-dithering) | Do not hold a declared action open while others discuss alternatives, and do not resolve in reverse order. |
| S28 | Play-by-post guides: [Arcanum](https://arcanumrpgs.com/blog/play-by-post-dnd/), [Realms of Shod](https://realmsofshod.com/backrooms/guides/play-by-post-dnd), [EN World](https://www.enworld.org/threads/play-by-post-combat-system.218248/), and [RPGnet, Words on a Screen #11](https://www.rpg.net/columns/pbp/pbp11.phtml) | Each player posts once a round, with words and action together, and the GM resolves the round in one post. Their usual remedy for a silent player is to skip them, which PACE-02 forbids. |
| S29 | [EN World, The Caller and the Mapper](https://www.enworld.org/threads/the-caller-and-the-mapper.356094/) | One player tells the referee what the party does. The search did not confirm any rulebook's wording. |
| S30 | [Daggerheart SRD, Core Mechanics](https://nemo-illusionist.github.io/ttrpg_srd_markdown/en/daggerheart/srd-1.0/07_CoreMechanics), a community mirror | An optional rule gives each player tokens to spend on taking the spotlight. Not the publisher's file. |
| S31 | [Year Zero Engine SRD](https://callmepartario.github.io/og-yzesrd), a community copy | Help is declared before the dice are rolled, and one character can oppose another with a roll. The search returned fan copies and summaries, not the publisher's text. Forbidden Lands' own rules remain G3 work. |

The founding research observed `codex-cli 0.172.0-alpha.2` and inspected help for MCP, resume, profiles and sandboxing without authenticating a client. G1 must exercise the versions actually chosen for play. Prior Unfolded seat experience provides a starting point for that test. Whether the RPG meets its isolation and continuity requirements remains open.
