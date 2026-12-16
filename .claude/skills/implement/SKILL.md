---
name: implement
description: "Implement a piece of work based on a spec or set of tickets."
disable-model-invocation: true
---

Implement the work described by the user in the spec or tickets.

If the user passes a ticket reference, fetch it (and its spec, if any) from the issue tracker and state its title before starting. If the reference is ambiguous, ask.

Call the Skill tool with "tdd" where possible, at pre-agreed seams. Show each new check red as step 2 of [`docs/agents/implementers.md`](../../../docs/agents/implementers.md) says.

Run typechecking regularly, single test files regularly, and the full test suite once at the end.

Once done, commit your work to the current branch, or to a new branch when the current one is `main`.

Then call the Skill tool with "code-review" to review the work. Before fixing a finding, read the repair rules the root instructions list and classify the finding as `OPS-3` says. Commit any fixes on top.

Finally, open the pull request with the "pr" skill, closing the ticket, and merge it as [`docs/agents/merging.md`](../../../docs/agents/merging.md) says.
