#!/usr/bin/env bash
set -euo pipefail

BIN="${1:-./src-tauri/target/release/universal-device-dashboard}"
DURATION="${2:-15}"

if [ ! -x "$BIN" ]; then
  echo "Release binary not found at $BIN"
  echo "Build it first with: npm run tauri -- build --no-bundle"
  exit 1
fi

"$BIN" &
ROOT_PID=$!
trap 'kill "$ROOT_PID" 2>/dev/null || true' EXIT

sleep 2
echo "Measuring process tree rooted at PID $ROOT_PID for ${DURATION}s..."
printf "%-8s %-10s %-10s %-8s\n" "TIME(s)" "RSS(MB)" "PSS(MB)" "CPU(%)"

for ((t=1; t<=DURATION; t++)); do
  if ! kill -0 "$ROOT_PID" 2>/dev/null; then
    echo "Process exited early"
    exit 1
  fi
  PIDS=$(pstree -p "$ROOT_PID" 2>/dev/null | grep -oE '\([0-9]+\)' | tr -d '()' | sort -u || echo "$ROOT_PID")
  RSS_KB=0
  PSS_KB=0
  CPU_SUM="0.0"
  for p in $PIDS; do
    if [ -r "/proc/$p/smaps_rollup" ]; then
      r=$(awk '/^Rss:/{print $2}' "/proc/$p/smaps_rollup" 2>/dev/null || echo 0)
      ps_kb=$(awk '/^Pss:/{print $2}' "/proc/$p/smaps_rollup" 2>/dev/null || echo 0)
      RSS_KB=$((RSS_KB + ${r:-0}))
      PSS_KB=$((PSS_KB + ${ps_kb:-0}))
    fi
    c=$(ps -p "$p" -o %cpu= 2>/dev/null | tr -d ' ' || echo 0)
    CPU_SUM=$(awk -v a="$CPU_SUM" -v b="${c:-0}" 'BEGIN{printf "%.2f", a+b}')
  done
  RSS_MB=$(awk -v k="$RSS_KB" 'BEGIN{printf "%.1f", k/1024}')
  PSS_MB=$(awk -v k="$PSS_KB" 'BEGIN{printf "%.1f", k/1024}')
  printf "%-8s %-10s %-10s %-8s\n" "$t" "$RSS_MB" "$PSS_MB" "$CPU_SUM"
  sleep 1
done
