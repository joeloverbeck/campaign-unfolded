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

1. Read the spec and tickets to understand the task graph. When the spec has an appetite in hours, set the build time against it before the first ticket and tell the user if it does not fit: builds run one at a time, and each ticket took about 30 minutes of them. #205's 16 tickets and their repairs built for 8 and a half of 12 and a half hours, with an appetite of 9.

2. (optional) Use an **exploration subagent** to conduct any exploration required by the tickets - relevant codebase files or external documentation. Ensure the exploration subagent can save files - it should save its markdown notes in a directory outside the repo that `mktemp -d` made, accessible by all future subagents. This lets **implementer subagents** focus on implementation rather than exploration.

3. Create the integration branch. If the issue tracker closes work through PRs, or the user asks for one, open a draft PR after the first merge in step 5 (a branch with no commits ahead of main can't open one), marked as closing each ticket it completes, and the spec when it completes the spec.

4. Use a fresh **implementer subagent** for each ticket, each in its own worktree on its own branch. Brief it with pointers to its ticket, the spec, any notes and [`docs/agents/implementers.md`](../../../docs/agents/implementers.md), which it follows. A spec decision that constrains code no ticket's criteria carry goes in the brief of each ticket that touches that code, quoted with where the spec says it. Move the pin of a client that is past it ([Moving a pin](../../../docs/agents/clients.md#moving-a-pin)) before a live run, or before a ticket that changes a source of the client's check when `scripts/check-pins` says that the pinned program is gone.

5. Once an **implementer subagent** completes, merge its branch into the integration branch yourself with `scripts/merge-ticket INTEGRATION BRANCH CHECKED-HEAD MESSAGE`. Its last line names the merge commit and the run it rests on. This is the one exception to delegating hands-on work: a merger subagent spends a fresh context on one command. Hand a merge that conflicts to a **merger subagent**. After the push, comment the implementer's [report](../../../docs/agents/implementers.md#report) on its ticket, without its `Private:` line, adding that last line's merge commit and run. Read the comment's exact text first: a public repository's comment names no private repository, path or detail.

6. If this changes the **frontier** of available tickets, kick off more **implementer subagents** to work on the new tickets. This allows for maximum concurrency.

7. Once all tickets are complete, call the Skill tool with `code-review` on the integration branch. When a ticket completes only through a live run that sends private material to a model, run this review before that run instead, and review the changes made since then before step 8. Fix all issues raised by each review in a single fresh **implementer subagent**.

8. Merge: if a draft PR exists, merge it as [`docs/agents/merging.md`](../../../docs/agents/merging.md) says. Otherwise, resolve each ticket the way the issue tracker closes work, and report the integration branch.

9. Clean up all **implementer subagent** worktrees.
