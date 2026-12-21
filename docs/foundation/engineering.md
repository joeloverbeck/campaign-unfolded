# Engineering in the Unfolded family

Campaign Unfolded owns the RPG's legal decisions, GM and player authority, campaign state, audience boundaries, and desktop play experience. Its shared code dependency is [unfolded-tabletop](https://github.com/joeloverbeck/unfolded-tabletop). Specs apply the following procedure to game behavior **and** developer tooling, including native testing. It specializes `PURP-6`, `EVID-6`, `BOUND-2` and `INT-1` for this family.

## Before settling a spec

1. Name the behavior the player, GM or developer needs to observe. Look for its implementation and checks in unfolded-tabletop and the six consumers under the `joeloverbeck` GitHub account. Their checkout names are `baseball-highlights-unfolded`, `mudsong`, `between-tides-unfolded`, `cuba-libre-unfolded`, `netrunner-unfolded`, and `arkham-unfolded`. Use authorized checkouts or repository access. If a relevant repository is unavailable, state the gap before concluding that a new implementation is needed.
2. Follow relevant matches through their actual callers, tests and documented limits. In the spec record the revisions inspected, where the behavior lives, and the reuse decision. A short finding covers repositories with no relevant match. Keep private sibling code, fixtures, logs and other private evidence in their owning repositories.
3. When the shared dependency supplies the required behavior, consume its public interface directly. Pin every package from unfolded-tabletop to the same full, immutable Git commit, including development tools and any required patches. Use its documented feature and version constraints. Verify the behavior at the RPG entry point that needs it.
4. When a sibling owns behavior the RPG also needs, plan the refactor in the affected repositories first. Identify the shared part, the policy the sibling retains and the real consumer check. Follow each repository's own instructions. Land the shared implementation and migrate the originating consumer through the necessary PRs in dependency order. Merge those PRs, pull each affected local `main`, and verify its required checks pass at the resulting revision. Only then adopt the merged shared revision in Campaign Unfolded. Record the PRs, revisions and passing results in the spec or its linked work. A copied implementation or unmerged branch pin cannot satisfy this handoff.
5. Where the investigation finds genuinely RPG-specific behavior, keep it local and explain which requirement makes it different. If a potential extraction cannot satisfy the shared repository's adoption rules, bring that conflict back to the spec before implementing a duplicate.
6. When a mechanism to consume or extract falls outside every waiver in force below, put the fields `ADOPT-2` requires of a waiver to the owner before publishing the spec. Record the owner's decision on the spec, which holds its authoritative text. Record an accepted waiver as a section of this file and in unfolded-tabletop's governance record as well, each linking that text.

Development may inspect sibling checkouts. An installed game or a clean build must consume declared dependencies and explicit private inputs independently of those checkouts. The first implementation spec chooses the smallest needed Rust workspace and its first exercised shared package.

## EVID-6 waiver accepted 2026-12-11

The owner accepted a scoped waiver of `EVID-6` under `ADOPT-2`: three materially different real cases and an independent holdout before cross-product adoption. It does not edit the constitution.

It covers seat mechanisms only, used by Campaign Unfolded and at least one existing Unfolded game: `unfolded-agent-players`' `seats` and `client`, the agent transport once split out of Bevy, and `unfolded-seat-client`'s `Connection::ask`. Spec #11 requires reusing the shared seat registry and transport, and duplicating them would defeat that reuse. Campaign's headless, durable, epoch-bound seats may expose assumptions the existing games share, so a later case may force an interface change or a reversal.

Reassess after two active hours per extraction attempt. For a given mechanism the waiver ends at an eighth game, publication to crates.io or a promise of general reuse, or loss of its second real consumer. Each extraction still follows step 4 above: its shared and consumer pull requests merge and their main branches pull before Campaign adopts the merged revision. [Owner's decision on spec #11](https://github.com/joeloverbeck/campaign-unfolded/issues/11#issuecomment-7634054091)

## EVID-6 waiver widened 2026-12-15

The owner widened that waiver on 15 December 2026 under `ADOPT-2`, for [spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40). It waives the same rule: `EVID-6`'s three materially different real cases and an independent holdout before cross-product adoption. The waiver of 2026-12-11 stays as it is, and this one does not edit the constitution either.

- **Scope.** These mechanisms, as Campaign Unfolded uses them with at least one existing Unfolded game:
  - `unfolded-random`'s fresh seed, generator and index;
  - the agent seat as one mechanism, with `unfolded-seat-protocol` and the rest of `unfolded-seat-client`;
  - `capture`;
  - `agent_transport::window_waker`;
  - `unfolded-dev-tools`' `window_capture`, `compare-captures`, `shared_pins` and `bevy_version`;
  - the `wgpu-hal` patch;
  - the upstream change that gives typed text to the agent seat's keys, whose other consumer is Cuba Libre.
- **Not covered.** `unfolded-lettering`, `drawable_text`, and any extraction of the conversation panel, the pacing rule or the themes.
- **Reason.** Spec #40 needs dice for its stand-in check and a window that tests can drive, observe and picture. The shared repository holds each of these, and on the same day the owner ruled that Campaign duplicates no behavior it holds.
- **Accepted risk.** Campaign is the first game whose window is a client of a separate headless table, and the first to type whole paragraphs and scroll a conversation through the agent seat. That may expose assumptions the existing games share, so a later case may force an interface change or a reversal. The typing change may also reach a game whose own text field reads typed text, so its pull request checks every consumer.
- **Appetite.** Two active hours per extraction attempt, then reassess. One extraction is planned: the typing change.
- **Ends.** For a given mechanism: an eighth game, publication to crates.io or a promise of general reuse, or loss of its second real consumer. It also ends when spec #40 closes, for any mechanism Campaign does not consume by then. The owner added this end because the window's mechanisms are decided before step 1 of that spec is accepted. If the pacing proof changes the plan, nothing stays waived unused.

The typing change still follows step 4 above.

[Owner's decision on spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40#issuecomment-7729934988)

The owner added `unfolded_dev_tools::bevy_version` to the scope on 16 December 2026 ([owner's decision on spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40#issuecomment-7760972383)).

## EVID-6 waiver extended 2026-12-21

The owner extended the waiver of 2026-12-15 on 21 December 2026 under `ADOPT-2`, for the three mechanisms below alone. It waives the same rule: `EVID-6`'s three materially different real cases and an independent holdout before cross-product adoption. That waiver ends for a given mechanism at an eighth game, and Poker Unfolded is the eighth game. Its adoption of `unfolded-random`, for its spec [#19](https://github.com/joeloverbeck/poker-unfolded/issues/19), ends that waiver for those three. This one covers Campaign's use of them from that adoption on. It does not edit the constitution, and it activates no work.

- **Scope.** `unfolded-random`'s fresh seed, generator and index, as Campaign Unfolded uses them with at least one existing Unfolded game.
- **Not covered.** The shuffle, which no Campaign waiver covers. Every other mechanism of the waiver of 2026-12-15 keeps its own ends.
- **Reason.** As on 15 December: Campaign needs dice for its stand-in check, the shared repository holds them, and the owner ruled that Campaign duplicates no behavior it holds.
- **Accepted risk.** As on 15 December: Campaign's use may expose assumptions the existing games share, so a later case may force an interface change or a reversal.
- **Appetite.** As on 15 December: two active hours per extraction attempt, then reassess. This extension plans no extraction.
- **Ends.** For a given mechanism: a ninth game, publication to crates.io or a promise of general reuse, or loss of its second real consumer.

[Owner's decision on spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40#issuecomment-7900235220)

## EVID-6 waiver accepted 2026-12-21 for the planted fault

The owner accepted a scoped waiver on 21 December 2026 under `ADOPT-2`, for [#154](https://github.com/joeloverbeck/campaign-unfolded/issues/154). It waives the same rule: `EVID-6`'s three materially different real cases and an independent holdout before cross-product adoption. It does not edit the constitution, and the waivers above stay as they are. Its authoritative text is the owner's decision on unfolded-tabletop #213, as the activation record of the same day widened its scope to Between Tides and replaced its appetite.

- **Scope.** One command in `unfolded-dev-tools` that plants a fault, runs a check and restores the code, `unfolded_dev_tools::planted_fault` with its `plant-fault` tool, as Campaign Unfolded uses it in place of the probe `scripts/mutate` held, as Cuba Libre Unfolded uses it in place of its own, as Between Tides uses it, and as Poker Unfolded uses it for its probes.
- **Reason.** Campaign and Cuba Libre wrote it separately within three days, each lacks what the other learned, and Poker may not write a third.
- **Accepted risk.** Two designed cases may share an assumption, so a later game may force an interface change or a reversal.
- **Appetite.** Two active hours for the command and the first comparison against both scripts and, if that comparison holds, up to six more for the four games' adoptions.
- **Ends.** A ninth game, publication to crates.io or a promise of general reuse, loss of the second real consumer, or Campaign or Cuba Libre failing to adopt.

This adoption follows step 4 above: unfolded-tabletop's pull request and Cuba Libre's merge, and their main branches pull and pass their checks, before Campaign pins the merged revision.

[Owner's decision on unfolded-tabletop #213](https://github.com/joeloverbeck/unfolded-tabletop/issues/213#issuecomment-7913128947), and the [activation record](https://github.com/joeloverbeck/unfolded-tabletop/issues/213#issuecomment-7913264358)

## EVID-6 waiver extended 2026-12-21 for the window's mechanisms

The owner extended the waiver of 2026-12-15 again on 21 December 2026 under `ADOPT-2`, in the decision that covers the first illustrated hand of Poker Unfolded, the eighth game. It waives the same rule: `EVID-6`'s three materially different real design cases and a further holdout unused in design. For each mechanism below, the extension covers Campaign's use from the day Poker adopts it. Until then the waiver of 2026-12-15 applies as it stands. The extension does not edit the constitution, and it activates no work in Campaign.

- **Scope.** The `wgpu-hal` patch, and from `unfolded-dev-tools` `shared_pins`, `bevy_version`, `window_capture::geometry` and `window_capture::capture`, as Campaign Unfolded uses them.
- **Not covered.** Every other mechanism and every earlier waiver keeps its own terms.
- **Reason.** Poker needs the family's tested graphics versions and patch, and a way to verify what its owner can click and see. Copies of these tools would be a second version to maintain.
- **Accepted risk.** The existing uses establish no independent holdout. The games may share a mistaken assumption about a driver, manifest coverage, scaling, focus or pixel format. A check may miss drift, and a capture may differ from the owner's display. The adoption may have to be narrowed or reversed.
- **Required evidence.** One immutable merged revision across the shared packages and the patch, and checks of the actual manifests, locked build, window, inputs and captured consequences. Campaign keeps its own policy, checks, decision and reversible change, and reverts an adapter and its dependency change together.
- **Appetite.** The existing interfaces and the necessary records only. Work stops after two active hours without an inspectable result, after three failed repair cycles at one boundary, or sooner at any applicable stop. It returns to the owner if shared code, a consumer migration or another mechanism is needed. The decision's ticket and play-session numbers are for Poker's hand.
- **Ends.** For a given mechanism: a ninth game adopting it, publication to crates.io, a promise of general reuse, or loss of the second real consumer. If the interface or the accepted risk materially changes, reassess before relying on it again.

[Owner's decision on Poker Unfolded #36](https://github.com/joeloverbeck/poker-unfolded/issues/36#issuecomment-7923497462), which is the authoritative text, and the [owner's comment on spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40#issuecomment-7923913022)

## Visual direction before a spec

First check whether an accepted direction already covers the proposed experience. If it does, cite the design in the spec. When a new visual direction is warranted, the owner chooses it **before anyone drafts the spec**.

Develop at least **three competent, materially different alternatives** for the same representative play situation. Author each alternative through **both** the VectorCraft and FigCraft MCPs. Draw its visual elements in VectorCraft and compose them in context in FigCraft. For example, a conversation study can show the same private audience, character response and pending roll in each layout, at the intended playing size. Use EffectCraft when movement helps the owner judge the direction, such as seeing how a recorded roll becomes a narrated outcome.

Show comparable previews, keep the editable sources, and explain what each alternative makes easier or harder during play. Recommend one and let the owner select, request a revision, or decline the directions. Record the selection with the studies and link it from the resulting spec. Use the [project ArtCraft servers](../../art/README.md) for these studies.

## Examples to investigate

- **Holding a seat.** The shared agent-player package supplies claims, waits and stale-session bookkeeping. An RPG seat also needs a private view, neutral controller identity and a handover that preserves pending choices. Examine the actual shared interfaces and demonstrate the role boundary with each real client. [Candidate mechanisms and examined revision](architecture.md)
- **Native verification.** The shared dev tools expose X11 window geometry, pixels and capture comparison. Cuba Libre's `docs/agents/native-tests.md` and Arkham's `docs/agents/native-verification.md` show how consumers reach the real running client. Trace a relevant path before proposing a new capture tool or native test runner. Campaign Unfolded owns the expectation a test must observe, such as a private message reaching the correct visible seat. [Shared dev tools at the founding revision](https://github.com/joeloverbeck/unfolded-tabletop/tree/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/dev-tools)
- **Recorded dice.** The shared random package is a candidate for bounded draw operations. The RPG owns authorization of a check, durable recording before reveal, legal pushes and idempotent retry. Verify each claim at the layer that owns it. [Resolution lifecycle](authority-and-rules.md)
