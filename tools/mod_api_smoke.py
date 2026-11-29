#!/usr/bin/env python3
"""Host-only smoke for prebuilt mods: build two libraries and drive them through the ABI.

    python3 tools/mod_api_smoke.py

Builds the MIT hello and first-person demo mods for this machine (no phone, no
Android NDK), then checks the ABI 4 layout (struct sizes, offsets and the ABI
number) and runs the two loading tests with the built libraries. The native mod
must answer log/HUD/key/command and the SDK mod must answer
init/command/frame and publish hand and item poses; the demo's wire version is
checked against the one this SDK speaks. The SDK's wire v1 cases are run too,
so a release gate still covers mods written for the old wire. The demo's own
host tests then check that its swing, inspect and offhand hooks actually move
the bones, not just that the library answers. The demo's host library is also
packed into a .hnmod to check the bundle layout; it is not an Android build and
must not be installed on a phone. It needs only cargo and the toolchain already
used by the repository.
"""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / ".local" / "mod-api-smoke"

# The wire version the current SDK speaks (`wire::VERSION`). A built demo that
# reports another version would not be speaking the protocol the game expects.
SDK_WIRE_VERSION = "2"


def run(command, env=None):
    print("+ " + " ".join(str(part) for part in command), flush=True)
    return subprocess.run(command, cwd=ROOT, env=env, check=True)


def build(name, manifest):
    target = OUT / name
    run(
        [
            "cargo",
            "build",
            "--offline",
            "--manifest-path",
            str(ROOT / manifest),
            "--target-dir",
            str(target),
        ]
    )
    lib = target / "debug"
    for candidate in ("lib" + name.replace("-", "_") + suffix for suffix in (".so", ".dylib", ".dll")):
        path = lib / candidate
        if path.is_file():
            return path
    raise RuntimeError(f"no library built for {name} in {lib}")


def pack_demo(library):
    details = subprocess.check_output(["rustc", "-vV"], cwd=ROOT, text=True)
    target = next(line[6:] for line in details.splitlines() if line.startswith("host: "))
    manifest_path = ROOT / "mods" / "first-person-demo" / "horizon-native.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    inner = f"bin/{target}/{library.name}"
    manifest["binaries"] = {target: inner}
    bundle = OUT / f"{manifest['id']}.hnmod"
    with zipfile.ZipFile(bundle, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("horizon-native.json", json.dumps(manifest, indent=2))
        archive.write(library, inner)
    return bundle


def main():
    if shutil.which("cargo") is None:
        raise RuntimeError("cargo is not on PATH")
    OUT.mkdir(parents=True, exist_ok=True)
    hello = build("hello-android", "mods/hello-android/Cargo.toml")
    demo = build("first-person-demo", "mods/first-person-demo/Cargo.toml")

    run(
        [
            "cargo",
            "test",
            "--offline",
            "-p",
            "horizon-native-abi",
            "--features",
            "host",
            "--test",
            "abi4_layout",
        ]
    )
    run(
        [
            "cargo",
            "test",
            "--offline",
            "-p",
            "horizon-native-abi",
            "--features",
            "host",
            "--test",
            "load",
        ],
        env={**os.environ, "HORIZON_ABI_TEST_LIB": str(hello)},
    )
    run(
        [
            "cargo",
            "test",
            "--offline",
            "-p",
            "horizon-mod-sdk",
            "--features",
            "host",
            "--test",
            "sdk_load",
        ],
        env={
            **os.environ,
            "HORIZON_SDK_TEST_LIB": str(demo),
            "HORIZON_SDK_TEST_VERSION": SDK_WIRE_VERSION,
        },
    )
    run(
        [
            "cargo",
            "test",
            "--offline",
            "-p",
            "horizon-mod-sdk",
            "--features",
            "host",
            "--test",
            "wire_v1_tests",
        ]
    )
    run(
        [
            "cargo",
            "test",
            "--offline",
            "--manifest-path",
            str(ROOT / "mods" / "first-person-demo" / "Cargo.toml"),
            "--target-dir",
            str(OUT / "first-person-demo"),
            "--test",
            "pose",
        ]
    )
    bundle = pack_demo(demo)
    run(["cargo", "run", "--offline", "-p", "cargo-horizon-mod", "--", "check", str(bundle)])
    print("ABI 4 layout, wire v1 and the SDK wire version pass; both mods load and the demo's host tests move the hand and item bones")


if __name__ == "__main__":
    try:
        main()
    except (subprocess.CalledProcessError, RuntimeError) as error:
        print(f"mod api smoke failed: {error}", file=sys.stderr)
        sys.exit(1)
