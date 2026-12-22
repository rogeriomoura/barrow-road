#!/bin/bash
# Builds the game and the server for the system this runs on, and packs each
# into target/package, ready to hand to someone without Rust.
# Usage: scripts/package.sh
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=target/package
rm -rf "$out"
mkdir -p "$out/game" "$out/server"
papers() {
    cp LICENSE docs/playing.md "$1/"
    cp crates/client/assets/fonts/OFL.txt "$1/Inter-font-license.txt"
}

case "$(uname -s)" in
Darwin)
    export MACOSX_DEPLOYMENT_TARGET=11.0
    arm=aarch64-apple-darwin
    intel=x86_64-apple-darwin
    cargo build --release --locked --target $arm --target $intel -p barrow-client -p barrow-road
    app="$out/game/Barrow Road.app/Contents"
    mkdir -p "$app/MacOS" "$app/Resources"
    lipo -create -output "$app/MacOS/barrow-road" target/{$arm,$intel}/release/client
    cat >"$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>barrow-road</string>
  <key>CFBundleIdentifier</key><string>io.github.rogeriomoura.barrow-road</string>
  <key>CFBundleName</key><string>Barrow Road</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.role-playing-games</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
    papers "$app/Resources"
    codesign --force --sign - "$out/game/Barrow Road.app"
    codesign --verify --strict "$out/game/Barrow Road.app"
    ditto -c -k --keepParent "$out/game/Barrow Road.app" "$out/barrow-road-mac.zip"
    lipo -create -output "$out/server/barrow-road" target/{$arm,$intel}/release/barrow-road
    codesign --force --sign - "$out/server/barrow-road"
    papers "$out/server"
    ditto -c -k "$out/server" "$out/barrow-road-server-mac.zip"
    ;;
Linux)
    cargo build --release --locked -p barrow-client -p barrow-road
    install -m 755 target/release/client "$out/game/barrow-road"
    install -m 755 target/release/barrow-road "$out/server/barrow-road-server"
    papers "$out/game"
    papers "$out/server"
    tar -C "$out/game" --transform 's,^\.,barrow-road,' -czf "$out/barrow-road-linux.tar.gz" .
    tar -C "$out/server" --transform 's,^\.,barrow-road-server,' -czf "$out/barrow-road-server-linux.tar.gz" .
    ;;
MINGW* | MSYS*)
    # The C runtime goes inside, so nobody has to install it first.
    export RUSTFLAGS="-C target-feature=+crt-static"
    cargo build --release --locked -p barrow-client -p barrow-road
    cp target/release/client.exe "$out/game/Barrow Road.exe"
    cp target/release/barrow-road.exe "$out/server/barrow-road-server.exe"
    papers "$out/game"
    papers "$out/server"
    (cd "$out/game" && 7z a -bso0 ../barrow-road-windows.zip .)
    (cd "$out/server" && 7z a -bso0 ../barrow-road-server-windows.zip .)
    ;;
*)
    echo "cannot package on $(uname -s)" >&2
    exit 1
    ;;
esac
rm -rf "$out/game" "$out/server"
ls -l "$out"
