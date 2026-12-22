#!/usr/bin/env bash
# cargo for the Android build (build_apk.sh runs cargo-ndk with CARGO set to this): the same build,
# with the standard library rebuilt for a target that keeps `thread_local!` in real thread-local
# storage. Rust's Android targets keep each one in a pthread key, and bionic has only 128 of them:
# the game with its mod host and loaded mods passes that ("fatal runtime error: out of TLS keys").
# Emulated TLS (the Android targets' model) works on every Android version and takes a single key.
set -euo pipefail
real="${HORIZON_REAL_CARGO:-$(command -v cargo)}"
args=()
spec_dir="${CARGO_TARGET_DIR:-$PWD/target}/android-target-specs"
for arg in "$@"; do
  case "$arg" in
    aarch64-linux-android|armv7-linux-androideabi|x86_64-linux-android|i686-linux-android)
      mkdir -p "$spec_dir"
      spec="$spec_dir/$arg.json"
      # The toolchain's own spec for the triple, with only thread-local storage switched on.
      RUSTC_BOOTSTRAP=1 rustc -Z unstable-options --print target-spec-json --target "$arg" |
        python3 -c 'import json,sys; s=json.load(sys.stdin); s.pop("is-builtin",None); s["has-thread-local"]=True; print(json.dumps(s,indent=2))' >"$spec.new"
      cmp -s "$spec.new" "$spec" 2>/dev/null && rm "$spec.new" || mv "$spec.new" "$spec"
      args+=("$spec")
      ;;
    *) args+=("$arg") ;;
  esac
done
if [ "${1:-}" = build ] || [ "${1:-}" = rustc ]; then
  args+=(-Z build-std=std,panic_abort,panic_unwind -Z json-target-spec)
fi
export RUSTC_BOOTSTRAP=1
exec "$real" "${args[@]}"
