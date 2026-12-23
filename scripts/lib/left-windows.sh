# shellcheck shell=bash
# Find the agent-seat windows that a run of the tests left, and end them. Sourced by
# scripts/check-workspace; scripts/test-left-windows holds its cases.
#
# Each test ends the windows it starts. One that leaks them, or that is stopped before its
# end, leaves GPU memory held in the session's memory scope, and they ignore SIGTERM (#105's
# review).

# agent_seat_windows TARGET
#
# The processes, each on a line, that run a program below the folder TARGET as an agent-seat
# window. They are found by the program and its arguments: to outlive what started it, a seat
# starts itself again through /proc/self/exe, which names the process `exe`. The first search
# asked for the name `campaign-window` and never found one (#197's retro).
agent_seat_windows() {
  local program
  # Processes end while they are looked at, and others' programs cannot be read.
  while read -r program; do
    if grep -qzx -- '--agent-seat' "${program%/exe}/cmdline" 2>/dev/null; then
      basename "${program%/exe}"
    fi
  done < <(find /proc -maxdepth 2 -path '/proc/[0-9]*/exe' -lname "$1/*" 2>/dev/null || true)
}

# end_left_windows TARGET BEFORE
#
# End the agent-seat windows of TARGET that are not among BEFORE, which agent_seat_windows
# printed before the run, and fail when there were any. A window may take five seconds to end
# by itself.
end_left_windows() {
  local left second
  for second in {0..5}; do
    left=$(comm -13 <(sort <<<"$2") <(agent_seat_windows "$1" | sort))
    [[ -n $left ]] || return 0
    ((second == 5)) || sleep 1
  done
  # shellcheck disable=SC2086
  kill -KILL $left 2>/dev/null || true
  echo "error: the tests left agent-seat windows running, now ended: ${left//$'\n'/ }" >&2
  return 1
}
