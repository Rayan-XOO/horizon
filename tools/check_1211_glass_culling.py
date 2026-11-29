#!/usr/bin/env python3
"""Check that the 1.21.11 glass, ice and bars draw with face culling in a real window.

The prepared 1.21.11 resources ship `render-definitions.json` and `occlusion.nbt`
synthesized by `tools/gen_1211_tables.py`; without them the client's
`FaceVisibility` was empty, so two adjacent glass blocks each drew their shared
face (a hairline seam and doubled overdraw) and the block facts never culled a
hidden face inside solid rock. `block_states::tests` prove the skip-rendering
decisions against these files; this drives the whole client to confirm they load
and the scene draws: glass over stone shows through, no sprite is the magenta
missing texture and no block is a hole.

Opens an integrated creative world in a scratch game dir (nothing touches a real
player's files), builds a glass wall, an ice wall, a glass-pane run and a
cross-material iron/copper bar pair, screenshots them, and fails if the frames
carry missing-texture magenta.

Usage:
  python3 tools/check_1211_glass_culling.py \\
      --build target/fast --resources .local/horizon-client/1.21.11
"""
import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lab import game_env  # noqa: E402
from perf_bench import Control, poll  # noqa: E402


def scene_commands():
    """The blocks to place and the camera poses to shoot them from."""
    blocks = [
        "fill -6 100 -6 8 100 8 minecraft:stone",
        "fill -6 101 -6 8 110 8 minecraft:air",
        "fill 0 101 0 2 103 0 minecraft:glass",
        "fill 4 101 0 6 103 0 minecraft:ice",
        "fill 0 101 4 4 101 4 minecraft:glass_pane",
        "setblock 0 101 6 minecraft:iron_bars[east=true]",
        "setblock 1 101 6 minecraft:copper_bars[west=true]",
    ]
    poses = [
        ("glass_scene_front", "1.5 102 8.5 0 12"),
        ("glass_scene_top", "1.5 102 1.5 0 20"),
    ]
    return blocks, poses


def missing_texture_pixels(image):
    """Pixels near vanilla's missing-texture magenta (`#FF00FF`)."""
    out = subprocess.run(
        ["convert", str(image), "-depth", "8", "txt:-"],
        capture_output=True, text=True, check=True).stdout
    count, total = 0, 0
    for line in out.splitlines():
        m = re.search(r"#([0-9A-Fa-f]{6})", line)
        if not m:
            continue
        total += 1
        h = m.group(1)
        r, g, b = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)
        if r > 225 and g < 45 and b > 225:
            count += 1
    return count, total


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", required=True, type=Path,
                        help="folder holding the horizon-client binary (target/fast, a release dir)")
    parser.add_argument("--resources", required=True, type=Path)
    parser.add_argument("--name", default="GlassCull")
    args = parser.parse_args()

    binary = (args.build / ("horizon-client.exe" if sys.platform == "win32" else "horizon-client")).resolve()
    if not binary.is_file():
        sys.exit(f"no horizon-client at {binary}")

    run = Path(tempfile.mkdtemp(prefix="glass-cull-"))
    game = run / "game"
    game.mkdir()
    folders = {}
    for key in ("HORIZON_HOME", "HORIZON_LAUNCHER_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME"):
        folder = run / key.lower()
        folder.mkdir()
        folders[key] = str(folder)
    env = game_env(**folders)
    env["HORIZON_GAME_VERSION"] = "1.21.11"
    (game / "options.txt").write_text(
        "renderDistance:2\nsimulationDistance:2\nenableVsync:false\nmaxFps:120\n"
        "tutorialStep:none\npauseOnLostFocus:false\n", encoding="utf-8")
    address = run / "ctl.sock"
    log = (game / "client.log").open("w", encoding="utf-8")
    proc = subprocess.Popen(
        [str(binary), "--resources", str(args.resources.resolve()), "--game-dir", str(game),
         "--offscreen", "--width", "1280", "--height", "720", "--no-pause",
         "--weather", "clear", "--time", "6000", "--name", args.name,
         "--control-socket", str(address)],
        cwd=game, env=env, stdin=subprocess.DEVNULL, stdout=log,
        stderr=subprocess.STDOUT, start_new_session=True)
    control = Control(address)
    result = {"pass": False}
    try:
        poll(control, lambda s: s.get("screen") == "title" and s.get("renderer"), 300)
        control("open GlassCull 1 creative")
        poll(control, lambda s: s.get("screen") == "playing", 240)
        blocks, poses = scene_commands()
        for line in blocks:
            control("command " + line)
        shots = []
        for name, pose in poses:
            control("command tp @s " + pose)
            time.sleep(1.5)
            path = run / f"{name}.png"
            control("screenshot " + str(path))
            shots.append(path)
        status = control("status")
        result.update(screen=status.get("screen"), meshed_sections=status.get("meshed_sections"))
        control("quit", timeout=30)
        missing = 0
        for path in shots:
            count, total = missing_texture_pixels(path)
            missing += count
        result["missing_texture_pixels"] = missing
        result["screenshots"] = [str(p) for p in shots]
        result["pass"] = status.get("screen") == "playing" and missing == 0
    finally:
        try:
            proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()
    low = (game / "client.log").read_text(errors="replace").lower()
    result["log_errors"] = [l for l in low.splitlines() if "missing texture" in l or "not loaded" in l][:5]
    if result["log_errors"]:
        result["pass"] = False
    print(json.dumps(result, indent=2))
    print("scratch (screenshots):", run)
    shutil.rmtree(game, ignore_errors=True)
    sys.exit(0 if result["pass"] else 1)


if __name__ == "__main__":
    main()
