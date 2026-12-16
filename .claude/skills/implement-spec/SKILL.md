---
name: implement-spec
description: "Deliver a ticketed spec through repository changes or private documents."
disable-model-invocation: true
---

You have been provided a spec. This spec should have tickets associated with it, describing how to implement the spec.

The issue tracker should have been provided to you. If not, tell the user to run `/setup-matt-pocock-skills`.

Deliver the entire spec and resolve every ticket the way the issue tracker closes work. Use a single **integration branch** for tracked changes.

The tickets are not a list of steps. They are a **task graph** with blocking relationships between them. This means there is always a **frontier** of tickets which are ready to be grabbed.

Delegate all hands-on work, including debugging, to subagents, each started with a fresh context window.

Communication to and from subagents should be sparse. Communicate primarily through **context pointers**: to the spec, tickets, research notes, and previous commits. Don't duplicate information already available via pointers.

**Implementer subagents** should be run in the background where possible for maximum concurrency.

## Private documents

When every deliverable belongs outside the checkout, follow the ticket graph directly. Give each ready ticket to a fresh implementer with the private inputs and output location it needs. Read back the saved documents against the spec’s acceptance criteria. For a player-facing brief and privileged findings, follow the [source-review readback order](../../../docs/foundation/first-expedition.md#how-to-judge-the-source-review).

Inspect the exact text of each proposed tracker update for private paths, restricted source text and spoilers before posting it. Resolve the tickets through the tracker and deliver the files privately. This completes the document-only route. If an authorized ticket requires a tracked change, use the repository steps below for that change.

## Repository changes

1. Read the spec and tickets to understand the task graph.

2. (optional) Use an **exploration subagent** to conduct any exploration required by the tickets - relevant codebase files or external documentation. Ensure the exploration subagent can save files - it should save its markdown notes in a directory outside the repo, accessible by all future subagents. This lets **implementer subagents** focus on implementation rather than exploration.

3. Create the integration branch. If the issue tracker closes work through PRs, or the user asks for one, open a draft PR after the first merge in step 5 (a branch with no commits ahead of main can't open one), marked as closing each ticket it completes, and the spec when it completes the spec.

4. Use a fresh **implementer subagent** for each ticket, each in its own worktree on its own branch. Brief it with pointers to its ticket, the spec, any notes and [`docs/agents/implementers.md`](../../../docs/agents/implementers.md), which it follows. A spec decision that constrains code no ticket's criteria carry goes in the brief of each ticket that touches that code, quoted with where the spec says it. Before a ticket that changes a launch profile, move any client that is past its pin ([Moving a pin](../../../docs/agents/clients.md#moving-a-pin)).

5. Once an **implementer subagent** completes, merge its branch into the integration branch yourself: a `--no-ff` merge, then the repository's check command at the merge commit, then a push only if it passes. A merge whose tree is the tree of a head where the check passed (`git rev-parse <commit>^{tree}`) takes that run. This recipe is the one exception to delegating hands-on work: a merger subagent spends a fresh context on a few commands. Hand a merge that conflicts to a **merger subagent**. After the push, comment the implementer's report on its ticket: each criterion with its test and how it was shown red, and the check's result with the commit it ran at, the checked head for a merge that took its run. Read the comment's exact text first: a public repository's comment names no private repository, path or detail.

6. If this changes the **frontier** of available tickets, kick off more **implementer subagents** to work on the new tickets. This allows for maximum concurrency.

7. Once all tickets are complete, call the Skill tool with `code-review` on the integration branch. When a ticket completes only through a live run that sends private material to a model, run this review before that run instead, and review the changes made since then before step 8. Fix all issues raised by each review in a single fresh **implementer subagent**.

8. Merge: once the code review's fixes pass the check command, the code review is the review. If a draft PR exists, rewrite its body (keeping the closing references) and check that `gh pr view --json closingIssuesReferences` lists exactly what it completes: its tickets, and the spec when it completes the spec. Name a ticket resolved elsewhere, such as by a live run or in another repository, as `Part of #N`: a closing word before its number closes it on merge. Comment the code review's reports on it, mark it ready and merge it yourself after the repository's merge rules (in this repository, read `AUTH-1`, `AUTH-2`, `AUTH-3`, `OPS-6`, `OPS-7` and `PUB-1`, then post a publication record naming the exact commits and each decision with who accepted it). Pull the default branch. Otherwise, resolve each ticket the way the issue tracker closes work, and report the integration branch.

9. Clean up all **implementer subagent** worktrees.
