#!/bin/bash
# Times client frames on a fixed set of scenes, each against a fresh dev server.
# usage: scripts/bench.sh BINDIR OUTDIR [FRAMES] [ADDR]
# Prints min/median/p95 per phase for still frames (cached static layer) and
# moving frames (static layer rebuilt every frame), and writes each scene's
# shot to OUTDIR so you can see what was timed. RETINA=1 adds 3024x1964 at
# scale 2, where the scene is upscaled by a fractional factor (bilinear).
# BARROW_TIME=23:00 times them by night, with the light pass and lamps.
set -u
BIN=$1
OUT=$2
FRAMES=${3:-40}
ADDR=${4:-127.0.0.1:7186}
mkdir -p "$OUT" target/shot-saves
run() {
  local name=$1
  shift
  local saves
  saves=$(mktemp -d target/shot-saves/bench.XXXX)
  BARROW_TIME=${BARROW_TIME:-12:00} BARROW_DEV=1 BARROW_ADDR=$ADDR BARROW_SAVES=$saves "$BIN/barrow-road" >/dev/null 2>&1 &
  local pid=$!
  sleep 0.6
  for size in "1600x1000 1" "2200x1520 2" ${RETINA:+"3024x1964 2"}; do
    set -- $size "$@"
    local dims=$1 scale=$2
    shift 2
    echo "== $name $dims scale $scale"
    "$BIN/client" "B$name$scale" "$ADDR" --shot "$OUT/$name-$scale.png" --size "$dims" --scale "$scale" \
      --time 3.0 --bench "$FRAMES" "$@" | grep -v "^Connected\|^Joined"
  done
  kill $pid
  wait $pid 2>/dev/null
  rm -rf "$saves"
}
run town --wait 1500
run keep --say "::tp 32 10" --wait 1500
run quarry --say "::tp 92 32" --wait 1500
run barrow --say "::tp 55 41" --wait 1500
run valley --say "::tp 44 40" --distance 24 --pitch 1.1 --wait 1500
