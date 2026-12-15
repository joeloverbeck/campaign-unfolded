"""Run tool calls from a JSON file against one of the editors, printing one line per call.

usage: mcp_client.py <vectorcraft|figcraft|effectcraft> <calls.json>
  calls.json: [{"tool": name, "arguments": {...}, "note": "...", "show": 300, "stop": true}]

A call fails when the editor reports an error or a batch reports a failed step. The run stops at the
first failure unless that call sets "stop" to false, and exits 1 if any call failed.
"""
import json
import sys

from artmcp import Session, ToolError

KEYS = {"tool", "arguments", "note", "show", "stop"}


def outcome(data):
    """(summary, failed) for one call's result."""
    if isinstance(data, dict) and "completed" in data:
        bad = [r for r in data.get("results", []) if isinstance(r, dict) and r.get("ok") is False]
        first = json.dumps(bad[0])[:300] if bad else None
        return f"completed={data['completed']} failed={data['failed']} firstError={first}", bool(data.get("failed"))
    return (data if isinstance(data, str) else json.dumps(data)), False


def main():
    server, calls_path = sys.argv[1], sys.argv[2]
    calls = json.load(open(calls_path, encoding="utf-8"))
    for i, call in enumerate(calls):
        unknown = sorted(set(call) - KEYS)
        if unknown or "tool" not in call:
            sys.exit(f"call {i}: a call takes {sorted(KEYS)} and needs \"tool\"; found {unknown or sorted(call)}")
    session = Session(server)
    failures = 0
    for i, call in enumerate(calls):
        try:
            summary, failed = outcome(session.tool(call["tool"], **call.get("arguments", {})))
        except ToolError as error:
            summary, failed = str(error), True
        failures += failed
        print(f"{i} {call.get('note', call['tool'])}: {'ERROR ' if failed else ''}{summary[:int(call.get('show', 300))]}")
        if failed and call.get("stop", True):
            break
    session.close()
    sys.exit(1 if failures else 0)


main()
