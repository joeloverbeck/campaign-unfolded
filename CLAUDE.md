# Campaign Unfolded

Use the [foundation index](docs/foundation/README.md) for the current task. Every new spec follows the [Unfolded ecosystem investigation and upstream-first refactor procedure](docs/foundation/engineering.md), including specs for developer tools or native tests. Product decisions live in their topic foundations. Use GitHub Issues and pull requests for active work.

When a spec needs a new visual direction, complete the [visual direction review](docs/foundation/engineering.md#visual-direction-before-a-spec) with the owner before drafting it.

The next implementation requires a selected spec. Keep books, adaptations, saves, transcripts, credentials and gameplay session folders outside the checkout. See [private data and role isolation](docs/foundation/private-data.md).

When handing a local document to the owner, include a clickable link, its absolute path in plain text, and a copyable `xdg-open` command with the path shell-quoted in the first private reply.

## Development subagents

This section governs Codex sessions. A Claude Code session follows its global subagent rule instead, with Jon's standing choices of 2026-12-12: implementer subagents and live-run drivers on Opus 5.5 at default effort, code reviewers on Opus 5.5 at high effort.

Before launching, relaunching or resuming development subagents, list each proposed agent, its job, and the recommended model and reasoning effort. Recommend GPT-6.2 Sol unless the work warrants Astra. Explain when the model or effort affects the evidence. Ask the owner to choose both settings for each agent in one batch and wait for those choices.

If the owner selects Astra, list the named agents and their selected efforts. Ask the owner to copy the following line as their entire reply, without a period. Show it in its own code block.

```text
Confirm Astra for this batch
```

Wait for that reply before activating those agents. It covers the named agents and efforts for this batch. Report each launch only after the spawn succeeds. Ask again for a later Astra batch.

Pass the selected model (`gpt-6.2-sol` or `gpt-6.2-astra`) and reasoning effort explicitly on every spawn. Resume an agent only when its settings match the owner's choices. Use a fresh agent with a concise brief when either setting differs or a fork would require inheriting the parent's settings. If the client cannot apply both settings explicitly, continue inline.

## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues for `joeloverbeck/campaign-unfolded` (`gh` CLI). See `docs/agents/issue-tracker.md`.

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
