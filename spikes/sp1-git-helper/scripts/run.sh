#!/usr/bin/env bash
# SP1: what git hands a credential helper, and how fast the helper can name the calling repo.
# Runs against a local HTTP server that always answers 401, so git asks the helper and nothing
# leaves the machine. Usage: scripts/run.sh <helper binary>
set -euo pipefail
HELPER=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
T=$(mktemp -d); trap 'kill $SRV 2>/dev/null; wait $SRV 2>/dev/null; rm -rf "$T"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0 SP1_LOG="$T/log.jsonl"
PORT=$(python3 -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])')
python3 - "$PORT" >/dev/null 2>&1 <<'PY' &
import sys, http.server
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(401); self.send_header("WWW-Authenticate", 'Basic realm="sp1"'); self.end_headers()
    do_POST = do_GET
    def log_message(self, *a): pass
http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
PY
SRV=$!; sleep 0.5
URL=http://127.0.0.1:$PORT
mk() { git init -q "$T/$1"; git -C "$T/$1" remote add origin "$URL/$2"; mkdir -p "$T/$1/deep/sub"; }
mk personal snds/personal.git
mk employer acme-employer/product.git
git -C "$T/personal" remote add mirror "$URL/snds/mirror.git"
git -C "$T/personal" commit -q --allow-empty -m init -c user.name=t -c user.email=t@t 2>/dev/null || git -C "$T/personal" -c user.name=t -c user.email=t@t commit -q --allow-empty -m init
git -C "$T/personal" worktree add -q "$T/wt" 2>/dev/null
call() { # <dir> <useHttpPath true|false> <git args...>
  local dir=$1 up=$2; shift 2
  (cd "$dir" && git -c credential.helper="$HELPER" -c credential.useHttpPath="$up" "$@" >/dev/null 2>&1 || true)
}
: > "$SP1_LOG"
call "$T/personal/deep/sub" false ls-remote origin;  echo "case personal-subdir-nopath"   >> "$T/cases"
call "$T/personal/deep/sub" true  ls-remote origin;  echo "case personal-subdir-path"     >> "$T/cases"
call "$T/employer/deep/sub" true  ls-remote origin;  echo "case employer-subdir-path"     >> "$T/cases"
call "$T/wt"                true  ls-remote origin;  echo "case worktree-path"            >> "$T/cases"
call "$T"                   true  ls-remote "$URL/snds/personal.git"; echo "case outside-any-repo" >> "$T/cases"
python3 - "$SP1_LOG" "$T" <<'PY'
import json, sys
rows=[json.loads(l) for l in open(sys.argv[1])]
for r in rows:
    if r["op"]!="get": continue
    f={k:v for k,v in (x.split("=",1) for x in r["fields"])}
    print(json.dumps({"path": f.get("path"), "host": f.get("host"), "cwd": r["cwd"].replace(sys.argv[2],"<T>"),
                      "git_dir": r["git_dir"].replace(sys.argv[2],"<T>"), "remotes": [u.split("/",3)[-1] for u in r["remotes"]], "micros": r["micros"]}))
PY
# Timing: the helper as git runs it, 300 times, end to end and inside the helper.
: > "$SP1_LOG"
python3 - "$T/personal/deep/sub" "$HELPER" "$URL" <<'PY'
import subprocess, sys, time, statistics, json, os
d, helper, url = sys.argv[1:4]
inp = f"protocol=http\nhost={url.split('//')[1]}\npath=snds/personal.git\n\n"
ts=[]
for _ in range(300):
    t=time.perf_counter()
    subprocess.run(["git","-c",f"credential.helper={helper}","-c","credential.useHttpPath=true","credential","fill"],
                   cwd=d, input=inp, capture_output=True, text=True, check=True)
    ts.append((time.perf_counter()-t)*1000)
inner=[json.loads(l)["micros"]/1000 for l in open(os.environ["SP1_LOG"])]
q=lambda v,p: sorted(v)[int(p*len(v))-1]
print(f"git credential fill end to end: p50 {statistics.median(ts):.1f} ms, p95 {q(ts,.95):.1f} ms, max {max(ts):.1f} ms (n={len(ts)})")
print(f"inside the helper (read stdin, find the repo, read its remotes): p50 {statistics.median(inner):.3f} ms, p95 {q(inner,.95):.3f} ms")
PY
