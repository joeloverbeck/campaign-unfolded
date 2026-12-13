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
