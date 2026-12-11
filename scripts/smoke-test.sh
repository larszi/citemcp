#!/usr/bin/env bash
# Usage: smoke.sh URL  -> initialize, wait for indexing, search for "damages" in sample.pdf
set -euo pipefail
URL=$1; H=(-H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream')
init=$(curl -fsS -D - -X POST "$URL" "${H[@]}" -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}')
grep -q '"serverInfo"' <<<"$init" || { echo "initialize failed: $init"; exit 1; }
SID=$(grep -i '^mcp-session-id:' <<<"$init" | cut -d' ' -f2 | tr -d '\r')
curl -fsS -X POST "$URL" "${H[@]}" -H "mcp-session-id: $SID" -d '{"jsonrpc":"2.0","method":"notifications/initialized"}' >/dev/null
call() { curl -fsS -X POST "$URL" "${H[@]}" -H "mcp-session-id: $SID" -d "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":$2}}"; }
for _ in $(seq 60); do s=$(call index_status '{}'); grep -q '\\"running\\":false' <<<"$s" && break; sleep 1; done
grep -q '\\"failed\\":0' <<<"$s" || { echo "indexing failed: $s"; exit 1; }
r=$(call search '{"queries":["damages"]}')
grep -q 'sample.pdf' <<<"$r" || { echo "no PDF hit: $r"; exit 1; }
echo "smoke ok"
