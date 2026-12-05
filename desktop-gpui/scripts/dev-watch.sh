#!/usr/bin/env bash
# Zero-dependency GPUI dev live-relaunch watcher.
# ponytail: polls mtime every 1s with python3; upgrade to watchexec if sub-second latency is needed.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MANIFEST="$ROOT/desktop-gpui/Cargo.toml"
BIN="$ROOT/desktop-gpui/target/debug/eigna-bots-desktop"
APP_PID=""

stop_app() { [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null && wait "$APP_PID" 2>/dev/null || true; APP_PID=""; }
trap 'stop_app' EXIT INT TERM

fingerprint() {
  python3 -c 'import hashlib,os,sys; h=hashlib.sha256(); [h.update(f"{p}:{os.stat(p).st_mtime_ns}\n".encode()) for p in sorted(os.path.join(r,f) for r,_,fs in os.walk(sys.argv[1]) for f in fs if f.endswith(".rs"))]; print(h.hexdigest())' "$ROOT/desktop-gpui/src"
}

rebuild_and_launch() {
  echo "[dev-watch] building..."
  if cargo build --manifest-path "$MANIFEST"; then
    stop_app
    "$BIN" "$@" &
    APP_PID=$!
    echo "[dev-watch] running pid=$APP_PID"
  fi
}

LAST="$(fingerprint)"
rebuild_and_launch "$@"
while sleep 1; do
  CUR="$(fingerprint)"
  [ "$CUR" != "$LAST" ] && LAST="$CUR" && rebuild_and_launch "$@"
done
