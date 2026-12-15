# shellcheck shell=bash
# The table's pin of a client, as `PINNED` in table/src/admission.rs gives it. Sourced by
# scripts/check-clients and scripts/compare-claude-versions from the checkout's root.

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
