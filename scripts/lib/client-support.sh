# shellcheck shell=bash
# The files of table/tests/support that no client check uses, by module name. A change to
# one of them alone runs no client check in scripts/check-workspace, which took at least 5
# minutes 44 seconds of #147's run for nothing. scripts/check-tests refuses a client check
# that comes to use one. Sourced by both from the checkout's root.
# shellcheck disable=SC2034
unused_by_client_checks=(free window)
