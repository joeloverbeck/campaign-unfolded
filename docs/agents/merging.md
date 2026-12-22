# Merging a pull request

The agent merges its own pull request: once the code review's fixes pass `scripts/check-workspace`, the code review is the review. Run `scripts/check-pr-base` before opening a pull request so local `scripts/check-workspace` covers live `origin/main`. These steps merge a pull request into the default branch; `scripts/merge-ticket` instead merges a spec's ticket branch into its integration branch, as [`implement-spec`](../../.claude/skills/implement-spec/SKILL.md) says.

1. **Close what it completes.** Rewrite the body, keeping its closing references, and check that `gh pr view --json closingIssuesReferences` lists exactly what it completes: its tickets, and the spec when it completes the spec. For a few seconds after `gh pr create` it lists nothing: read it again before changing the body. Name a ticket resolved elsewhere, such as by a live run or in another repository, as `Part of #N`: a closing word before its number closes it on merge.
2. **Comment the code review's reports** on it, lightly cleaned, in this form:
   - `## Code review of <commit>`: who read it, on which model and effort, and the full commit;
   - `## Standards` and `## Spec`: each report, its findings numbered;
   - `## What became of them`: for each finding, the commit that fixes it and whether a reviewer has read that commit, or why it is left.
3. **Post a publication record.** Read the rules the root instructions list before merge, then comment in this form:
   - `## Publication record`: the rules read, and the constitution's revision;
   - **Commits**: each in full, and the commit of the default branch they go onto;
   - **Decisions, and who accepted each**: the owner, with the date; the issue; a standing choice; or the agent, where the owner was not asked;
   - **Limitations the owner has not accepted**, among them each commit that no reviewer has read.

   This is the whole form of both comments: write them from here, without opening an older pull request.
4. **Merge** it once `scripts/check-pr-base` confirms `HEAD` contains live `origin/main` and the hosted checks pass (`gh pr merge --merge`, after marking a draft ready), and pull the default branch. They take about 4 minutes, and show that a clean clone passes, which a run in your own checkout cannot. When one fails, fix the cause and run `scripts/check-workspace` again on the new head.
5. **Hand off**, with the texts written while the hosted checks run. Open each follow-up issue found along the way fully specified, as [Writing an issue](issue-tracker.md#writing-an-issue) says, labelled `ready-for-agent`. Comment on the spec, or on the ticket when it has none, what is done and what the next session starts from.
