# shellcheck shell=bash
# The table's pin of a client, as `PINNED` in table/src/admission.rs gives it. Sourced by
# scripts/check-clients, scripts/check-pins, scripts/check-workspace and
# scripts/compare-claude-versions from the checkout's root.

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

# Succeed when the installed client $1 is the version the table pins; otherwise say how it
# differs, as the calling script, and fail.
at_pin() {
  local client=$1 pin installed caller=${0##*/}
  pin=$(pin_of "$client")
  if [[ -z $pin ]]; then
    echo "$caller: no $client pin found in PINNED in table/src/admission.rs." >&2
    return 1
  fi
  # Read as the table reads it (admission.rs): Claude Code's first word, Codex's last.
  installed=$("$client" --version 2>/dev/null | awk -v last="$([[ $client == codex ]] && echo 1)" '
    NF { if (!seen) { first = $1; seen = 1 } final = $NF }
    END { print (last ? final : first) }') || installed=""
  if [[ -z $installed ]]; then
    echo "$caller: $client is not installed, or printed no version." >&2
    return 1
  fi
  if [[ $installed != "$pin" ]]; then
    echo "$caller: $client $installed is installed, and the table admits $pin alone." \
      "Move the pin first: docs/agents/clients.md#moving-a-pin" >&2
    return 1
  fi
}
