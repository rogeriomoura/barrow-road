#!/bin/sh
# Sculpts the models in Blender, several at a time, into assets/models.
# Usage: art/build.sh [names...]      (all of them when none are named)
#   PREVIEW=DIR also renders each as DIR/NAME.png in Blender.
set -eu
cd "$(dirname "$0")"
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
[ $# -gt 0 ] || set -- $(sed -n 's/^    "\([a-z_]*\)": .*# model$/\1/p' build.py)
printf '%s\n' "$@" | xargs -P 5 -n 1 sh -c '
    blender -b --factory-startup --python-exit-code 1 -P build.py -- "$1" ${PREVIEW:+--preview "$PREVIEW"} >"$0/$1" 2>&1 || {
        grep -v "^Saved\|^Fra\|INFO" "$0/$1" | tail -20
        exit 255
    }
    grep "^MODEL\|not valid" "$0/$1"' "$logs"
