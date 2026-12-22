---
name: implement
description: "Implement a piece of work based on a spec or set of tickets."
disable-model-invocation: true
---

Implement the work described by the user in the spec or tickets.

If the user passes a ticket reference, fetch it (and its spec, if any) from the issue tracker and state its title before starting. If the reference is ambiguous, ask.

Before any other step, read the rules the root instructions list for accepting or activating work.

Run `scripts/check-pins`. When it names a client past its pin and the ticket may change a launch profile source, [move that pin](../../../docs/agents/clients.md#moving-a-pin) first.

Call the Skill tool with "tdd" where possible, at pre-agreed seams. Show each new check red as step 2 of [`docs/agents/implementers.md`](../../../docs/agents/implementers.md) says.

Run typechecking regularly and single test files regularly.

Once done, correct the documents as step 6 of [`docs/agents/implementers.md`](../../../docs/agents/implementers.md) says, and commit your work to the current branch, or to a new branch when the current one is `main`.

When a check outlasts a review, as the `recap` part of `table/tests/codex_live.rs` does, start the review while it runs and tell the reviewers which result is still to come. Then run the check once on the fixed commit.

Then call the Skill tool with "code-review" to review the work, telling the Spec reviewer that `scripts/check-workspace` runs after the review, and each gap you saw and left, with your reason. Before fixing a finding, read the repair rules the root instructions list and classify the finding as `OPS-3` says. Commit any fixes on top. When a fix adds a rule, a case or an output that the findings did not spell out, send its commit back to the Spec reviewer, with what you ran on it, before the workspace check.

Run `scripts/check-workspace` once, on the head you will merge: after the review's fixes, or after the review when it finds none. Make no edits while it runs, so its result covers that head. Read its last line, and handle a failure in a test the change cannot reach, as step 7 of [`docs/agents/implementers.md`](../../../docs/agents/implementers.md) says.

Finally, open the pull request with the "pr" skill, closing the ticket, and merge it as [`docs/agents/merging.md`](../../../docs/agents/merging.md) says.
