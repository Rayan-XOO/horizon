#!/usr/bin/env python3
"""Place a crafting recipe from the recipe book in a native 1.21.11 window.

A vanilla 1.21.11 server puts a crafting table in front of the native 774
client. The client opens it, opens the recipe book and clicks a plank recipe
(a 2x2 or 3x3 of planks); the server's PlaceRecipe answer must fill the 3x3
grid with the planks and the result slot with that recipe's product. Needs a
display and prepared resources.
"""
import json
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path.cwd()
sys.path.insert(0, str(ROOT / "tools"))
import check_native_menus as menus
from perf_bench import Control

PORT = menus.PORT
BINARY = menus.BINARY
RESOURCES = menus.RESOURCES
PLAYER = "NetCraftRecipe"

GRID = range(100, 109)
RESULT = 200


def slots(screen):
    return {s["slot"]: s for s in (screen.get("slots") or []) if isinstance(s.get("slot"), int)}


def book(screen):
    return screen.get("recipe_book") or {}


def main():
    run = Path(tempfile.mkdtemp(prefix="native-crafting-", dir=ROOT / ".local"))
    server = run / "server"
    server.mkdir()
    (server / "eula.txt").write_text("eula=true\n", encoding="utf-8")
    (server / "server.properties").write_text(
        f"server-port={PORT}\nmax-players=2\nonline-mode=false\nspawn-protection=0\n"
        "view-distance=4\nsimulation-distance=4\nlevel-name=world\n"
        "gamemode=survival\nallow-flight=true\nenable-commands=true\n", encoding="utf-8")
    import hashlib
    import uuid
    digest = bytearray(hashlib.md5(("OfflinePlayer:" + PLAYER).encode()).digest())
    digest[6] = (digest[6] & 0x0F) | 0x30
    digest[8] = (digest[8] & 0x3F) | 0x80
    (server / "ops.json").write_text(json.dumps([{
        "uuid": str(uuid.UUID(bytes=bytes(digest))), "name": PLAYER,
        "level": 4, "bypassesPlayerLimit": False,
    }]), encoding="utf-8")
    server_proc = client_proc = None
    result = {"run": str(run)}
    try:
        server_log = (server / "server.log").open("w", encoding="utf-8")
        server_proc = subprocess.Popen(
            ["java", "-Xmx1G", "-cp", menus.server_classpath(), "net.minecraft.server.Main", "--nogui"],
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
        env = menus.game_env(**folders, HORIZON_WORKER_THREADS="2", HORIZON_SAVE_THREADS="1")
        env["HORIZON_GAME_VERSION"] = "1.21.11"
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
        x, y, z = (int(v) for v in status["player"]["position"])
        result["origin"] = [x, y, z]
        control("command gamemode survival", timeout=10)
        control(f"command fill {x-5} {y-1} {z-5} {x+5} {y-1} {z+5} minecraft:stone", timeout=10)
        control(f"command fill {x-5} {y} {z-5} {x+5} {y+5} {z+5} minecraft:air", timeout=10)
        control("command clear", timeout=10)
        control("command give @s minecraft:oak_planks 8", timeout=10)
        control(f"command setblock {x} {y} {z+2} minecraft:crafting_table", timeout=10)
        time.sleep(0.8)
        menus.ensure_playing(control)
        for face in ("north", "up", "south", "east", "west", "down"):
            try:
                control(f"interact {x} {y} {z+2} {face}", timeout=10)
                break
            except RuntimeError as error:
                if "no face of block" not in str(error):
                    raise
        time.sleep(1.5)
        screen = control("screen", timeout=8)
        result["table_open"] = {"screen": screen.get("screen"),
                                "slots": len(screen.get("slots") or []), "book": book(screen)}
        if not book(screen).get("open"):
            for target in book(screen).get("targets") or []:
                if len(target) >= 4 and target[2] == 20.0 and target[3] == 18.0:
                    control(f"click-at {target[0] + target[2] / 2} {target[1] + target[3] / 2}",
                            timeout=10)
                    time.sleep(1)
                    break
        result["book_open"] = book(control("screen", timeout=8))
        # The crafting_table icon: the shaped 2x2 plank recipe behind it.
        targets = [t for t in result["book_open"].get("targets") or []
                   if len(t) >= 4 and t[2] == 25.0 and t[3] == 25.0]
        placed = None
        for target in targets:
            control(f"click-at {target[0] + target[2] / 2} {target[1] + target[3] / 2}", timeout=10)
            time.sleep(1)
            current = slots(control("screen", timeout=8))
            grid = {n: s for n, s in current.items() if n in GRID and s.get("item")}
            result_stack = current.get(RESULT)
            if grid and result_stack and result_stack.get("item"):
                placed = {
                    "grid": [[n, s.get("item"), s.get("count")] for n, s in sorted(grid.items())],
                    "result": [RESULT, result_stack.get("item"), result_stack.get("count")],
                }
                break
        result["placed"] = placed
        control(f"screenshot {run / 'crafting-placed.png'}", timeout=12)
        result["status"] = control("status", timeout=8)
        result["pass"] = (
            placed is not None
            and all("oak_planks" in str(row[1]) for row in placed["grid"])
            and isinstance(placed["result"][1], str)
            and "oak_planks" not in placed["result"][1]
            and result["status"]["server"]["decode_errors"] == 0
        )
        (run / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(json.dumps({"pass": result["pass"], "placed": placed, "run": str(run)}), flush=True)
        return 0 if result["pass"] else 1
    finally:
        menus.stop(client_proc)
        menus.stop(server_proc)
        print("RUN", run, flush=True)


if __name__ == "__main__":
    sys.exit(main())