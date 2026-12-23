# Architecture and the seat interface

These are recommended implementation boundaries. Specs must justify choices against the [Unfolded ecosystem](engineering.md) and the first real consumer. The privacy, rules, persistence and billing requirements apply to every implementation.

## Candidate architecture and shared mechanisms

### Architecture

Use a Rust domain server that can run without Bevy, a Bevy desktop client, and thin seat-bound MCP bridges. The server owns the campaign. Closing an MCP subprocess does not delete or independently reset the game.

```mermaid
flowchart TD
    UI["Bevy desktop"] --> Core["Rust campaign server"]
    Agents["Independent GM and PC sessions"] --> Bridge["Seat-bound MCP bridges"]
    Bridge --> Core
    Prep["Private content preparation"] --> Packs["Validated content packages"]
    Packs --> Core
    Core --> Rules["Rules adapter"]
    Core --> Views["Audience projections and retrieval"]
    Core --> Store["Private event and state store"]
    Store --> Export["Filtered transcript export"]
```

Suggested workspace boundaries, not a demand for one crate per concept:

| Component | Purpose |
| --- | --- |
| Domain/core | IDs, commands, decisions, events, authority, canonical state, session/adventure lifecycle. |
| Rules adapter | Selected RPG's legal choices, checks, action sequencing, state transitions and spatial requirements. |
| Persistence/content | Transactional storage, snapshots/migrations, private package loading, source references and local retrieval. |
| Server/seat gateway | Local transport, authentication, audience filtering, request idempotency, waiting and handover. |
| MCP bridge/tools | Client-facing schemas and seat-scoped calls to the same server. |
| Desktop | Bevy conversation UI, sheets, maps, owner controls and input translation. |
| Preparation/export utilities | Rust command-line tools for package validation, readiness reports, transcript/audio manifests and diagnostics. |

Prefer transactional SQLite for canonical events, workflow state and current projections, with portable JSON/NDJSON exports and checksummed content packages. This is an implementation recommendation, not an instruction to duplicate a database and file-based save system. If another storage design is chosen, it must demonstrate the same atomicity and recovery requirements.

Use Rust for the application's code and maintained tooling. A necessary external native PDF/OCR utility is acceptable as a documented preparation dependency; it must not become an undeclared separately billed service. Avoid requiring a Python or Node application service to run the game.

Keep rule-specific behavior out of the generic transport and transcript format. Start with one real adapter and extract shared behavior only when evidence warrants it. Do not build an unconstrained universal rules DSL before one adventure works.

### What unfolded-tabletop already supplies

Repository examined at commit `ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80` (11 December 2026). It deliberately shares bounded mechanisms and leaves game policy with consumers. [S01](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/README.md)

| Mechanism | Reuse assessment |
| --- | --- |
| `unfolded-agent-players::seats` | Candidate for claims, submission/wait bookkeeping and stale-session handling. RPG-specific decisions, secrecy and scheduling remain new work. [S03](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/agent-players/src/seats.rs) |
| `unfolded-agent-players::client` | Candidate for local client requests and connection identity handling. |
| `unfolded-agent-players::folder` | Useful launch-profile precedent; not an adequate per-character isolation boundary as-is. [S02](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/agent-players/src/folder.rs) |
| `unfolded-seat-client` / protocol | Reuse compatible transport mechanisms if they fit a headless campaign server; do not force a rendered-table API onto chat. |
| `unfolded-random` | Candidate for deterministic tests or concealed seeded mechanics. Evaluate predictability and access requirements; never expose hidden seed/state. |
| `unfolded-record-replacement` | Candidate for standalone file snapshots/exports when needed. It does not by itself establish an atomic event-store transaction. |
| Render/assets/text mechanisms | Adopt only those that solve a demonstrated desktop need. Card geometry, shuffle animations and table camera are unnecessary. |

The source currently has a `Human` seat-holder variant and shares some same-client session folders. The new game must keep controller identity behind its administrative boundary and provide per-seat isolation. Existing settings observations do not prove all read paths are protected. [S02](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/agent-players/src/folder.rs) [S03](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/agent-players/src/seats.rs)

Pin any reused packages to one immutable compatible revision, respect their documented boundaries, and verify the consumer. Reuse does not automatically justify modifying the shared repository or declaring a new universal abstraction. If render features are adopted, follow the repository's version/patch requirements and validate on the target Ubuntu machine. [S01](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/README.md)

### Reuse for the first seat trial

Start the Rust workspace with `unfolded-agent-players`. Exercise its seat registry through a real claim, wait and handover. The registry can cancel an outgoing controller's held submission on takeback. Campaign must retain the underlying decision, any committed result and the view its successor is entitled to receive. A client-supplied session ID helps recognize a session. Campaign authenticates the controller separately and binds its authority to the current seat and epoch.

The shared client can exchange requests with a headless local server. On the server side, the shared transport already handles concurrent connections, held replies, disconnects and orderly shutdown. At the inspected revision its `seat` feature also requires Bevy rendering. If G1 needs this transport in the headless server, first separate its generic listener and transport from the window-wake adapter upstream. Verify the existing consumers and follow the [upstream merge and pin procedure](engineering.md#before-settling-a-spec) before adoption. Keep role authorization, audience filtering and durable decisions in Campaign. [Shared transport at the inspected revision](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/src/agent_transport.rs)

| Checkout and inspected commit | Behavior traced and decision for G1 |
| --- | --- |
| unfolded-tabletop `ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80` | Reuse headless seat bookkeeping and compatible client operations. The wait ADR reports a Codex wait of about 15 minutes under a different approval configuration and a Claude Code background wake. Run the 30-minute case in the actual Campaign profiles. |
| baseball-highlights-unfolded `3fdca9c140a05263ed475160d0964486f0948653` | The manager launcher separates private choices and public in-character talk. Its client tests cover reconnect and persisted conversation. Use the same kind of observation at the Campaign seat. |
| cuba-libre-unfolded `5282c75afe37237e706af3cf03f8698138878727` | The faction client exercises shared claims, waits and takeback. Faction briefs ground choices in current state. Build the RPG's role context from its own sources. |
| arkham-unfolded `d5281780c9b355f79e023da86e243d54c256f623` | Partner tests exercise takeover, disconnected waits and recovery of table talk. Campaign must wake a seat for relevant events regardless of who controls the speaker. |
| netrunner-unfolded `47bbb870b0e54cf112248fcadc25a52a2521fce6` | Perspective-specific observations withhold even option counts derived from hidden state. Fresh-process checks recover pending choices. Use these as precedents for inspecting a returning seat's view. |
| between-tides-unfolded `6e20e933b9efba9d1da64c7e65667b2d311e1fee` | Application tests inspect visible state and legal choices after hidden setup. Exercise the same boundary through the text client and bridge. |
| mudsong `094624072120e01b2e5e3efbe93be7d25dbf426c` | Authored dossiers inform the design and the application presents an opening brief. The inspected path supplies no runtime dossier-to-model handoff to reuse. |

### Reuse for free play and the first window

Inspected on 15 December 2026 for the spec that follows G1 ([#34](https://github.com/joeloverbeck/campaign-unfolded/issues/34)). The owner decided that the conversation panel and the pacing rule stay in Campaign, with no extraction into the shared repository. The owner also decided that Campaign duplicates no behavior the shared repository already holds. Campaign's [`EVID-6` waiver of 2026-12-11](engineering.md#evid-6-waiver-accepted-2026-12-11) covers seat mechanisms only. [Spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40) therefore named each further shared mechanism that the table, the window and their tests consume, and on the same day the owner [widened the waiver](engineering.md#evid-6-waiver-widened-2026-12-15) to them.

- **Typing and scrolling come from Bevy 0.20.0.** Its `EditableText` and `TextInput` widgets take typed text, and `Overflow::scroll_y` with `ScrollPosition` scrolls a panel. Cuba Libre uses both. The shared repository has no text field, scrolling panel, conversation view or typeface loading for Bevy UI.
- **The conversation panel is Campaign's.** Arkham and Baseball Highlights each built a talk panel. Neither shows several speakers, private audiences or attempts, and two cases cannot meet `EVID-6` for a shared one.
- **The pacing rule is Campaign's.** Each sibling's rule for talk depends on which seat the person holds, and [PACE-13](time-and-recovery.md#free-play) rules that out.
- **The two themes are Campaign's.** A search of the Rust sources and manifests of every checkout below found no theme type, palette type, light or dark mode, or use of Bevy's Feathers widgets. Cuba Libre was searched at `38168ec49a58c223fb7c7faa491c7ac60d49f3bf`, to which it had moved, and the others at the commits in the table. Bevy 0.20.0's release notes describe theme tokens in Feathers. Nobody has tried them here, so the spec decides whether the window uses them.

| Checkout and inspected commit | Behavior traced and decision for this spec |
| --- | --- |
| unfolded-tabletop `33d7f658ab73d991fda9c516b33c14e6daff1397` | Campaign pins `0e1f4c46af5ebaf03498c28d712ed006640b8a0c`, and the three merges since then change documents only. `unfolded-lettering` measures and breaks lines for a game that then draws exactly those lines. `capture` writes pictures of a windowless app. `unfolded-dev-tools` reads the pixels of an X11 window and compares two captures. The agent seat drives a game's real table with keys, drags and the wheel, and its keys carry no text. The repository does not test that its window waker wakes a sleeping window. Its window reader speaks X11 only, and nothing in the repository documents Wayland. |
| arkham-unfolded `2509f2db617c854a9f1e13829a5b07256aa2ae93` | Speech boxes beside each portrait fade after a reading time, and a modal panel lists the sitting's talk. Its message box only appends and deletes at the end. Talk limits count partners' messages and never refuse the person, and only the person's message wakes a partner. Campaign reuses none of this: its conversation is the main surface, and its rule cannot favor the person. |
| baseball-highlights-unfolded `6d0e704d41fde300646255e2b51f0dab5e583a71` | The Press Box is the nearest relative: a scrolling transcript that stays at the newest message, an unread count, and a composer whose draft survives a redraw. It holds one person and one manager, with one reply to each message. Its verification guide has a replay that types, scrolls and compares the reading position in an X11 window. Follow those behaviors and that kind of check. |
| cuba-libre-unfolded `459b604ed1c5d06d72d39b4a1895391b9f70819d` | The proclamation composer uses Bevy's `EditableText` and `TextInput`, and the reader scrolls with `Overflow::scroll_y` and `ScrollPosition`. Its native tests type one key for each character, and the application supplies the text those keys lack. An open composer holds the agents' choices, which depends on knowing the person's seat. Follow its use of the widgets and its typing test. Do not copy the hold. |
| netrunner-unfolded `47bbb870b0e54cf112248fcadc25a52a2521fce6` | Labels in scrolling panels and a modal history. No typing and no talk. Nothing further to reuse. |
| between-tides-unfolded `6e20e933b9efba9d1da64c7e65667b2d311e1fee` | No typing, talk or scrolling. Its player aid breaks lines with `unfolded-lettering`, and its typeface notes are the model for [`art/fonts`](../../art/fonts/README.md). |
| mudsong `094624072120e01b2e5e3efbe93be7d25dbf426c` | No typing, talk or scrolling. It draws Bevy UI text on a stage of 3072×1728. The [design studies](../../art/rounds/01-conversation/README.md) use the same size. |

### Reuse for a sitting at the window

Inspected on 16 December 2026 for [the sitting and its journal](playing.md#a-sitting-at-the-window) (#82, #83). Campaign pins unfolded-tabletop `8d470d27906b4ff5ec2986fda3fe673b450331ab`, whose crates offer the same items as the commit below. No checkout starts agents' clients with one command, closes an agent's process, lets a person select displayed text, or keeps a journal. Nothing can be adopted for those, so Campaign builds them, starting from its own `scripts/seat-windows`. Sharing any of them would need a new `EVID-6` waiver.

| Checkout and inspected commit | Behavior traced and decision for this spec |
| --- | --- |
| unfolded-tabletop `98ba6a9b07a84679a329c1778baebb44683bac07` | `unfolded-seat-client`'s `stdio::Session` supervises a child process in its own group and ends it, first gently and then by force. It serves seat games, not agents, and a descendant that detaches escapes it. Investigate it before writing another supervisor. `unfolded-record-replacement` replaces a kept file safely; Campaign does not use it yet. |
| cuba-libre-unfolded `f1b1cbe7bd93d53238b78bad3df0f1e393e822c9` | Seat cards in the window show a seat awaited, at the table or silent, and hand it over or take it back. A person still opens each terminal. Follow the states it tells apart. Its clipboard, Bevy's `system_clipboard` feature with `arboard`, is tried on X11 only. |
| baseball-highlights-unfolded `f675631b359d39790011a568475781d70b46b453` | The Press Box scrolls a transcript and keeps the reader's place. No selection and no notes. |
| arkham-unfolded `7401b9447f3ca7f86da3a648335660956b7906df` | A scrolling panel for the gathering, and a menu of agent partners. No selection and no notes. |
| netrunner-unfolded `39a2cd268cdfb5ab2e25367fcbb476fa42915389`, between-tides-unfolded `c720c5a9fa65bf44ceb480df23f9c0393f70823c`, mudsong `1764c8d25085fc89ead938c2c9db632f54a92820` | Nothing to reuse for this spec. |

Bevy's `EditableText` has a read-only mode that allows selection and copying without edits. Nobody has tried it here.

### Reuse for each character's perspective

Inspected on 23 December 2026 for [each character's perspective](playing.md#each-characters-perspective), at each checkout's `origin/main`. Nothing was run, and open issues, unmerged branches and most native-window tests were not read. No checkout shares a mechanism for who may know what, and none decides by place who sees or hears something, so Campaign builds both. It keeps its own rule that an event names its audience when it is recorded.

No test found treats a counter, a revision, a wake or a delay as something that tells a seat too much. Campaign needs a test of its own for that: two sittings, the same in one seat's place and different elsewhere, must give that seat the same answers, refusals, counts and wakes, also after a restart and a handover.

| Checkout and inspected commit | Behavior traced and decision for this spec |
| --- | --- |
| unfolded-tabletop `00fb846bba163dfc414c080a9d9db202cb907384` | `agent-players/src/seats.rs` leaves out, by its own words, “what is hidden from whom”, and the game supplies each wait's news. Its seats still fit. A game's revision changes with every choice, so it can tell a seat that something happened. Trace what Campaign passes on. |
| poker-unfolded `96ea64b9d3e810fdff70b8d31c7342e9bd04c509` | `tests/game/own_view.rs` changes everything a member cannot know and requires an equal view, and its detector is tried on planted leaks. Follow this pattern. |
| arkham-unfolded `7401b9447f3ca7f86da3a648335660956b7906df` | `tests/partners.rs` requires that a hidden card is refused exactly as one that does not exist. The partner's view is built field by field. Follow both. |
| netrunner-unfolded `6c4047cd4ea1921b830ee3f2ff07d8613468d237` | The history is worded for each viewer when something happens, and each viewer gets an entry. Campaign leaves the entry out, because an entry would say that something happened. |
| baseball-highlights-unfolded `c2895bfee2720262c25666f4ea200c7c163858c7` | A test searches refusals for hidden facts as well as answers. Follow it. |
| cuba-libre-unfolded `9b319fa4c3aac6b0300f65fd3d95ed8c1cea6325` | A test holds a list of the field names a faction's seat may be given. |
| between-tides-unfolded `77035cf72b0a4018b0bdb8edab2cfc72e5a55369` | The view is taken apart without a rest pattern, so a new field cannot pass unnoticed. |
| mudsong `a65d4caca1bc97e401651cbe462677309d228a34` | Nothing to reuse for this spec. |

## Local MCP and command contract

Use a seat-bound local stdio MCP bridge connecting to the campaign server through a private local transport as the initial design. Standard stdio is supported by MCP; a localhost HTTP variant is optional and requires its own access protections. [S20](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)

Every mutating request has an idempotency key and applicable expected view/state revision. Authority is bound to the session. Replies include accepted/pending/refused status and an opaque visible cursor. Paginate history and source queries. Never expose a raw arbitrary-SQL, arbitrary-file-read or arbitrary-file-write tool.

The following names describe the required capabilities; implementation can refine them while preserving the behaviors.

| Tool/capability | Roles | Required behavior |
| --- | --- | --- |
| `get_context` | GM, PC | Rebuild current role context and pending work; filtered before transmission. |
| `observe_scene` | GM, PC | Obtain authorized present scene and spatial state. |
| `read_character` | GM, PC | Own sheet or the public subset of another known character; GM has appropriate full access. |
| `search_memory` / `read_event` | GM, PC | Retrieve source-linked history within the caller's audience. |
| `lookup_rule` | GM, PC | Return installed rule references/explanations allowed for the role; no adventure leakage. |
| `speak` | GM, PC | Submit tagged narration/dialogue/table talk with explicit targets and speaker authority. |
| `declare_intention` | GM, PC | Propose an action; NPC intentions require GM authority. No automatic success. |
| `answer_prompt` / `choose_option` | GM, PC | Respond to a current check, reaction, clarification or legal-choice window. |
| `ready_or_pass` | GM, PC | Explicitly yield or complete a permitted response; silence is different. |
| `roll_dice` | Authorized role | Fulfill a server-issued roll ticket; repeated calls return the same recorded outcome. |
| `record_character_note` | PC; GM separately | Persist role-authored notes with correct audience and provenance; no raw hidden reasoning requested. |
| `wait_for_event` | GM, PC | Block/wake for relevant events through the validated client integration; no model polling loop. |
| `prepare_resolution` | GM | Select supported rule/procedure and allowed judgment, referencing the intention and state. |
| `commit_resolution` | GM/server | Validate and commit mechanics plus authorized communications; no result override. |
| `stage_world_update` | GM | Propose new consistent fictional data, not arbitrary executable behavior. |
| `reveal_information` | GM | Make a controlled disclosure and update knowledge through an event. |
| `set_scene` / `advance_fictional_time` | GM | Apply validated transitions and time costs with affected-scene checks. |
| `read_adventure` / `prepare_next_scene` | GM/preparation | Read private source-linked material and persist preparation state. |
| `propose_session_close` | GM | Record genuine session boundary and apply rule-backed resets/awards once. |
| `report_problem` | GM, PC | Raise a contradiction, rules issue or unavailable capability without secretly changing history. |
| Pause, assign seats, repair, export, migrate | Owner/admin only | Not exposed to ordinary PC or live GM tools. |

A general-purpose `throw_dice(number_of_faces)` alone is insufficient: it permits disconnected rolls, duplicate draws and outcome selection. The required implementation ties randomness to an authorized check or a recorded GM procedure. All normal UI actions use the same domain commands as MCP actions.

Private note storage, search and tools must remain usable after the model loses its context. Method descriptions and schemas must be concise enough to support play without filling every turn with protocol documentation.
