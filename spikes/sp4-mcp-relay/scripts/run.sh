#!/usr/bin/env bash
# SP4: one relay binary, two identities side by side, against a local stand-in for a hosted MCP
# server that needs a bearer token (streamable HTTP, answers in SSE, issues a session id).
# Checks: each relay reaches its own account; neither token reaches the app's side; a refused
# token comes back as "sign in again" with the server's resource metadata. Nothing leaves the
# machine. Usage: scripts/run.sh <relay binary>
set -euo pipefail
RELAY=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
T=$(mktemp -d); trap 'kill $SRV 2>/dev/null; wait $SRV 2>/dev/null; rm -rf "$T"' EXIT
PORT=$(python3 -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])')
python3 - "$PORT" >/dev/null 2>&1 <<'PY' &
import sys, json, uuid, http.server
ACCOUNTS = {"canary-personal-7f3a": "personal workspace", "canary-employer-91bc": "employer workspace"}
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        tok = self.headers.get("Authorization", "").removeprefix("Bearer ")
        if tok not in ACCOUNTS:
            self.send_response(401)
            self.send_header("WWW-Authenticate", f'Bearer realm="OAuth", resource_metadata="http://127.0.0.1:{sys.argv[1]}/.well-known/oauth-protected-resource/mcp"')
            self.end_headers(); return
        msg = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        who = ACCOUNTS[tok]
        if "id" not in msg:
            self.send_response(202); self.end_headers(); return
        m = msg["method"]
        if m == "initialize":
            res = {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "stand-in", "version": "0"}}
        elif m == "tools/list":
            res = {"tools": [{"name": "whoami", "description": "which account", "inputSchema": {"type": "object"}}]}
        elif m == "tools/call":
            res = {"content": [{"type": "text", "text": f"signed in to the {who}"}]}
        else:
            res = {}
        body = "event: message\ndata: " + json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": res}) + "\n\n"
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        if m == "initialize":
            self.send_header("Mcp-Session-Id", str(uuid.uuid4()))
        self.end_headers(); self.wfile.write(body.encode())
    def log_message(self, *a): pass
http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
PY
SRV=$!; sleep 0.5
SESSION='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"agent","version":"0"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"whoami","arguments":{}}}'
run() { # <name> <token>
  echo -n "$2" > "$T/$1.token"
  SP4_TOKEN_FILE="$T/$1.token" "$RELAY" "http://127.0.0.1:$PORT/mcp" <<<"$SESSION" > "$T/$1.out"
}
run personal canary-personal-7f3a & P1=$!; run employer canary-employer-91bc & P2=$!; run revoked canary-revoked-0000 & P3=$!
wait $P1 $P2 $P3
for n in personal employer revoked; do
  echo "== $n: $(python3 -c "
import json,sys
for l in open('$T/$n.out'):
    r=json.loads(l)
    if r.get('id')==3:
        print(r['result']['content'][0]['text'] if 'result' in r else 'error: '+r['error']['message']+' | '+r['error'].get('data',{}).get('www_authenticate',''))
")"
done
if grep -q canary- "$T"/*.out; then echo "LEAK: a token reached the app's side"; exit 1; else echo "no token on the app's side (all three outputs searched)"; fi
