# Issue tracker: GitHub

Issues and specs for this repo live as GitHub issues. Use the `gh` CLI for all operations.

## Conventions

- **Create an issue**: `gh issue create --title "..." --body "..."`. Use a heredoc for multi-line bodies.
- **Read an issue**: `gh issue view <number> --json number,title,body,labels,comments`.
- **List issues**: `gh issue list --state open --json number,title,body,labels,comments --jq '[.[] | {number, title, body, labels: [.labels[].name], comments: [.comments[].body]}]'` with appropriate `--label` and `--state` filters.
- **Make an issue a sub-issue of a parent**: `gh issue create --parent <parent> ...`, or `gh issue edit <parent> --add-sub-issue <child>` afterwards (`gh` 2.94+). Older `gh`: `gh api --method POST repos/<owner>/<repo>/issues/<parent>/sub_issues -F sub_issue_id=<child-db-id>` (database id, as in **Blocking** below). Without sub-issues, put `Part of #<parent>` at the top of the child body.
- **Blocking**: GitHub's **native issue dependencies**, the canonical, UI-visible representation. Add an edge with `gh issue create --blocked-by <n>,<n> ...` or `gh issue edit <child> --add-blocked-by <blocker>` (`gh` 2.94+). Older `gh`: `gh api --method POST repos/<owner>/<repo>/issues/<child>/dependencies/blocked_by -F issue_id=<blocker-db-id>`, where `<blocker-db-id>` is the blocker's numeric **database id** (`gh api repos/<owner>/<repo>/issues/<n> --jq .id`, _not_ the `#number` or `node_id`). Where dependencies aren't available, fall back to a `Blocked by: #<n>, #<n>` line at the top of the child body. A ticket is unblocked when every blocker is closed.
- **Count open blockers**: `gh api repos/<owner>/<repo>/issues/<n> --jq .issue_dependencies_summary.blocked_by` (open blockers only; 0 means startable). `gh issue view <n> --json blockedBy` also lists closed blockers, so filter it: `--jq '[.blockedBy.nodes[] | select(.state == "OPEN")] | length'`.
- **Link to a repository file** in an issue, a comment or a pull request body with a blob URL at a full commit (`https://github.com/<owner>/<repo>/blob/<sha>/<path>`). A relative link does not resolve there.
- **Comment on an issue**: `gh issue comment <number> --body "..."`
- **Apply / remove labels**: `gh issue edit <number> --add-label "..."` / `--remove-label "..."`
- **An issue that a spec covers** stays open with its label until the owner accepts the work. Comment on it with the spec's number, and have the spec's last ticket say that the issue closes with it. `/triage` reads an issue without a label as never triaged.
- **Close**: post the explanation with `gh issue comment <number> --body "..."`, then `gh issue close <number>`. On an already-closed issue, `gh issue close --comment` drops the comment and still exits 0.

Infer the repo from `git remote -v`; `gh` does this automatically when run inside a clone.

File issues only into the user's own repo. Never file into `mattpocock/skills` (the repo these skills come from) unless the user owns it. In a fork, `gh` can default to the upstream parent, so before the first `gh issue create` of a session, check the target with `gh repo view --json nameWithOwner` and confirm it with the user if it is not their repo.

## Selecting work

A session sees only its own issue, so it counts the finished ones here (`WORK-3`). Thirteen were closed after #117's live sitting before a session counted.

1. **Find the last real use** the owner accepted of what the spec in progress is after: the newest closed ticket for a live run, or for a sitting of their own. Take when the last of it closed, the ticket or an issue its pull request closed with it: `gh api graphql -F owner='{owner}' -F repo='{repo}' -F n=<ticket> -f query='query($owner:String!,$repo:String!,$n:Int!){repository(owner:$owner,name:$repo){issue(number:$n){closedAt closedByPullRequestsReferences(first:9){nodes{closingIssuesReferences(first:50){nodes{closedAt}}}}}}}' --jq '[.data.repository.issue | .closedAt, .closedByPullRequestsReferences.nodes[].closingIssuesReferences.nodes[].closedAt] | max'`. What the owner accepted with it is no work completed since: #83 closed a second after #118, in the same merge, and was counted.
2. **Count the issues completed since:** `gh issue list --state closed --limit 100 --search "closed:><that time> reason:completed" --json number,title --jq 'length, (.[] | "#\(.number) \(.title)")'`. This is the least it can be, since pull requests that close no issue are not in it.
3. **Find the owner's newest decision on where work goes**, in the comments of the spec in progress, read whole: an activation, a pause, or an answer to step 5. When it allows a number of issues, count those completed since its own date too.
4. **Say both** to the owner: the count, and the decision with its date and how far it reaches.
5. **At three or more, start only under a decision that covers the issue** and says why this direction, its scope and appetite, and the number of issues or the event at which you ask again. Without one, ask before starting, with a recommendation: continue, reprioritize, reframe or park. Comment the answer on the spec, where the next session finds it.
6. **Fill in the issue's work selection lines** when it lacks those that the next section asks for.

Labelling an issue `ready-for-agent` does not start it.

## Writing an issue

End an issue for enabling, research, upkeep or adjacent work with **Work selection (`WORK-1`)**, a line for each:

- the bottleneck it removes;
- what follows for the outcome the spec in progress is after;
- who needs it today, or which decision of the owner's waits for it;
- the direct work it displaces;
- when to stop.

An issue whose lines cannot be filled in keeps `needs-triage`.

Check what the body says about the code against today's code: grep where each named function or helper is used, and see that each rule the issue sets for the work can be followed at every site it covers. #90 called a helper single-use when a second file used it, and told a helper to stay a free function where it read a private field.

When the issue moves readers onto a shared helper, compare how deep each reader reads, and what, with what the helper reads. #136 moved a one-level lookup of the GM's profile onto the recursive `walk`, which then read the whole Codex home to find one file.

When the issue fixes a pattern `CODING_STANDARDS.md` flags, grep for the pattern's other instances and name each one as in scope or left out. #130 named one `unwrap_or_default` read in `kept()`, while the same function passed over folders it could not list, and four other test helpers skipped folders they could not list (#133). Search each spelling of the pattern: #133 searched for `read_dir(…).into_iter().flatten()` only, and its review found three readers that skip with `let Ok(..) = read_dir(..) else`, `.ok()` or `.expect(..).flatten()` (#136).

Name a test seam by its test file. A seam's number belongs to its spec: link the spec when you use it. #127 said "a seam-1 test", and only closed spec #105 numbers the seams.

When the body reasons from what an earlier check saw, confirm that check could have failed. #137 said a wait had seen a seat taken, and that wait passed on every response.

When the body says what counts as a case, such as an empty, absent or not-yet-run store, name the code that already decides it and check that the issue's rule agrees with it. #100 said that only a missing store holds no scene, while `Store::open` starts an empty one afresh.

Run each check an issue's done-when names against today's code while writing the issue:

- **A test named as the one that goes red.** Run the mutation with `scripts/mutate` and see that test go red. A test that matches the code's message by its words can be checking another path that prints the same words.
- **A new test that must fail before the fix.** Word it as "Each new test goes red on the old behaviour: a run before the fix, or a `scripts/mutate` probe that restores it." Both are the evidence `CODING_STANDARDS.md` accepts, and a reviewer reading "before the fix" literally would flag the probe.
- **An existing test that must still pass.** Find it, and name it by its function. When there is none, ask for a new one. #147 relied on tests that a closed or replaced window's credential joins nothing, and there were none for a window.
- **A command whose result decides done**, such as a search that should come back empty. Run it, and check that it matches only what the change removes: `grep -w` for a name.
- **A whole run of a check.** Ask for it on something the ticket itself changes, so that the last run before the merge shows it. #198 asked for one on a branch that changes `table/src/admission.rs`, which that ticket left alone, so it took a second run of 9 and a half minutes.

## Pull requests as a triage surface

**PRs as a request surface: no.** _(Set to `yes` if this repo treats external PRs as feature requests; `/triage` reads this flag.)_

When set to `yes`, PRs run through the same labels and states as issues, using the `gh pr` equivalents:

- **Read a PR**: `gh pr view <number>`, then `gh pr view <number> --comments` (off a TTY, `--comments` prints only the comments, not the body), and `gh pr diff <number>` for the diff.
- **List external PRs for triage**: `gh api --paginate 'repos/{owner}/{repo}/pulls?state=open' --jq '.[] | select(.author_association | IN("OWNER","MEMBER","COLLABORATOR") | not) | {number, title, author: .user.login, author_association, labels: [.labels[].name]}'`.
- **Comment / label / close**: `gh pr comment`, `gh pr edit --add-label`/`--remove-label`, `gh pr close`.

GitHub shares one number space across issues and PRs, so a bare `#42` may be either: resolve with `gh pr view 42` and fall back to `gh issue view 42`.

## When a skill says "publish to the issue tracker"

Create a GitHub issue.

## When a skill says "fetch the relevant ticket"

Read it as in **Read an issue** above.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a single issue with **child** issues as tickets.

- **Map**: a single issue labelled `wayfinder:map`, holding the Notes / Decisions-so-far / Fog body. `gh issue create --label wayfinder:map`.
- **Child ticket**: an issue linked to the map as a GitHub sub-issue (see **Make an issue a sub-issue of a parent**). Where sub-issues aren't enabled, add the child to a task list in the map body and put `Part of #<map>` at the top of the child body. Labels: `wayfinder:<type>` (`research`/`prototype`/`grilling`/`task`). Once claimed, the ticket is assigned to the driving dev.
- **Blocking**: see **Blocking** under Conventions.
- **Frontier query**: list the map's open sub-issues with no assignee and no open blocker, in map order; the first wins. `gh api --paginate repos/{owner}/{repo}/issues/<map>/sub_issues --jq '.[] | select(.state == "open" and (.assignees | length) == 0 and .issue_dependencies_summary.blocked_by == 0) | "#\(.number) \(.title)"'`. Without sub-issues, read the children from the map's task list instead, and drop any with an assignee or an open issue in its `Blocked by` line.
- **Claim**: `gh issue edit <n> --add-assignee @me`, the session's first write.
- **Resolve**: `gh issue comment <n> --body "<answer>"`, then `gh issue close <n>`, then append a context pointer (gist + link) to the map's Decisions-so-far.
