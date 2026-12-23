---
name: implement
description: "Implement a piece of work based on a spec or set of tickets."
disable-model-invocation: true
---

Implement the work described by the user in the spec or tickets.

If the user passes a ticket reference, fetch it (and its spec, if any) from the issue tracker and state its title before starting. If the reference is ambiguous, ask.

Before any other step, read the rules the root instructions list for accepting or activating work. Then follow [Selecting work](../../../docs/agents/issue-tracker.md#selecting-work) to its end.

Run `scripts/check-pins`. When it says that a branch cannot be checked without the pinned program, and the ticket may change a source of that client's check, [move that pin](../../../docs/agents/clients.md#moving-a-pin) first. A pin also moves before a live run.

Call the Skill tool with "tdd" where possible, at pre-agreed seams. Show each new check red as step 2 of [`docs/agents/implementers.md`](../../../docs/agents/implementers.md) says.

Run typechecking regularly and single test files regularly.

Once done, correct the documents as step 6 of [`docs/agents/implementers.md`](../../../docs/agents/implementers.md) says, and commit your work to the current branch, or to a new branch when the current one is `main`.

When a check outlasts a review, as the `recap` part of `table/tests/codex_live.rs` does, start the review while it runs and tell the reviewers which result is still to come. The run still reads the checkout, so make the review's fixes meanwhile in a clone and commit them there. Once the run ends, bring them over with `git fetch CLONE BRANCH && git merge --ff-only FETCH_HEAD`. Then run the check once on the fixed commit.

Then call the Skill tool with "code-review" to review the work, telling the Spec reviewer that `scripts/check-workspace` runs after the review, and each gap you saw and left, with your reason. Before fixing a finding, read the repair rules the root instructions list and classify the finding as `OPS-3` says. Commit any fixes on top. When a fix adds a rule, a case or an output that the findings did not spell out, send its commit back to the Spec reviewer, with what you ran on it, before the workspace check.

Run `scripts/check-workspace` once, on the head you will merge and once `scripts/check-pr-base` passes there: after the review's fixes, or after the review when it finds none. Make no edits while it runs, so its result covers that head. Read its last line, and handle a failure in a test the change cannot reach, as step 7 of [`docs/agents/implementers.md`](../../../docs/agents/implementers.md) says.

While it runs, push that head and open a draft pull request with the "pr" skill, closing the ticket, so that the hosted checks run beside it. Once it passes, put its last line in the body and merge as [`docs/agents/merging.md`](../../../docs/agents/merging.md) says.

When you end a turn to wait, say what is running, when it began and when it should end, by its last run's time. Take the start from `date +%T`, run in the message that starts it.
