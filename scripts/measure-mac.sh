#!/bin/bash
# Sample a specific Nox build, never attach to an existing session.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Darwin ]]; then
    echo "Requires macOS with a graphical session." >&2
    exit 1
fi
if [[ $# -lt 1 || $# -gt 2 || ! -x "$1/Contents/MacOS/Nox" ]]; then
    echo "Usage: scripts/measure-mac.sh path/to/Nox.app [smoke|idle|baseline|active|endurance]" >&2
    exit 2
fi
mode="${2:-idle}"
opt=""
budget=idle
warmup=300
count=180
seconds=5
case "$mode" in
    smoke) warmup=3; count=3; seconds=1; budget="" ;;
    idle) ;;
    baseline) opt=--baseline; budget="" ;;
    active) budget=active ;;
    endurance) count=5760; budget="" ;;
    *) echo "Unsupported mode." >&2; exit 2 ;;
esac
if pgrep -x Nox >/dev/null; then
    echo "An existing Nox session would invalidate the sample." >&2
    exit 2
fi
bin="$1/Contents/MacOS/Nox"
codesign --verify --strict "$1"
mkdir -p target
result=$(mktemp -d "$PWD/target/pass-$mode.XXXXXXXX")
echo "Output $result"
xcrun clang -Wall -Wextra -Werror -O2 benchmarks/sample.c -o "$result/sample"
{
    sw_vers
    uname -m
    sysctl -n hw.model
    shasum -a 256 "$bin"
    printf 'mode=%s warmup=%s intervals=%s interval_seconds=%s\n' "$mode" "$warmup" "$count" "$seconds"
} > "$result/context.txt"
echo "Measuring the main process only. Excludes media helpers and WindowServer."
if [[ "$mode" == active ]]; then
    echo "Start the chosen activity now and keep the same setup through the run."
fi
"$bin" ${opt:+"$opt"} &
pid=$!
cleanup() {
    if kill -0 "$pid" 2>/dev/null; then
        kill -TERM "$pid" 2>/dev/null || true
    fi
    wait "$pid" 2>/dev/null || true
}
trap cleanup EXIT
trap 'exit 130' INT TERM
sleep "$warmup"
kill -0 "$pid"
"$result/sample" "$pid" "$count" "$seconds" > "$result/main.csv"
kill -0 "$pid"
analyze=(python3 benchmarks/analyze.py report "$result/main.csv" --intervals "$count")
if [[ -n "$budget" ]]; then analyze+=(--budget "$budget"); fi
rc=0
"${analyze[@]}" --json > "$result/report.json" || rc=$?
"${analyze[@]}" | tee "$result/report.txt" || rc=$?
exit "$rc"
