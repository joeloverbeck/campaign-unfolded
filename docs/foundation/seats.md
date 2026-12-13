# Subscription clients and seat handover

## Supported operating model

Use the official local Claude Code and Codex clients with their supported subscription sign-ins. Each active PC and the GM has a separate session. The desktop app does not make direct model API calls or reuse subscription tokens in a custom provider client. Official documentation distinguishes subscription sign-in from separately billed API access. [S14](https://learn.chatgpt.com/docs/auth) [S15](https://code.claude.com/docs/en/authentication)

**AGENT-01:** Release one must demonstrate GM and PC roles in each client, a mixed-client table, and a table using a single supported client family. An owner may select models available through their subscription; the application does not promise a particular model or entitlement.

**AGENT-02:** Provide a launch/readiness screen with per-seat commands or launcher files, required login steps, connected status, and a concise troubleshooting explanation. Setup generates isolated role profiles; the owner need not compose a new player prompt manually for each launch.

**AGENT-03:** Preflight the effective authentication/billing route and reject configured API keys, API-key helpers, external paid gateways, and provider fallback for these profiles. Inherited environment and configuration must not silently override subscription authentication. Claude's documented precedence makes this a concrete concern. Where a client cannot expose enough information to verify the route, report that limitation and require a verified subscription-only setup before play. [S15](https://code.claude.com/docs/en/authentication)

**AGENT-04:** Check that provider-side extra-usage/overflow settings cannot create unapproved additional bills for the play setup. Explain the necessary account setting where it cannot be enforced locally. Reaching a limit pauses the affected work. No auto-top-up or automatic switch to a paid API is permitted.

**AGENT-05:** Backend versions and launch profiles are pinned in an integration manifest and tested together. Do not assume a current CLI flag or timeout will behave identically in a future release. Store provider/model details in owner diagnostics, not fictional messages.

## Waiting without waste

**AGENT-06:** An idle table must not invoke a model periodically to ask whether anything happened. Wait inside a validated transport/helper operation or use a client-supported event mechanism that actually wakes the correct session.

MCP tool discovery and notifications alone are not proof that a client will resume reasoning. Codex documentation exposes a tool-call timeout; Claude documents call/background-task behavior. The existing unfolded-tabletop ADR contains useful measured waiting behavior, with explicit limitations. Treat these as integration inputs, not unlimited-wait guarantees. [S04](https://github.com/joeloverbeck/unfolded-tabletop/blob/ce63320f8b4f6bcdaf6782dd4b252fbb1230fb80/docs/adr/0001-agent-sessions-are-woken.md) [S16](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) [S17](https://code.claude.com/docs/en/mcp)

**AGENT-07:** A Rust waiting helper may bridge to the existing seat transport where it is more reliable than an indefinitely open MCP call. It must use the same seat authority and audience filters. Internal network keepalives are acceptable; repeated model turns caused only by time passing are not.

**AGENT-08:** If a wait cannot survive a client interruption, preserve the pending decision and provide a clear resume command. Prefer a paused game to silently spending quota on polling. All-agent play must still proceed event-by-event when clients are available.

## Control continuity

**AGENT-09:** Bind credentials to campaign, seat, role, and controller epoch. One active player session holds one seat. The server derives authority from the connection; a tool parameter cannot select an arbitrary seat.

**AGENT-10:** Handover revokes the old controller and rejects its delayed commands. Apply it between atomic commits, preserving any already-recorded roll or pending resolution. Give the incoming controller an appropriate recap without regenerating the character.

**AGENT-11:** Changing to another PC or from GM to PC requires a fresh isolated session/context. Do not reuse a session that already saw another role's secrets. Human memory cannot be erased when the owner switches characters; label their current viewpoint and keep agent knowledge restricted regardless.

**AGENT-12:** Losing a client session must not lose the campaign. Its replacement reads server-owned state, legal visible history, and persisted role notes. Resume tests must cover both an existing client conversation and a completely fresh one.

## The first seat trial

Use one short, original scene. An agent GM gives the party a choice with stakes, and one PC learns something the others can learn only if someone tells them. Let a player speak or act, record a consequence, and leave a follow-up decision open. Transfer that seat to a fresh controller. Can the incoming player pick up the exchange, respect a confidence and make their own decision about what happens next? End the scene when the party acts or elects to stop.

Exercise this through the same running table that the owner reaches by ordinary text input and the official subscription clients reach through seat-bound tools. Show the owner which PC they are playing, who can hear them and what needs their response. Run both clients in GM and PC roles, including a mixed table. Apply the [30-minute wait and three wait/wake cycles per client](acceptance.md) to a pending response. Check that the old controller loses authority, the new one can resume, and elapsed wall time alone costs neither a turn nor an idle model call.

Begin with original characters and distinctive invented facts whose audiences are known in advance. Compare what actually reaches each controller on launch, private disclosure and fresh start with what that role may see. Verify effective tool access and subscription-only operation before using the owner's private material. If either client cannot meet those conditions, pause its trial and report the specific limitation.

Then rehearse with the owner's four PCs in a separate private session. Use a new situation that the speech examples leave open. Preserve the authored opening for the expedition and keep rehearsal events out of campaign history. Each PC seat can be taken through the text interface or assigned to either client. For each client and character, inspect an actual response grounded in that PC's own dossier. The owner can choose any PC for mixed play and judge the voices from a short exchange and its follow-up. Record which combinations were exercised and any portrayal that missed the mark.

Start private preparation with the [party archive inventory](private-data.md#inspecting-a-private-party-archive) and identify the copy used by its digest in the private rehearsal record. Give each PC the common history, their own quick guide, sheet, relationships, voice direction and relevant speech samples. Let that seat consult more of its own dossier as needed. The GM can consult privileged material within the rehearsal's scope. Keep the expedition opening, unused GM preparation and sibling dossiers out of player contexts. A missing archive blocks the private rehearsal. The original scene can run independently.

G1 establishes whether those controllers can play and resume under these conditions. Check build legality and game-specific mechanics against the private sources at G3. The minimal text interaction needs no new desktop visual direction. Review the desktop interaction when G4 takes it up.
