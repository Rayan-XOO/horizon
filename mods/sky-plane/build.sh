#!/bin/bash
# Builds sky_plane.hnmod: the prebuilt SDK mod for Android (arm64). Needs cargo-ndk and an Android NDK.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
export CARGO_TARGET_DIR=$HERE/target
(cd "$HERE" && cargo ndk -t arm64-v8a -P 26 build --release)
LIB=$CARGO_TARGET_DIR/aarch64-linux-android/release/libsky_plane.so
P=$CARGO_TARGET_DIR/pack
rm -rf "$P" && mkdir -p "$P/bin/aarch64-linux-android"
cp "$LIB" "$P/bin/aarch64-linux-android/libsky_plane.so"
HORIZON=$(git -C "$ROOT" rev-parse HEAD)
sed "s/\"HORIZON\"/\"$HORIZON\"/" "$HERE/horizon-native.json" > "$P/horizon-native.json"
rm -f "$CARGO_TARGET_DIR/sky_plane.hnmod"
python3 - "$P" "$CARGO_TARGET_DIR/sky_plane.hnmod" <<'PYZ'
import os, sys, zipfile
src, out = sys.argv[1], sys.argv[2]
names = sorted(os.path.relpath(os.path.join(d, f), src) for d, _, fs in os.walk(src) for f in fs)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for n in names:
        info = zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0))
        info.external_attr = 0o100644 << 16
        with open(os.path.join(src, n), "rb") as f:
            z.writestr(info, f.read())
PYZ
ls -l "$CARGO_TARGET_DIR/sky_plane.hnmod"
