# Merging a pull request

The agent merges its own pull request: once the code review's fixes pass `scripts/check-workspace`, the code review is the review. These steps merge a pull request into the default branch; `scripts/merge-ticket` instead merges a spec's ticket branch into its integration branch, as [`implement-spec`](../../.claude/skills/implement-spec/SKILL.md) says.

1. **Close what it completes.** Rewrite the body, keeping its closing references, and check that `gh pr view --json closingIssuesReferences` lists exactly what it completes: its tickets, and the spec when it completes the spec. For a few seconds after `gh pr create` it lists nothing: read it again before changing the body. Name a ticket resolved elsewhere, such as by a live run or in another repository, as `Part of #N`: a closing word before its number closes it on merge.
2. **Comment the code review's reports** on it.
3. **Post a publication record.** Read the rules the root instructions list before merge, then comment the exact commits, each decision with who accepted it, and each limitation the owner has not accepted.
4. **Merge** it once the hosted checks pass (`gh pr merge --merge`, after marking a draft ready), and pull the default branch. They take about 4 minutes, and show that a clean clone passes, which a run in your own checkout cannot. When one fails, fix the cause and run `scripts/check-workspace` again on the new head.
5. **Hand off**, with the texts written while the hosted checks run. Open each follow-up issue found along the way fully specified, labelled `ready-for-agent`. Comment on the spec, or on the ticket when it has none, what is done and what the next session starts from.
