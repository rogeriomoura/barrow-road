#!/bin/bash
# Unpacks what scripts/package.sh made and plays it: the packed game joins the
# packed server and takes a picture. The models in the source tree are out of
# the way meanwhile, so the game has only those it was packed with.
# Usage: scripts/try_package.sh   (the picture is target/try/start.png)
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
try=$root/target/try
models=$root/crates/client/assets/models
port=7199
rm -rf "$try"
mkdir -p "$try/server"
cd "$try"
case "$(uname -s)" in
Darwin)
    ditto -x -k ../package/barrow-road-mac.zip .
    ditto -x -k ../package/barrow-road-server-mac.zip server
    game="Barrow Road.app/Contents/MacOS/barrow-road"
    server=server/barrow-road
    ;;
Linux)
    tar -xzf ../package/barrow-road-linux.tar.gz
    tar -xzf ../package/barrow-road-server-linux.tar.gz
    game=barrow-road/barrow-road
    server=barrow-road-server/barrow-road-server
    ldd "$game"
    ;;
*)
    7z x -bso0 ../package/barrow-road-windows.zip
    7z x -bso0 -oserver ../package/barrow-road-server-windows.zip
    game="Barrow Road.exe"
    server=server/barrow-road-server.exe
    ;;
esac
BARROW_TIME=12:00 BARROW_ADDR=127.0.0.1:$port BARROW_SAVES=$try/saves "./$server" &
running=$!
put_back() {
    [ ! -d "$models.away" ] || mv "$models.away" "$models"
    kill $running 2>/dev/null || true
}
trap put_back EXIT
mv "$models" "$models.away"
sleep 2
"./$game" Ada 127.0.0.1:$port --size 960x600 --shot start.png
for _ in $(seq 120); do
    [ -s start.png ] && break
    sleep 1
done
test -s start.png
