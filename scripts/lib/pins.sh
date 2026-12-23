# shellcheck shell=bash
# The table's pin of a client, as `PINNED` in table/src/admission.rs gives it. Sourced by
# scripts/check-clients, scripts/check-pins, scripts/check-workspace and
# scripts/compare-claude-versions from the checkout's root; scripts/test-pins holds its cases.

# Print the version pinned for client $1, claude or codex.
pin_of() {
  local name
  case $1 in
    claude) name=ClaudeCode ;;
    codex) name=Codex ;;
    *) return 1 ;;
  esac
  # The version is read inside its own client's entry of PINNED, never the next one's.
  awk -v want="client: Client::$name," '
    /^pub const PINNED/ { pins = 1; next }
    pins && /^\];/ { exit }
    pins && index($0, want) { found = 1; next }
    found && /^ *}/ { exit }
    found && /version: "/ { sub(/.*version: "/, ""); sub(/".*/, ""); print; exit }
  ' table/src/admission.rs
}

# Print the version that client $1's program $2 says it is, as the table reads it
# (admission.rs): Claude Code's first word, Codex's last. Nothing when it says none.
version_of() {
  { "$2" --version 2>/dev/null || true; } | awk -v last="$([[ $1 == codex ]] && echo 1)" '
    NF { if (!seen) { first = $1; seen = 1 } final = $NF }
    END { print (last ? final : first) }'
}

# When the installed client $1 is past its pin, print where its installer still keeps the
# program of the pinned release. Fail when it keeps none, or when the client is not past its
# pin.
kept_program() {
  local client=$1 pin installed program programs=()
  pin=$(pin_of "$client")
  installed=$(version_of "$client" "$client")
  [[ -n $installed && $installed != "$pin" ]] || return 1
  case $client in
    claude) programs=("$HOME/.local/share/claude/versions/$pin") ;;
    codex) programs=("$HOME/.codex/packages/standalone/releases/$pin-"*/bin/codex) ;;
  esac
  for program in "${programs[@]}"; do
    # Asked for its version too: 0.5.0's folders are found by a name that 0.5.0-alpha.2's
    # also fits.
    if [[ -f $program && -x $program && $(version_of "$client" "$program") == "$pin" ]]; then
      echo "$program"
      return
    fi
  done
  return 1
}

# Say, as the calling script, that the installed client $1 is not the version the table pins.
past_pin() {
  echo "${0##*/}: $1 $(version_of "$1" "$1") is installed, and the table admits $(pin_of "$1") alone."
}

# Succeed when the installed client $1 is the version the table pins; otherwise say how it
# differs, as the calling script, and fail.
at_pin() {
  local client=$1 pin installed caller=${0##*/}
  pin=$(pin_of "$client")
  if [[ -z $pin ]]; then
    echo "$caller: no $client pin found in PINNED in table/src/admission.rs." >&2
    return 1
  fi
  installed=$(version_of "$client" "$client")
  if [[ -z $installed ]]; then
    echo "$caller: $client is not installed, or printed no version." >&2
    return 1
  fi
  if [[ $installed != "$pin" ]]; then
    echo "$(past_pin "$client") Move the pin first: docs/agents/clients.md#moving-a-pin" >&2
    return 1
  fi
}

# For a check that records nothing. As at_pin, but when the installed client $1 is past its
# pin and the pinned release's program is still on disk, put that program first on PATH for
# the calling script and all it starts, and say so: a branch whose launch profile was written
# for the pinned release need not wait for the pin to move (#198). A check that records uses
# at_pin, since the launcher runs the installed client, which admission.rs holds to the pin.
pinned_first() {
  local client=$1 pin program folder
  if ! program=$(kept_program "$client"); then
    # Handed back, so that the line the calling script says it stopped at is its own.
    at_pin "$client" || return 1
    return 0
  fi
  pin=$(pin_of "$client")
  # Said before PATH changes, while the installed client is still the first there.
  echo "$(past_pin "$client") Checking with $pin, which is still on disk: $program"
  # Claude Code's file is named by its version, so a link gives it the client's name.
  folder=$PWD/target/tmp/pinned-clients/$client-$pin
  mkdir -p "$folder"
  ln -sfn "$program" "$folder/$client"
  PATH=$folder:$PATH
}
