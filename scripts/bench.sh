#!/bin/bash
# Times client frames on a fixed set of scenes, each against a fresh dev server.
# usage: scripts/bench.sh BINDIR OUTDIR [FRAMES] [PORT]
# Prints mean/median/p95 for a camera that holds still and one that turns, and
# writes each scene's shot to OUTDIR so you can see what was timed.
# BARROW_TIME=23:00 times them by night, with the lamps lit.
set -u
bin=$1
out=$2
frames=${3:-300}
port=${4:-7186}
mkdir -p "$out"
run() {
  local name=$1
  shift
  local saves
  saves=$(mktemp -d "$out/saves.XXXX")
  BARROW_TIME=${BARROW_TIME:-12:00} BARROW_DEV=1 BARROW_ADDR=127.0.0.1:$port BARROW_SAVES=$saves "$bin/barrow-road" >/dev/null 2>&1 &
  local server=$!
  sleep 0.6
  for size in "1600x1000 1" "3024x1964 2"; do
    local dims=${size% *} scale=${size#* }
    echo "== $name $dims scale $scale"
    "$bin/client" "B$name$scale" "127.0.0.1:$port" --shot "$out/$name-$scale.png" --size "$dims" \
      --scale "$scale" --wait 1000 --bench "$frames" "$@" 2>/dev/null
  done
  kill $server
  wait $server 2>/dev/null
  rm -rf "$saves"
}
run town
run keep --say "::tp 32 10"
run quarry --say "::tp 92 32"
run barrow --say "::tp 55 41"
run valley --say "::tp 44 40" --distance 24 --pitch 1.1
