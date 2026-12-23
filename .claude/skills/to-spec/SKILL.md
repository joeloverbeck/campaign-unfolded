---
name: to-spec
description: "Turn the current conversation into a spec and publish it to the project issue tracker: no interview, just synthesis of what you've already discussed."
disable-model-invocation: true
---

This skill takes the current conversation context and codebase understanding and produces a spec. Do NOT interview the user; just synthesize what you already know.

The issue tracker and triage label vocabulary should have been provided to you. If not, tell the user to run `/setup-matt-pocock-skills`.

## Process

1. Explore the repo to understand the current state of the codebase, if you haven't already. When the spec rests on more code than a few calls would read, send a read-only helper to each area of it, at the root instructions' choice for `Explore` sweeps, to report what the code does today, each claim with its `file:line` at a named commit. Save each report in the decision log, or in a scratch file outside the checkout when no grilling kept one, so that it outlives a compaction, and read for yourself only the lines a decision rests on: #205's session read 366,000 characters of code itself, and the one helper it sent returned 11,000. Use the project's domain glossary vocabulary throughout the spec, and respect any ADRs in the area you're touching.

2. Sketch out the seams at which you're going to test the feature. Existing seams should be preferred to new ones. Use the highest seam possible. If new seams are needed, propose them at the highest point you can. The fewer seams across the codebase, the better - the ideal number is one.

3. Write the spec as a draft outside the checkout, using the template below.

4. Have one reviewer sub-agent with a fresh context window check the draft before it is published, at the root instructions' choice for code reviewers. Give it the draft, the decision log when a grilling session kept one, and the foundations, studies and code the draft cites. Its brief: "Report each place where the draft contradicts or misattributes a source, contradicts itself, leaves out a decision the user made, or states something about today's code that the code does not bear out. Quote both lines. Then report each case where a build that follows the draft exactly would still break what the spec is for, step by step. Under 500 words." Check each finding against its source and correct the draft. The last question found three leaks in #205's draft.

5. Give the user the corrected draft and ask, in one message, whether the seams match their expectations and whether they agree with each thing the spec decides that the foundations leave open. Wait for the answers and correct the draft to them.

6. Publish the spec to the project issue tracker. Apply the `ready-for-agent` triage label - no need for additional triage.

<spec-template>

## Problem Statement

The problem that the user is facing, from the user's perspective.

## Solution

The solution to the problem, from the user's perspective.

## User Stories

A LONG, numbered list of user stories. Each user story should be in the format of:

1. As an <actor>, I want a <feature>, so that <benefit>

<user-story-example>
1. As a mobile bank customer, I want to see balance on my accounts, so that I can make better informed decisions about my spending
</user-story-example>

This list of user stories should be extremely extensive and cover all aspects of the feature.

## Implementation Decisions

A list of implementation decisions that were made. This can include:

- The modules that will be built/modified
- The interfaces of those modules that will be modified
- Technical clarifications from the developer
- Architectural decisions
- Schema changes
- API contracts
- Specific interactions

Do NOT include specific file paths or code snippets. They may end up being outdated very quickly.

Exception: if a prototype produced a snippet that encodes a decision more precisely than prose can (state machine, reducer, schema, type shape), inline it within the relevant decision and note briefly that it came from a prototype. Trim to the decision-rich parts, not a working demo, just the important bits.

## Testing Decisions

A list of testing decisions that were made. Include:

- A description of what makes a good test (only test external behavior, not implementation details)
- Which modules will be tested
- Prior art for the tests (i.e. similar types of tests in the codebase)

## Out of Scope

A description of the things that are out of scope for this spec.

## Further Notes

Any further notes about the feature.

</spec-template>
