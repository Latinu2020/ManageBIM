#!/usr/bin/env python3
"""MCP stdio bridge for the ManageBIM Navisworks live agent.

The Navisworks add-in ("ManageBIM > Live Link > Live MCP bridge") opens a small
HTTP server on 127.0.0.1:8765. This script speaks MCP over stdio and forwards
tool calls to it, so an MCP client (OpenCode, Claude, ...) can read the open
Navisworks document live and run a few safe commands.

Register in OpenCode (~/.config/opencode/opencode.json):

  "mcp": {
    "navisworks": {
      "type": "local",
      "command": ["python", "C:\\\\Data\\\\github\\\\ManageBIM\\\\tools\\\\navis_mcp_server.py"],
      "enabled": true
    }
  }

Requires the Navisworks add-in built after 0.30.9 and the bridge started from
the ManageBIM hub window (Tools > Addons 1 > ManageBIM > Live Link > Live MCP bridge).
"""
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

PORT = int(os.environ.get("MANAGEBIM_NAVIS_PORT", "8765"))
BASE = "http://127.0.0.1:%d" % PORT

TOOLS = [
    {
        "name": "navis_status",
        "description": "Live status of Navisworks: open document, models, selection count, whether Live Link sync is on.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "navis_selection",
        "description": "The current Navisworks selection (id, name, class, property count), live.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "navis_elements",
        "description": "Find Navisworks elements by name; returns id / name / class, capped by limit.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "filter": {"type": "string", "description": "case-insensitive name filter"},
                "limit": {"type": "integer", "description": "max elements (1..2000, default 200)"},
            },
        },
    },
    {
        "name": "navis_command",
        "description": "Run a command in Navisworks: sync (toggle Live Link), select (by name filter), export (.bimc path).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "enum": ["sync", "select", "export"]},
                "filter": {"type": "string", "description": "for 'select': name filter"},
                "path": {"type": "string", "description": "for 'export': destination .bimc file"},
            },
            "required": ["name"],
        },
    },
    {
        "name": "navis_live_link",
        "description": "Turn the Navisworks <-> ManageBIM selection Live Link on / off / toggle.",
        "inputSchema": {
            "type": "object",
            "properties": {"action": {"type": "string", "enum": ["on", "off", "toggle"], "default": "toggle"}},
        },
    },
]


def http(path, body=None):
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(
        BASE + path,
        data=data,
        headers={"Content-Type": "application/json"} if data else {},
        method="POST" if data else "GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.loads(r.read().decode("utf-8"))
    except Exception as exc:  # bridge not started / Navisworks closed
        return {"ok": False, "error": str(exc), "hint": "Start the bridge: Navisworks > Tools > Addons 1 > ManageBIM > Live Link > Live MCP bridge"}


def call(name, args):
    if name == "navis_status":
        return http("/status")
    if name == "navis_selection":
        return http("/selection")
    if name == "navis_elements":
        q = urllib.parse.urlencode({
            "filter": args.get("filter", ""),
            "limit": str(args.get("limit", 200)),
        })
        return http("/elements?" + q)
    if name == "navis_command":
        return http("/command", {"name": args.get("name", ""), "filter": args.get("filter", ""), "path": args.get("path", "")})
    if name == "navis_live_link":
        action = args.get("action", "toggle")
        st = http("/status")
        if not st.get("ok"):
            return st
        current = bool(st.get("sync"))
        if action == "toggle" or (action == "on" and not current) or (action == "off" and current):
            return http("/command", {"name": "sync"})
        return {"ok": True, "sync": current, "changed": False}
    return {"ok": False, "error": "unknown tool " + name}


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except Exception:
            continue
        if "id" not in msg:
            continue  # notifications (initialized, cancelled, ...)
        rid, method = msg["id"], msg.get("method", "")
        params = msg.get("params") or {}
        if method == "initialize":
            result = {
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {"listChanged": False}},
                "serverInfo": {"name": "managebim-navisworks", "version": "0.30.9"},
            }
        elif method == "tools/list":
            result = {"tools": TOOLS}
        elif method == "tools/call":
            data = call(params.get("name", ""), params.get("arguments") or {})
            result = {"content": [{"type": "text", "text": json.dumps(data, ensure_ascii=False)}]}
        else:
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": rid, "error": {"code": -32601, "message": "method not found"}}) + "\n")
            sys.stdout.flush()
            continue
        sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": rid, "result": result}) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
