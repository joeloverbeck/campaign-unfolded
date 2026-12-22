# shellcheck shell=bash
# Split `cargo test` in two, so that side_by_side can run its longest program beside the
# rest. Sourced by scripts/check-workspace; scripts/test-set-apart holds its cases.

# set_apart NAME CARGO_TEST_ARGUMENTS...
#
# Leaves two commands: `apart` runs the test file NAME alone, and `rest` runs every other
# test of `cargo test CARGO_TEST_ARGUMENTS`. The rest is the whole selection, with that one
# program passed over by its path, and no list of the others: a list would leave out a test
# file added later. Builds the program that is set apart. Fails when NAME is not the name of
# exactly one test file of the selection.
set_apart() {
  local name=$1 program runner
  shift
  apart=(cargo test "$@" --test "$name")
  program=$("${apart[@]}" --no-run --message-format json-render-diagnostics \
    | grep -F '"kind":["test"]' | grep -o '"executable":"[^"]*"' | cut -d'"' -f4) || true
  if [[ ! -x $program ]]; then
    echo "error: not one test file is called $name, so it cannot be set apart" >&2
    return 1
  fi
  # Cargo starts each program as `bash -c RUNNER THE_ONE_APART PROGRAM ARGUMENTS...`.
  # shellcheck disable=SC2016
  runner='if [[ $1 == "$0" ]]; then echo "passed over: it runs apart"; else exec "$@"; fi'
  # shellcheck disable=SC2034
  rest=(cargo test "$@" --config "target.'cfg(all())'.runner = ['bash', '-c', '$runner', '$program']")
}
