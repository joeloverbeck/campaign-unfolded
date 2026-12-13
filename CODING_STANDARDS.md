# Coding standards

Read at review. Tooling already enforces formatting and lints (`scripts/check-workspace`); these are the judgement calls it cannot make.

## A check must be able to fail

A test, guard or stand-in check that claims a property of a client or the table needs evidence that it goes red when the property is broken (`EVID-4`). Examples: a control run without the setting under test, a probe that restores the old behaviour, or an assertion that the observed file or record exists before checking what it holds. A check that passes when its input is missing, empty or never produced proves nothing.

Flag:
- a test that asserts only that a flag or variable is set, where the claim is about what the client does with it;
- a guard that skips the case it names, such as a `connect` filter that ignores local sockets;
- `unwrap_or_default()`, an empty capture, or a `for` loop over observed requests or logs that passes when the input is missing or empty;
- docs or runbooks claiming real-client behaviour that no recorded run showed. Name the run, or narrow the claim.
