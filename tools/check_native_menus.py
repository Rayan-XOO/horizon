#!/usr/bin/env python3
"""Check the remaining 774 station and container screens in a native client."""
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import uuid

ROOT = Path.cwd()
sys.path.insert(0, str(ROOT / "tools"))
from lab import game_env
from perf_bench import Control

PORT = 25567
BINARY = ROOT / "target/fast/horizon-client"
RESOURCES = Path("/home/rayan/Рабочий стол/1.21.11/.local/horizon-client/1.21.11")
JAR = Path("/home/rayan/Рабочий стол/1.21.11/versions/1.21.11/server-1.21.11.jar")
CP_FILE = Path("/home/rayan/Рабочий стол/1.21.11/.local/vanilla-1.21.11/cp-main.txt")
PLAYER = "NetMenus"

CASES = [
    ("beacon", "minecraft:beacon"),
    ("anvil", "minecraft:anvil[facing=north]"),
    ("enchanting", "minecraft:enchanting_table"),
    ("loom", "minecraft:loom[facing=north]"),
    ("stonecutter", "minecraft:stonecutter[facing=north]"),
    ("grindstone", "minecraft:grindstone[face=floor,facing=north]"),
    ("cartography", "minecraft:cartography_table"),
    ("smithing", "minecraft:smithing_table"),
    ("brewing", "minecraft:brewing_stand"),
    ("hopper", "minecraft:hopper[facing=north]"),
    ("dispenser", "minecraft:dispenser[facing=north]"),
    ("dropper", "minecraft:dropper[facing=north]"),
    ("shulker", "minecraft:shulker_box"),
]


def server_classpath():
    marker = ".local\\vanilla-1.21.11\\"
    entries = []
    for item in CP_FILE.read_text(encoding="utf-8").strip().split(";"):
        item = item.strip()
        if not item:
            continue
        if marker in item:
            entries.append(str(CP_FILE.parent / item.split(marker, 1)[1].replace("\\", "/")))
        else:
            entries.append(item.replace("\\", "/"))
    assert all(Path(e).exists() for e in entries), "missing cp entries"
    return ":".join(entries + [str(JAR)])


def stop(proc):
    if proc is not None and proc.poll() is None:
        try:
            os.killpg(proc.pid, signal.SIGTERM)
            proc.wait(timeout=15)
        except (OSError, subprocess.TimeoutExpired):
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except OSError:
                pass


def close_screen(control, label, result):
    for _ in range(5):
        time.sleep(0.4)
        try:
            current = control("screen", timeout=8).get("screen")
        except (OSError, ValueError, RuntimeError):
            continue
        if current == "playing":
            return
        try:
            if current == "paused":
                control("resume", timeout=8)
            else:
                control("close", timeout=8)
                control("key esc tap", timeout=8)
        except (OSError, ValueError, RuntimeError):
            pass
    result["cases"][label]["close_error"] = current


def main():
    run = Path(tempfile.mkdtemp(prefix="native-menus-", dir=ROOT / ".local"))
    server = run / "server"
    server.mkdir()
    (server / "eula.txt").write_text("eula=true\n", encoding="utf-8")
    (server / "server.properties").write_text(
        f"server-port={PORT}\nmax-players=2\nonline-mode=false\nspawn-protection=0\n"
        "view-distance=4\nsimulation-distance=4\nlevel-name=world\n"
        "gamemode=creative\nallow-flight=true\nenable-commands=true\n", encoding="utf-8")
    digest = bytearray(hashlib.md5(("OfflinePlayer:" + PLAYER).encode()).digest())
    digest[6] = (digest[6] & 0x0F) | 0x30
    digest[8] = (digest[8] & 0x3F) | 0x80
    (server / "ops.json").write_text(json.dumps([{
        "uuid": str(uuid.UUID(bytes=bytes(digest))), "name": PLAYER,
        "level": 4, "bypassesPlayerLimit": False,
    }]), encoding="utf-8")
    server_proc = client_proc = None
    result = {"run": str(run), "cases": {}}
    try:
        server_log = (server / "server.log").open("w", encoding="utf-8")
        server_proc = subprocess.Popen(
            ["java", "-Xmx1G", "-cp", server_classpath(), "net.minecraft.server.Main", "--nogui"],
            cwd=server, stdin=subprocess.DEVNULL, stdout=server_log, stderr=subprocess.STDOUT,
            start_new_session=True)
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            log = server / "logs/latest.log"
            if log.exists() and "Done (" in log.read_text(errors="replace"):
                break
            time.sleep(0.5)
        else:
            raise TimeoutError("server startup")

        game = run / "game"
        game.mkdir()
        folders = {}
        for key in ("HORIZON_HOME", "HORIZON_LAUNCHER_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME",
                    "HORIZON_LAUNCHER_TRASH", "HORIZON_LAUNCHER_CLIPBOARD", "HORIZON_LAUNCHER_DESKTOP"):
            folder = run / key.lower()
            folder.mkdir()
            folders[key] = str(folder)
        env = game_env(**folders, HORIZON_WORKER_THREADS="2", HORIZON_SAVE_THREADS="1")
        env["HORIZON_GAME_VERSION"] = "1.21.11"
        env["HORIZON_NO_AUDIO"] = "1"
        (game / "options.txt").write_text(
            "renderDistance:2\nsimulationDistance:2\nenableVsync:false\nmaxFps:120\n"
            "tutorialStep:none\nparticles:0\npauseOnLostFocus:false\n", encoding="utf-8")
        address = run / "ctl.sock"
        client_log = (game / "client.log").open("w", encoding="utf-8")
        client_proc = subprocess.Popen(
            [str(BINARY), "--resources", str(RESOURCES), "--game-dir", str(game),
             "--server", f"127.0.0.1:{PORT}", "--name", PLAYER,
             "--width", "960", "--height", "540", "--no-pause", "--test-terrain",
             "--control-socket", str(address)],
            cwd=game, env=env, stdin=subprocess.DEVNULL, stdout=client_log,
            stderr=subprocess.STDOUT, start_new_session=True)
        control = Control(address)
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            if client_proc.poll() is not None:
                raise RuntimeError(f"client exited {client_proc.returncode}")
            if address.exists():
                try:
                    if control("state", timeout=6).get("screen") == "playing":
                        break
                except (OSError, ValueError, RuntimeError):
                    pass
            time.sleep(0.5)
        else:
            raise TimeoutError("client startup")

        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            status = control("status", timeout=8)
            if status.get("player") and status["player"].get("position"):
                break
            time.sleep(0.5)
        else:
            raise TimeoutError("player position")
        position = status["player"]["position"]
        x, y, z = (int(value) for value in position)
        result["origin"] = [x, y, z]
        control("command gamemode creative", timeout=10)
        for label, block in CASES:
            entry = {"block": block}
            try:
                for offset in (1, 2, 3):
                    control(f"command setblock {x} {y} {z + offset} minecraft:air", timeout=10)
                    control(f"command setblock {x} {y + 1} {z + offset} minecraft:air", timeout=10)
                control(f"command setblock {x} {y} {z + 2} {block}", timeout=10)
                time.sleep(1.5)
                last_error = None
                for face in ("north", "up", "south", "east", "west", "down"):
                    try:
                        control(f"interact {x} {y} {z + 2} {face}", timeout=10)
                        last_error = None
                        break
                    except RuntimeError as error:
                        if "no face of block" not in str(error):
                            raise
                        last_error = error
                if last_error is not None:
                    raise last_error
                time.sleep(1.5)
                entry["screen"] = control("screen", timeout=8)
                entry["menu"] = control("menu", timeout=8)
                slots = entry["screen"].get("slots") or []
                entry["slot_count"] = len(slots) if isinstance(slots, list) else slots
                entry["pass"] = entry["screen"].get("screen") in ("inventory", "container", "station") and entry["slot_count"] > 30
                if not entry["pass"]:
                    control(f"screenshot {run / (label + '.png')}", timeout=12)
            except Exception as error:
                entry["error"] = str(error)
                entry["pass"] = False
            result["cases"][label] = entry
            print(json.dumps({label: entry.get("pass")}), flush=True)
            close_screen(control, label, result)

        result["status"] = control("status", timeout=8)
        result["pass"] = (all(case.get("pass") for case in result["cases"].values())
                          and result["status"]["server"]["joined"] is True
                          and result["status"]["server"]["decode_errors"] == 0)
        (run / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(json.dumps({"pass": result["pass"], "run": str(run)}), flush=True)
        return 0 if result["pass"] else 1
    finally:
        stop(client_proc)
        stop(server_proc)
        print("RUN", run, flush=True)


if __name__ == "__main__":
    sys.exit(main())
