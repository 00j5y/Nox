#!/usr/bin/env bash
# CI photos and a short film of the music views, with invented content.
# Usage: photo-music.sh <stage helper> <output directory>
set -euo pipefail
stage="$1"
out="$2"
mkdir -p "$out"
show() { # name of the picture, view, then options for this launch only
  local name="$1" view="$2"
  shift 2
  target/debug/nox --show="$view" "$@" &
  pid=$!
  sleep 3
  screencapture -x "$out/$name.png"
}
close() {
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
}
"$stage" wallpaper "$PWD/docs/assets/samples/desk.jpg"
"$stage" leave
sleep 2
show music music
"$stage" point 0 152
sleep 1
screencapture -x "$out/music-hover.png"
# Real clicks on the 1024 point wide runner screen: cover, lyrics, then close.
step=1
for spot in "-136 83" "468 36" "-468 36"; do
  # shellcheck disable=SC2086
  "$stage" click $spot
  sleep 1
  screencapture -x "$out/click-$step.png"
  step=$((step + 1))
done
close
"$stage" leave
show music-solid music -NoGlass YES
close
show player player -Verses NO
close
show lyrics player -Verses YES
close
show lock-player lock-player -LockPlayer YES
close
screencapture -v -V 21 "$out/tour.mov" &
film=$!
sleep 1.5
target/debug/nox --show=tour &
pid=$!
wait "$film" || true
close
