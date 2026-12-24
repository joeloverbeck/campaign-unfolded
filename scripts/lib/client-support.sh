# shellcheck shell=bash
# shellcheck disable=SC2034
# What each client's check depends on. Sourced from the checkout's root by
# scripts/check-workspace, which runs the checks whose sources a branch changes,
# scripts/check-clients, which keeps a pass by them, and scripts/check-tests.

# The files of table/tests/support that no client check uses, by module name. A change to
# one of them alone runs no client check, which took at least 5 minutes 44 seconds of #147's
# run for nothing. scripts/check-tests refuses a client check that comes to use one.
unused_by_client_checks=(free window)

# The launch profile's sources, each client's check, and the scripts that decide how it is
# run: #162 changed two of those, and its merged head never ran the Codex check.
# scripts/check-workspace, which changes often, is not one. scripts/test-pins holds the lists.
profile_sources=(table/src/admission.rs table/src/bridge.rs table/src/runtime.rs table/src/bin/campaign-seat.rs)
support_sources=(table/tests/support)
for module in "${unused_by_client_checks[@]}"; do
  support_sources+=(":(exclude)table/tests/support/$module.rs")
done
claude_sources=("${profile_sources[@]}" table/tests/pinned_claude.rs "${support_sources[@]}"
  scripts/check-clients scripts/lib/pins.sh scripts/lib/client-support.sh)
codex_sources=("${profile_sources[@]}" table/tests/codex_live.rs "${support_sources[@]}"
  scripts/check-clients scripts/lib/pins.sh scripts/lib/client-support.sh scripts/lib/side-by-side.sh)
