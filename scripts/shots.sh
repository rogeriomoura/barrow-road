#!/bin/bash
# Renders a fixed set of reference shots, each against a fresh dev server.
# usage: scripts/shots.sh BINDIR OUTDIR [ADDR]
# BINDIR holds barrow-road and client (e.g. target/release). Run it more than
# once on the old build to learn which scenes move between runs.
set -u
BIN=$1
OUT=$2
ADDR=${3:-127.0.0.1:7181}
mkdir -p "$OUT" target/shot-saves
run() {
  local name=$1
  shift
  local saves
  saves=$(mktemp -d target/shot-saves/run.XXXX)
  BARROW_TIME=12:00 BARROW_DEV=1 BARROW_ADDR=$ADDR BARROW_SAVES=$saves "$BIN/barrow-road" >/dev/null 2>&1 &
  local pid=$!
  sleep 0.6
  "$BIN/client" "P$name" "$ADDR" --shot "$OUT/$name.png" --size 1200x800 --time 3.0 "$@" >/dev/null
  kill $pid
  wait $pid 2>/dev/null
  rm -rf "$saves"
}
run town --wait 1500
run quarry --say "::tp 92 32" --wait 1500
run grove --say "::tp 77 18" --wait 1500
run talk --talk 1 --wait 500
run talkholt --say "::tp 77 18" --talk 22 --wait 500
run choose --say "::tp 77 18" --talk 22 --choose 1 --wait 500
run inventory --say "::tp 85 60" --say "::give tin_ore 5" --say "::give iron_bar 3" --say "::give blade 1 2 1" --sheet inventory --wait 800
run equip --say "::tp 85 60" --say "::give blade 1 2 1" --say "::give mail 1 1 1" --use 1 --use 2 --sheet equipment --distance 8 --wait 800
run wolf --say "::tp 15 14" --distance 8 --wait 300
run forge --say "::tp 94 30" --distance 8 --yaw 2.5 --wait 300
run keep --say "::tp 32 10" --wait 1500
run barrow --say "::tp 55 41" --wait 1500
run valley --say "::tp 44 40" --distance 24 --pitch 1.1 --wait 1500
run town2x --size 2200x1520 --scale 2 --wait 1500
run retina --size 3024x1964 --scale 2 --say "::tp 85 60" --sheet inventory --wait 1500
