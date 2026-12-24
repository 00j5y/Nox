#!/usr/bin/env bash
# CI photos, one film and memory samples of the setup guide, with real clicks.
# Usage: photo-guide.sh <stage helper> <output directory> <defaults domain> <command...>
set -euo pipefail
stage="$1"
out="$2"
domain="$3"
shift 3
mkdir -p "$out"
probe="$(mktemp -d)/sample"
xcrun clang -O2 benchmarks/sample.c -o "$probe"
shot() { screencapture -x "$out/$1.png"; }
weigh() { "$probe" "$pid" "$2" 1 > "$out/$1.csv"; }
"$stage" wallpaper "$PWD/docs/assets/wallpaper.jpg"
"$stage" leave
sleep 2
screencapture -v -V 45 "$out/guide.mov" & film=$!
sleep 2
"$@" & pid=$!
for i in 1 2 3 4 5; do shot "0-launch-$i"; done
sleep 2
shot 0-welcome
weigh 0-welcome 5
# Positions on the 1024 by 768 screen of the runner, from the top centre.
"$stage" click 0 600
sleep 2
shot 1-listen
"$stage" point 120 476
sleep 1
shot 1-hover
"$stage" click 406 626
sleep 2
"$stage" click 240 476 # Other apps
sleep 1
shot 2-watch
weigh 2-watch 5
"$stage" click 406 626
sleep 2
shot 3-alerts
"$stage" click 406 626
sleep 2
"$stage" click -120 476 # No delay
sleep 1
shot 4-behave
"$stage" click 406 626
sleep 0.4
shot 5-rings
sleep 2
shot 5-ready
echo "before the last click:"
defaults read "$domain" 2>/dev/null || echo "nothing written"
"$stage" click 0 623
for i in 1 2 3 4; do shot "6-close-$i"; done
"$stage" leave
wait "$film" || true
shot 7-desk
echo "after the last click:"
defaults read "$domain"
sleep 8
weigh 7-after 10
heap "$pid" 2>/dev/null | grep -E "Physical footprint|nodes|CAGradientLayer|Sky" | head -20 || true
kill "$pid"
wait "$pid" 2>/dev/null || true
defaults delete "$domain" LocalEvents
defaults delete "$domain" Instant 2>/dev/null || true
