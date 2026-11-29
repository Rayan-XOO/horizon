#!/usr/bin/env python3
"""Exercise a native profile in a real window or, with --headless, without a display.

Run against a release binary and that profile's prepared resources. The default
mode checks integrated play, inventory, LAN status and saving. --headless checks
the same fresh world join and its profile's save layout through the control socket,
with no window, GPU or listening port. --tnt measures a
4096-block chain explosion and records an hzperf capture. Artifacts stay in an
untracked temporary directory. This is a smoke/performance check, not a claim of
complete world-generation or visual parity with vanilla.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import tempfile
import threading
import time

from lab import game_env
import perf_bench
from perf_bench import Control, wait_loaded


class WindowControl(Control):
    def __call__(self, line, timeout=600):
        result = super().__call__(line, timeout)
        if line == "status" and result.get("screen") == "title":
            state = super().__call__("state", timeout=5)
            reason = (state.get("menu") or {}).get("disconnected")
            assert not reason, f"session disconnected: {reason}"
        return result


def status_version(port, protocol):
    def varint(value):
        result = bytearray()
        while value >= 128:
            result.append((value & 127) | 128)
            value >>= 7
        result.append(value)
        return bytes(result)

    def read_varint(stream):
        value = 0
        for index in range(5):
            byte = stream.recv(1)
            if not byte:
                raise EOFError("status socket closed")
            value |= (byte[0] & 127) << (7 * index)
            if byte[0] < 128:
                return value
        raise ValueError("invalid status VarInt")

    with socket.create_connection(("127.0.0.1", port), timeout=5) as stream:
        host = b"127.0.0.1"
        body = (varint(0) + varint(protocol) + varint(len(host)) + host
                + struct.pack(">H", port) + varint(1))
        stream.sendall(varint(len(body)) + body + b"\x01\x00")
        size = read_varint(stream)
        assert 0 < size <= 1024 * 1024, size
        assert read_varint(stream) == 0, "unexpected status packet"
        size = read_varint(stream)
        assert 0 < size <= 1024 * 1024, size
        payload = bytearray()
        while len(payload) < size:
            data = stream.recv(size - len(payload))
            if not data:
                raise EOFError("truncated status response")
            payload.extend(data)
        return json.loads(payload)["version"]


def screenshot(control, run, name):
    path = run / (name + ".png")
    control("screenshot " + str(path), timeout=12)
    assert path.stat().st_size > 0, path


def check_save_layout(world, profile):
    expected = 4671 if profile == "1.21.11" else 5023
    base = world if profile == "1.21.11" else world / "players"
    if profile == "1.21.11":
        assert not (world / "players").exists(), "1.21.11 refuses the legacy players directory"
    checked = []
    for folder in ("stats", "advancements"):
        for path in (base / folder).glob("*.json"):
            assert json.loads(path.read_text(encoding="utf-8"))["DataVersion"] == expected, path
            checked.append(str(path.relative_to(world)))
    assert checked, "no saved statistics or advancement files"
    return checked


def smoke(control, run, profile, port):
    control("command time set 6000", timeout=8)
    control("command weather clear", timeout=8)
    control("command give @s minecraft:diamond_pickaxe", timeout=8)
    control("wait 1", timeout=8)
    screenshot(control, run, "world")
    control("key f3 tap", timeout=8)
    screenshot(control, run, "f3")
    control("key f3 tap", timeout=8)
    control("key f5 tap", timeout=8)
    screenshot(control, run, "f5")
    control("key f5 tap", timeout=8)
    control("key f5 tap", timeout=8)
    control("key e tap", timeout=8)
    inventory = control("state", timeout=8)
    assert inventory["screen"] == "creative", inventory
    screenshot(control, run, "inventory")
    control("key esc tap", timeout=8)
    lan = control(f"lan open {port} commands", timeout=10)
    assert lan.get("ok") and lan.get("port") == port, lan
    version = status_version(port, 774 if profile == "1.21.11" else 777)
    assert version["protocol"] == (774 if profile == "1.21.11" else 777), version
    assert profile in version["name"], version
    control("command tp @s 4 136 4", timeout=8)
    control("wait 1", timeout=8)
    wait_loaded(control, lambda p: abs(p[0] - 4) < 4 and abs(p[2] - 4) < 4, 35)
    control("command setblock 2 132 2 minecraft:oak_log[axis=x]", timeout=8)
    control("command summon minecraft:tnt 2 140 2 {NoGravity:1b,fuse:32767}", timeout=8)
    control("wait 1", timeout=8)
    control("save", timeout=10)
    saved = check_save_layout(run / "game/saves/WindowCheck", profile)
    return {"inventory": inventory, "lan": lan, "status_version": version, "saved_records": saved}


def headless_smoke(control, run, profile):
    wait_loaded(control, lambda p: True, 90)
    state = control("state", timeout=8)
    status = control("status", timeout=8)
    assert state["screen"] == "playing", state["screen"]
    assert state["player"] is not None, "player never spawned"
    assert status["server"]["joined"], "client never joined the world"
    assert status["server"]["loaded"] and status["server"]["decode_errors"] == 0, status["server"]
    assert state["ticks"] > 0, state["ticks"]
    control("save", timeout=30)
    saved = check_save_layout(run / "game/saves/WindowCheck", profile)
    return {"state": state, "status": status, "saved_records": saved}


def tnt(control, run, side):
    control("command tp @s 4 130 -12 0 40", timeout=8)
    control("fly 4 130 -12 4 130 -12 0.1 40", timeout=10)
    control("command time set 6000", timeout=8)
    control("command weather clear", timeout=8)
    control("command fill -16 100 -16 16 115 16 minecraft:stone", timeout=10)
    control("command fill -16 116 -16 16 140 16 minecraft:air", timeout=10)
    wait_loaded(control, lambda p: True, 35)
    control("profile start --seconds 60 --threads all --wall --timeline --gpu=detail", timeout=10)
    control("profile mark tnt-baseline", timeout=8)
    baseline = control("bench 5 raw", timeout=15)
    control(f"command fill 0 116 0 {side-1} {115+side} {side-1} minecraft:tnt", timeout=10)
    control("wait 1", timeout=10)
    placed = control("block 4 116 4", timeout=8)
    assert "minecraft:tnt" in json.dumps(placed), placed
    control("profile mark tnt-ignition", timeout=8)
    control("command setblock 0 115 0 minecraft:redstone_block", timeout=8)
    control("wait 1", timeout=10)
    control("profile mark tnt-stress", timeout=8)
    stress = control("bench 15 raw", timeout=40)
    # Keep the measurements even if saving the capture or checking the scene fails.
    result = {"count": side ** 3, "baseline": baseline, "stress": stress}
    measurements = run / "tnt.json"
    measurements.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    result["capture"] = control("profile stop", timeout=30)
    measurements.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    cleared = control("block 4 116 4", timeout=8)
    assert "minecraft:air" in json.dumps(cleared), "TNT did not explode: " + str(cleared)
    screenshot(control, run, "after-explosion")
    assert stress["frame_ms"], "no frames measured"
    assert max(stress["frame_ms"]) < 250, f"TNT stalled a frame: {max(stress['frame_ms']):.1f} ms"
    assert max(stress.get("gpu_ms") or [0]) < 250, "TNT stalled the GPU"
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--resources", required=True, type=Path)
    parser.add_argument("--profile", choices=("1.21.11", "26.3"), default="1.21.11")
    parser.add_argument("--port", type=int, default=25569)
    parser.add_argument("--headless", action="store_true", help="no display, window, GPU or listening port")
    parser.add_argument("--source-world", type=Path)
    parser.add_argument("--expect-block", nargs=4, metavar=("X", "Y", "Z", "STATE"))
    parser.add_argument("--tnt", action="store_true")
    parser.add_argument("--side", type=int, choices=range(5, 17), default=16)
    args = parser.parse_args()
    binary, resources = args.binary.resolve(), args.resources.resolve()
    assert binary.is_file() and resources.is_dir(), "missing binary or prepared resources"
    root = Path(__file__).resolve().parents[1]
    (root / ".local").mkdir(exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="native-window-" + args.profile + "-", dir=root / ".local"))
    game = run / "game"
    game.mkdir()
    if args.source_world:
        shutil.copytree(args.source_world.resolve(), game / "saves" / "WindowCheck")
    folders = {}
    for key in ("HORIZON_HOME", "HORIZON_LAUNCHER_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME",
                "HORIZON_LAUNCHER_TRASH", "HORIZON_LAUNCHER_CLIPBOARD", "HORIZON_LAUNCHER_DESKTOP"):
        folder = run / key.lower()
        folder.mkdir()
        folders[key] = str(folder)
    env = game_env(**folders, HORIZON_WORKER_THREADS="2", HORIZON_SAVE_THREADS="1")
    env.pop("HORIZON_GAME_VERSION", None)
    if args.profile == "1.21.11":
        env["HORIZON_GAME_VERSION"] = args.profile
    (game / "options.txt").write_text(
        'renderDistance:2\nsimulationDistance:2\nenableVsync:false\nmaxFps:120\n'
        'tutorialStep:none\nparticles:0\npauseOnLostFocus:false\ninactivityFpsLimit:"minimized"\n',
        encoding="utf-8")
    address = run / "control.json"
    perf_bench.TRACE = str(run / "loading.jsonl")
    control = WindowControl(address)
    with (run / "client.log").open("w", encoding="utf-8") as log:
        process = subprocess.Popen(
            [str(binary), "--resources", str(resources), "--game-dir", str(game), "--world", "WindowCheck",
             "--seed", "1", "--creative", "--no-pause", "--width", "960", "--height", "540",
             "--control-socket", str(address), *(["--headless"] if args.headless else []),
             *(["--test-terrain"] if args.tnt else [])],
            cwd=game, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
            creationflags=subprocess.NORMAL_PRIORITY_CLASS if os.name == "nt" else 0)

        def kill():
            if process.poll() is None:
                if os.name == "nt":
                    subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True)
                else:
                    process.kill()

        deadline = threading.Timer(175, kill)
        deadline.start()
        print(json.dumps({"pid": process.pid, "run": str(run)}), flush=True)
        try:
            end = time.monotonic() + 100
            while not address.exists():
                if process.poll() is not None:
                    raise RuntimeError(f"client exited {process.returncode}; inspect {run / 'client.log'}")
                if time.monotonic() > end:
                    raise TimeoutError("client startup")
                time.sleep(.1)
            if args.headless:
                result = headless_smoke(control, run, args.profile)
                state = result["state"]
            else:
                wait_loaded(control, lambda p: True, 90)
                state = control("state", timeout=8)
                assert state["screen"] == "playing", state
                result = tnt(control, run, args.side) if args.tnt else smoke(control, run, args.profile, args.port)
            if args.expect_block:
                x, y, z, expected = args.expect_block
                observed = control(f"block {int(x)} {int(y)} {int(z)}", timeout=8)
                assert expected in json.dumps(observed), observed
                result["expected_block"] = observed
            messages = (run / "horizon_home/logs/latest.log").read_text(encoding="utf-8", errors="replace")
            assert "skipped undecodable packet" not in messages, "native play decoding failed; inspect latest.log"
            result.update(profile=args.profile, state=state, binary=str(binary))
            (run / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
            mode = "headless" if args.headless else "tnt" if args.tnt else "smoke"
            print(json.dumps({"result": str(run / "result.json"), "profile": args.profile,
                              "mode": mode}), flush=True)
        except Exception as error:
            failure = {"error": str(error), "profile": args.profile, "binary": str(binary)}
            if process.poll() is None and address.exists():
                for query in ("state", "status"):
                    try:
                        failure[query] = Control.__call__(control, query, timeout=5)
                    except (OSError, ValueError, RuntimeError) as query_error:
                        failure[query] = str(query_error)
                if not args.headless:
                    try:
                        screenshot(control, run, "failure")
                    except (OSError, ValueError, RuntimeError):
                        pass
            (run / "failure.json").write_text(json.dumps(failure, indent=2) + "\n", encoding="utf-8")
            raise
        finally:
            if process.poll() is None:
                try:
                    control("quit", timeout=10)
                    process.wait(timeout=15)
                except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired):
                    kill()
            deadline.cancel()


if __name__ == "__main__":
    main()
