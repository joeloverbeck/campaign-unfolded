"""A small MCP stdio session for the project's ArtCraft servers, started as `.mcp.json` starts them."""
import json
import subprocess
from pathlib import Path

# The checkout root: build -> 01-conversation -> rounds -> art -> root.
ROOT = str(Path(__file__).resolve().parents[4])
SERVERS = {
    "vectorcraft": ["vectorcraft-cli", "mcp", "--headless", "--automation-read-root", ".", "--automation-write-root", "art"],
    "figcraft": ["figcraft-cli", "mcp", "--headless", "--automation-read-root", ".", "--automation-write-root", "art"],
    "effectcraft": ["effectcraft-cli", "mcp", "--automation-read-root", ".", "--automation-write-root", "art"],
}


class ToolError(Exception):
    pass


class Session:
    def __init__(self, server):
        self.p = subprocess.Popen(SERVERS[server], cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True, bufsize=1)
        self.n = 0
        self._send("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                  "clientInfo": {"name": "study-script", "version": "0"}})
        self._send("notifications/initialized", notify=True)

    def _send(self, method, params=None, notify=False):
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        if not notify:
            self.n += 1
            msg["id"] = self.n
        self.p.stdin.write(json.dumps(msg) + "\n")
        self.p.stdin.flush()
        if notify:
            return None
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise ToolError("server closed the stream")
            try:
                reply = json.loads(line)
            except ValueError:
                continue
            if reply.get("id") == self.n:
                return reply

    def tool(self, name, **arguments):
        reply = self._send("tools/call", {"name": name, "arguments": arguments})
        if "error" in reply:
            raise ToolError(f"{name}: {json.dumps(reply['error'])[:600]}")
        res = reply["result"]
        text = "\n".join(c.get("text", "") for c in res.get("content", []) if c.get("type") == "text")
        if res.get("isError"):
            raise ToolError(f"{name}: {text[:900]}")
        try:
            return json.loads(text)
        except ValueError:
            return text

    def close(self):
        self.p.stdin.close()
        try:
            self.p.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.p.kill()
