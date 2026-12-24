# shellcheck shell=bash
# Run two commands at once and report both. Sourced by scripts/check-workspace, which runs
# the Codex check when this file changes, and by scripts/lib/sitting-beside-others;
# scripts/test-side-by-side holds its cases.

# The processes started below process $1, each on a line.
descendants() {
  local child
  for child in $(pgrep -P "$1" || true); do
    echo "$child"
    descendants "$child"
  done
}

# End processes $@ and everything started below them. The list is read before the first
# signal, since a child whose parent has ended is no longer found below it. What ignores a
# TERM for two seconds, as the window's agent seats do, is killed.
end_trees() {
  local root pid all=() left=()
  for root in "$@"; do
    mapfile -t -O "${#all[@]}" all < <(echo "$root" && descendants "$root")
  done
  kill -TERM "${all[@]}" 2>/dev/null || true
  for _ in {1..20}; do
    left=()
    for pid in "${all[@]}"; do
      # An ended process that nobody has collected still answers a signal.
      if [[ -r /proc/$pid/stat ]] && ! grep -q '^State:[[:space:]]*Z' "/proc/$pid/status" 2>/dev/null; then
        left+=("$pid")
      fi
    done
    ((${#left[@]})) || return 0
    sleep 0.1
  done
  kill -KILL "${left[@]}" 2>/dev/null || true
}

# End the parts side_by_side started, processes $@, once a signal has asked for it.
end_parts() {
  trap '' INT TERM HUP
  echo "${0##*/}: interrupted; ending both parts" >&2
  end_trees "$@"
  exit 130
}

# side_by_side LOG BEHIND_NAME FRONT_NAME BEHIND_COMMAND... -- FRONT_COMMAND...
#
# The front command writes where this shell does. What the behind command writes is kept in
# LOG and printed whole once both have ended, so neither part's output runs through the
# other's. The last two lines name each part, how it ended and its own seconds, which tell
# whoever changes what runs together how long each part is (#183). failed_parts then holds
# the names of those that failed. Each part runs to its own end even when the other has
# failed: a part that is cut short cannot end the terminals it opened, and one run then
# tells both results. Fails when either part failed.
#
# An interrupt, a TERM or a hang-up ends both parts, with every process still below them,
# and exits with 130. What has detached from them by then stays: a tmux server, or a child in
# a process group of its own whose parent a terminal's Ctrl-C ended first.
side_by_side() {
  local log=$1 behind_name=$2 front_name=$3 behind_command=()
  shift 3
  while [[ $1 != -- ]]; do
    behind_command+=("$1")
    shift
  done
  shift
  local behind='' front='' signalled='' began=$SECONDS first='' second=''
  local -A status=() took=()
  failed_parts=()
  mkdir -p "$(dirname "$log")"
  # A signal that comes before both parts are known waits until they are.
  trap 'signalled=1; [[ -z $front ]] || end_parts "$front" "$behind"' INT TERM HUP
  # A command that a script starts with & ignores an interrupt, and so would all it starts.
  env --default-signal=INT,QUIT "${behind_command[@]}" >"$log" 2>&1 &
  behind=$!
  env --default-signal=INT,QUIT "$@" &
  front=$!
  [[ -z $signalled ]] || end_parts "$front" "$behind"
  # Whichever part ends first is waited for first, so that each has its own time.
  status=(["$front"]=0 ["$behind"]=0)
  wait -n -p first "$front" "$behind" || status[$first]=$?
  took[$first]=$((SECONDS - began))
  second=$front
  if [[ $first == "$front" ]]; then
    second=$behind
    echo "${0##*/}: $front_name ended (exit ${status[$front]}); waiting for $behind_name"
  fi
  wait "$second" || status[$second]=$?
  took[$second]=$((SECONDS - began))
  trap - INT TERM HUP
  echo "${0##*/}: the output of $behind_name, also in $log:"
  cat "$log"
  # The failures come last, so a capped read cannot end on the part that passed.
  if ((status[$front] == 0)); then echo "${0##*/}: $front_name passed in ${took[$front]} s"; fi
  if ((status[$behind] == 0)); then echo "${0##*/}: $behind_name passed in ${took[$behind]} s"; fi
  if ((status[$front] != 0)); then
    failed_parts+=("$front_name")
    echo "error: $front_name failed after ${took[$front]} s (exit ${status[$front]})" >&2
  fi
  if ((status[$behind] != 0)); then
    failed_parts+=("$behind_name")
    echo "error: $behind_name failed after ${took[$behind]} s (exit ${status[$behind]})" >&2
  fi
  ((${#failed_parts[@]} == 0))
}
