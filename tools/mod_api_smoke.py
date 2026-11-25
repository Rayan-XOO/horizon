#!/usr/bin/env python3
"""Host-only smoke for prebuilt mods: build two libraries and drive them through the ABI.

    python3 tools/mod_api_smoke.py

Builds the MIT hello and first-person demo mods for this machine (no phone, no
Android NDK), then runs the two loading tests with the built libraries. The old
ABI 4 mod must keep answering log/HUD/key/command and the wire v1 mod must keep
answering init/command/frame and publish hand and item poses. The demo's host
library is also packed into a .hnmod to check the bundle layout; it is not an
Android build and must not be installed on a phone. It needs only cargo and the
toolchain already used by the repository.
"""

import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / ".local" / "mod-api-smoke"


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
        env={**os.environ, "HORIZON_SDK_TEST_LIB": str(demo)},
    )
    packer = ROOT / "target" / "debug" / "cargo-horizon-mod"
    if not packer.is_file():
        run(["cargo", "build", "--offline", "-p", "cargo-horizon-mod"])
    demo_dir = ROOT / "mods" / "first-person-demo"
    bundle = demo_dir / "target" / "horizon-mod" / "first_person_demo.hnmod"
    subprocess.run(
        [str(packer), "android", "--lib", str(demo)], cwd=demo_dir, check=True
    )
    subprocess.run([str(packer), "check", str(bundle)], cwd=demo_dir, check=True)
    print("mod ABI 4 and SDK wire v1 load and pose the view model on the host")


if __name__ == "__main__":
    try:
        main()
    except (subprocess.CalledProcessError, RuntimeError) as error:
        print(f"mod api smoke failed: {error}", file=sys.stderr)
        sys.exit(1)
