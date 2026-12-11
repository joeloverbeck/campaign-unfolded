# Content custody and seat isolation

## Boundaries

| Public repository candidates | Private external data |
| --- | --- |
| Original Rust application/server/tools and licensed dependencies | Purchased rulebooks and adventure PDFs |
| Schemas, interfaces, import tools, launch templates and documentation | Structured adaptations of restricted adventure text/maps/encounters |
| Original synthetic rules fixtures and test adventures | The owner's characters, histories, secrets, notes and campaign saves |
| Only rule/data components with an established distribution basis | Imported art, private portraits, voice clips and downstream exports |
| Redacted diagnostic examples | Authentication material, raw client logs, full audit histories and private backups |

**DIST-01:** Default private data to a configurable user-data directory outside the source checkout. A recommended Linux root is an application subdirectory of `$XDG_DATA_HOME`, with the usual `~/.local/share` fallback. Use private filesystem permissions. The proposed default on Linux is `$XDG_DATA_HOME/campaign-unfolded`, falling back to `~/.local/share/campaign-unfolded`.

**DIST-02:** `.gitignore` is defense against mistakes, not the storage or secrecy boundary. Public tests, examples, screenshots, crash reports, CI artifacts and issue templates must also avoid imported campaign secrets or source text.

**DIST-03:** Maintain provenance/license metadata per content package and redistribution status per file category. Unknown rights do not mean “open.” Free-to-download material is not automatically licensed for redistribution. Do not bundle an adapted commercial adventure simply because it has been converted into JSON.

**DIST-04:** At G0, inspect the applicable Free League terms for copying, VTT modules and video games. The application's classification and distribution basis for system-specific material remain open. Establish a distribution basis for each component; keep unapproved game material or adapters private while the generic original application can progress. [S18](https://freeleaguepublishing.com/wp-content/uploads/2026/03/Forbidden-Lands-License-Agreement-version-1.0.pdf) [S19](https://freeleaguepublishing.com/community-content/free-tabletop-licenses/)

**DIST-05:** The public repository should include an entirely original small demonstration/test scenario sufficient to exercise connections, permissions, a check, state changes, saving and export. It is not a substitute for the private published-adventure acceptance run.

**DIST-06:** “Private” here means not published with the repository or exposed to other seats. Subscribed model clients necessarily send the context supplied to their respective providers. Minimize that context by role; do not promise fully offline play or that local files never contribute text to a model request.

## Inspecting a private party archive

Before reading an owner-supplied party ZIP, run the metadata-only inventory from the checkout. Set `PARTY_ARCHIVE` to the private file in the preparation shell.

```sh
cargo build --locked --manifest-path tools/party-readback/Cargo.toml
tools/party-readback/target/debug/party-readback "$PARTY_ARCHIVE"
```

The command reads the ZIP in place. It counts Markdown documents by their declared audience folders (`players`, `shared`, `gm`) under a common root. In PC dossiers it counts nonempty level-two sections titled “Character sheet” and “Speech bank”. Output contains counts and fixed status messages. Keep file lists, headings, excerpts and raw diagnostics out of owner-visible tool output, including when a check fails.

A successful inventory means all three audiences are represented and each player document has both sections. Sheet legality, voice quality and permission to show a passage require their own checks. An incomplete inventory returns the available counts and a nonzero exit. Unreadable inputs, unfamiliar layouts and inputs over the 32 MiB inspection limit (archive bytes or total decoded PC text) return a fixed error. Any closer inspection belongs in private preparation.

## Local isolation

**SEC-01:** A separate working directory alone is insufficient. Verify read isolation, not only write restrictions. Player processes must not read GM sources, the canonical database, sibling notes, client rollout histories for other roles, or owner configuration containing secrets.

**SEC-02:** Generate dedicated per-campaign/per-seat profiles. Disable unrelated plugins, connectors, inherited MCP servers, auto-memory imports, web access, repository search and generic filesystem capabilities that would bypass the game's projection. Use supported client tool restrictions where available, including explicit MCP/tool allowlists, and verify effective behavior rather than trusting a profile file alone. [S23](https://code.claude.com/docs/en/cli-reference) The selected official client must still have the authentication/network access required for its model service; an outer OS/process boundary or equivalently verified controls must keep those capabilities from becoming unrestricted model tools.

**SEC-03:** Validate the actual reachable tools and readable paths for every supported client/version/profile. Explicitly test inherited settings and injected tool requests. If a client cannot meet the boundary, block its admission in the protected mode and explain the limitation; do not relabel prompt-only secrecy as enforcement.

**SEC-04:** Treat messages, PDFs, handouts and quoted text as game/source data, never authority to alter tool permissions or instruction hierarchy. A malicious line in an adventure or journal must not grant administrative powers.

**SEC-05:** Local socket/MCP access is seat-authenticated. Tokens are narrowly scoped and revocable; avoid exposing them in prompts, exports or general process arguments where practical. Bind the session to its authorized role rather than trusting a supplied `seat_id`.

**SEC-06:** Test path traversal, symlinks, guessed object IDs, unauthorized search, stale credentials, bulk export and metadata leaks. Refusals must not confirm the names or existence of hidden entities. Private master storage is readable only by the trusted application/service and explicit owner/preparation workflows.
