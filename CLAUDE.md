# Campaign Unfolded

Use the [foundation index](docs/foundation/README.md) for the current task. Every new spec follows the [Unfolded ecosystem investigation and upstream-first refactor procedure](docs/foundation/engineering.md), including specs for developer tools or native tests. Product decisions live in their topic foundations. Use GitHub Issues and pull requests for active work.

When a spec needs a new visual direction, complete the [visual direction review](docs/foundation/engineering.md#visual-direction-before-a-spec) with the owner before drafting it.

The next implementation requires a selected spec. Keep books, adaptations, saves, transcripts, credentials and gameplay session folders outside the checkout. See [private data and role isolation](docs/foundation/private-data.md).

When handing a local document to the owner, include a clickable link, its absolute path in plain text, and a copyable `xdg-open` command with the path shell-quoted in the first private reply.

## Way of working

**No process machinery unasked** (Jon, 2026-12-26). When something snags, work around it and finish the task. Do not add, propose or open tickets for checks, scripts, hooks, tests of tooling, or skill and doc rules because of it. If it cost real time or risked data, say so in one sentence at the end. Never plant faults or run mutation tests unless Jon asks for that by name. Do not install or run a retrospective skill. A product bug found on the way still gets a ticket.

A **native test** opens the real window and drives it, also without a display through the agent seat. Add one only for a fault that was seen in the window and that nothing cheaper can catch. To see a change for yourself, look through the agent seat instead: `campaign-window --agent-seat`, as the [live run's driver](docs/runbooks/window-sitting.md) does.

Run `scripts/check-workspace` before a merge.

## Development subagents

In Codex, follow the global subagent policy. Recommend `gpt-6.2-sol` unless the work warrants `gpt-6.3-astra`. Get the owner's model and reasoning effort for each agent, and get the separate named batch confirmation for Astra. Apply both settings explicitly and continue inline if the client cannot do so.

In Claude Code, follow its global subagent policy and the owner's standing choice. From 2026-12-22, use Opus (the `opus` alias, whichever version the client gives it) at high effort for implementers, live-run drivers, code reviewers, read-only `Explore` sweeps and research agents. Pass `effort` as `high` at each launch: without it an agent can run at its session's level ([subagents](https://code.claude.com/docs/en/sub-agents), read on 2026-12-22).

In Antigravity, follow its global subagent policy and the owner's standing choices from 2026-12-13. Use `inherit` for implementers, live-run drivers and code reviewers, and `flash` for read-only lookups.

## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues for `joeloverbeck/campaign-unfolded` (`gh` CLI). Read `docs/agents/issue-tracker.md` before using it or merging a pull request.

### Triage labels

Default five-role vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: root `GLOSSARY.md` and `docs/adr/`, created lazily; topic foundations stay authoritative for product decisions. See `docs/agents/domain.md`.

<!-- BEGIN PRINCIPLES-FOR-REPOS BOOTSTRAP 2026-11-28.1 -->
## Repository constitution

This repository adopts `docs/principles/principles-for-repos.md`, revision **2026-11-28.1**, and the modules below as binding. `CLAUDE.md` is the real root instruction file; `AGENTS.md` is its symlink.

Adopted modules: `fidelity.md`, `agency-simulation.md`, `search-adaptation.md`, `evaluators-scores.md`, `integration.md`, `longitudinal.md`.

### Mandatory reading

Reasonable doubt fires a trigger. Read the core's Modules table for applicability. A missing triggered module MUST be adopted under `ADOPT-1` before substantive dependent work. Read each applicable module's rules. Founding, material reorientation, adoption/reconciliation, and constitutional amendment require the complete adopted text: core and all adopted modules, plus any newly applicable module.

An exact quotation of a current-revision rule in a brief naming that revision satisfies the recipient's reading of that rule. Paraphrase, memory and earlier reading for another decision do not. The recipient reads anything else its own work triggers.

- Before accepting or activating work: read `PURP-3`, `WORK-1`, `WORK-2`, `WORK-3`, `WORK-5`, `EVID-5`, `OPS-1`, `OPS-4`, `AGENT-5`.
- Before using a test or other evidence for completion, adoption or expansion: read `EVID-3`, `EVID-4`, `EVID-6`, `REP-2`.
- Before merge, release or authoritative publication: read `AUTH-1`, `AUTH-2`, `AUTH-3`, `OPS-6`, `OPS-7`, `PUB-1`.
- Before founding, reorientation or selecting an outcome: read `PURP-1`, `PURP-2`, `PURP-4`, `GOV-1`.
- Before changing a foundation: read `GOV-1`, `AUTH-1`, `AUTH-2`, `ADOPT-1`, `ADOPT-2`.
- Before prerequisites, supply, substrate or a coordinated consumer iteration constrain work: read `PURP-5`, `PURP-6`, `WORK-6`.
- Before research or relying on an origin story: read `EVID-1`, `EVID-2`.
- Before broad exploration or a selected full sweep: read `EVID-7`.
- Before recurrent workflow adoption or manual evaluation, or when verification cost exceeds appetite or materially delays decisions: read `EVID-8`.
- Before narrowing accepted input or occurrence criteria: read `EVID-9`.
- Before interpreting meaning for a consequential decision: read `SEM-1`, `SEM-2`, `AUTH-3`.
- Before a representation, specification or structured prerequisite constrains work: read `REP-1`, `REP-2`, `REP-3`.
- Before adding or changing a capability or repository boundary: read `BOUND-1`, `BOUND-2`, `BOUND-3`, `BOUND-4`.
- Before dividing or mounting private content: read `BOUND-5`.
- Before composing or designing skills or semantic capabilities, or coordinating work across repositories: read `AGENT-1`, `AGENT-2`.
- Before a handoff, human wait or unattended continuation: read `AGENT-3`, `AGENT-4`, `WORK-3`, `WORK-5`, `OPS-4`, `OPS-7`.
- Before escalating missing inputs or uncertainty: read `AUTH-2`, `AUTH-3`, `AGENT-5`, `OPS-2`.
- Before repairing a test/review failure or starting exact review: read `OPS-3`, `OPS-5`.
- Before acting on consecutive real-input runs with no positive case: read `WORK-4`.
- Before creating work-control or governance surfaces: read `GOV-2`, `GOV-3`.
- Before adoption, reconciliation, waiver, specialization, identifier change or amendment: read `ADOPT-1`, `ADOPT-2`, `ADOPT-3`, `ADOPT-4`.

Record consulted IDs in the existing authoritative work artifact, not a compliance document. Bounded accepted work need not repeat readings or records until scope, premise, authority, publication set or triggered rule family changes.

### Authority and stop signals

Human intent → constrained proposal → checks → inspectable consequences → human acceptance → authoritative state. Human selection authorizes priority and bounded effort; it does not establish truth, fitness, reusability, demand or permission for unaccepted dependent work.

Stop discretionary expansion and read the controlling rules when inputs, oracles, lifecycle evidence or no-match outcomes are missing; an essential consumer handoff remains untested; claims outrun evidence or burden exceeds appetite; presentation, scores, replay or compliance substitute for a different claim, hide failed requirements or obscure causal credit; capability, boundary, fan-out, non-convergence or terminal-decision limits arise; or authority conflicts or a human request would transfer technical investigation to the human. Use the routes above and applicable modules.

If required text cannot be located or read, substantive work is unauthorized. Preserve potentially applicable safeguards while investigating. `AGENT-5` reserves only the human remainder; ordinary implementation uncertainty permits governed investigation and reversible work.
<!-- END PRINCIPLES-FOR-REPOS BOOTSTRAP 2026-11-28.1 -->

## Constitution rules

Run `rule <ID>...` from this checkout to read constitution rules by ID (for example `rule PURP-3 WORK-1 EVID-5`). Take three or four IDs a call, and print the output whole, with no pipe after it, or write it to a file and read the file. A reading is whole when its last line begins `**End of rules:**` and names every ID you asked for.
