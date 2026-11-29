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
    ("beacon", "minecraft:beacon", "minecraft:iron_ingot"),
    ("anvil", "minecraft:anvil[facing=north]", "minecraft:stone_sword"),
    ("enchanting", "minecraft:enchanting_table", "minecraft:diamond_sword"),
    ("loom", "minecraft:loom[facing=north]", "minecraft:white_banner"),
    ("stonecutter", "minecraft:stonecutter[facing=north]", "minecraft:stone"),
    ("grindstone", "minecraft:grindstone[face=floor,facing=north]", "minecraft:stone_sword"),
    ("cartography", "minecraft:cartography_table",
     "minecraft:filled_map[minecraft:map_id=1]"),
    ("smithing", "minecraft:smithing_table", "minecraft:diamond_sword"),
    ("brewing", "minecraft:brewing_stand", "minecraft:glass_bottle"),
    ("hopper", "minecraft:hopper[facing=north]", "minecraft:redstone"),
    ("dispenser", "minecraft:dispenser[facing=north]", "minecraft:arrow"),
    ("dropper", "minecraft:dropper[facing=north]", "minecraft:stone"),
    ("shulker", "minecraft:shulker_box", "minecraft:diamond"),
    ("crafter", "minecraft:crafter", "minecraft:oak_planks"),
    # generic_9x3 with a per-player inventory behind it: the ender chest does
    # not read a block entity, the server keeps the chest separately, so the
    # shift-click proves the menu is the ender chest's and not a plain chest.
    ("ender_chest", "minecraft:ender_chest[facing=north]", "minecraft:diamond"),
    # generic_9x3 from a block whose menu the client never opens by a server
    # container id elsewhere: a barrel keeps its own inventory like a chest.
    ("barrel", "minecraft:barrel[facing=north]", "minecraft:iron_ingot"),
    # A crafting menu keeps its 3x3 grid at slots 100.. (the player's own 2x2
    # too) with the result at 200, not in the 300+ container area: the
    # shift-click puts the planks in the grid and the result slot shows what
    # they make, so the item floor is the grid's, not the container's.
    ("crafting_table", "minecraft:crafting_table", "minecraft:oak_planks", 100),
    # The three furnaces share one menu but each accepts its own smeltables, so
    # the shift-click (which only moves what the block can take) proves the
    # server-side menu type reached the client for each kind.
    ("furnace", "minecraft:furnace[facing=north]", "minecraft:raw_iron"),
    ("smoker", "minecraft:smoker[facing=north]", "minecraft:beef"),
    ("blast_furnace", "minecraft:blast_furnace[facing=north]", "minecraft:raw_iron"),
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


def menu_stacks(menu):
    """The item ids the client shows in the open menu's non-empty slots."""
    out = []
    for slot in (menu or {}).get("slots") or []:
        stack = slot.get("stack") if isinstance(slot, dict) else None
        if isinstance(stack, dict):
            out.append(str(stack.get("item")))
    return out


def container_stacks(menu, min_slot=300):
    """The stacks the client draws in the container/menu area, not the hotbar.

    The ``menu`` reply lists internal slot ids: the player inventory is 0..44,
    a station's inputs start at 600 and a block's container at 300, so anything
    at 300 and up is the part of the screen the server fills. A crafting grid
    (the crafting table's and the player's own) sits at 100.. with its result at
    200, so the caller lowers ``min_slot`` for those.
    """
    out = []
    for slot in (menu or {}).get("slots") or []:
        if not isinstance(slot, dict):
            continue
        stack = slot.get("stack")
        index = slot.get("slot")
        if isinstance(stack, dict) and isinstance(index, int) and index >= min_slot:
            out.append(str(stack.get("item")))
    return out


def contains(items, needle):
    return any(needle in item for item in items)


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


def ensure_playing(control):
    """Leave any open screen (chat, pause, a previous menu) so a click lands."""
    for _ in range(6):
        try:
            current = control("screen", timeout=8).get("screen")
        except (OSError, ValueError, RuntimeError):
            current = None
        if current in (None, "playing"):
            return
        try:
            if current == "paused":
                control("resume", timeout=8)
            elif current == "chat":
                control("key esc tap", timeout=8)
            else:
                control("close", timeout=8)
        except (OSError, ValueError, RuntimeError):
            pass
        time.sleep(0.3)


def wait_client_block(control, pos, want, timeout=8.0):
    """Wait until the client itself reports ``want`` at ``pos``.

    A ``setblock`` reaches the client through the network a few frames after the
    server accepts the command; raycasting the new block before then misses it
    and the interact falls through to the old state (air, or the floor behind
    it). Polling the client's own view of the block ties the click to what it
    has actually drawn, not to a fixed sleep.
    """
    wanted = want.split("[", 1)[0]
    x, y, z = pos
    deadline = time.monotonic() + timeout
    seen = None
    while time.monotonic() < deadline:
        try:
            view = control(f"block {x} {y} {z}", timeout=6)
            seen = view.get("block") if isinstance(view, dict) else None
            if seen == wanted:
                return seen
        except (OSError, ValueError, RuntimeError):
            pass
        time.sleep(0.25)
    return seen


SCREENS = ("container", "station", "inventory")


def open_station(control, pos, entry, attempts=6):
    """Right-click a block until its screen is open, standing at its face.

    The very first use after joining is flaky in two ways: the server can drop
    an interact that arrives while the client still settles the spawn chunk, and
    a ray cast across two blocks at the eye's own height slips over a block's
    top edge and reads the floor behind (the beacon case did this). So each
    attempt stands the player half a block from the block's face, where the ray
    meets it square-on, then aims and clicks the way a player right-clicks: no
    pinned face, so the client uses the face the crosshair actually hits.
    """
    x, y, z = pos
    errors = entry.setdefault("faces", [])
    sides = (z - 1.5, z + 3.5, x - 1.5, x + 3.5, z - 1.5, z + 3.5)
    for attempt in range(attempts):
        side = attempt % len(sides)
        if side < 2:
            stand = f"{x + 0.5} {y} {sides[side]}"
        else:
            stand = f"{sides[side]} {y} {z + 0.5}"
        try:
            control(f"command tp @s {stand} 0 0", timeout=10)
            time.sleep(0.6)
            control(f"look-at block {x} {y} {z}", timeout=10)
            control(f"interact {x} {y} {z}", timeout=10)
        except RuntimeError as error:
            errors.append(f"{attempt}: {error}")
            if "no face of block" not in str(error) and "out of reach" not in str(error):
                raise
        time.sleep(0.9)
        if control("screen", timeout=8).get("screen") in SCREENS:
            return
    raise RuntimeError(f"block {pos!r} did not open after {attempts} attempts: {errors[-6:]}")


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
        # The first chunk the join streams can arrive after the client is already
        # "playing", and a chunk send overwrites whatever a `setblock` put there a
        # moment earlier: the beacon would read as placed, then the re-sent
        # section read as air right before the click. Wait until no chunk is in
        # flight and the loaded count holds steady before the first setblock.
        deadline = time.monotonic() + 30.0
        last_chunks, steady_since = None, None
        while time.monotonic() < deadline:
            status = control("status", timeout=8)
            streaming = status.get("streaming") or {}
            busy = any(streaming.get(op) for op in
                       ("generating", "lighting", "meshing", "decorating", "finishing"))
            chunks = status.get("chunks")
            if not busy and status.get("pending_chunks", 0) == 0 and chunks:
                if last_chunks == chunks:
                    if steady_since is None:
                        steady_since = time.monotonic()
                    elif time.monotonic() - steady_since > 1.0:
                        break
                else:
                    last_chunks, steady_since = chunks, None
            time.sleep(0.3)
        position = status["player"]["position"]
        x, y, z = (int(value) for value in position)
        control("command gamemode creative", timeout=10)
        # A lit room with a stone floor, as the containers are placed in front.
        control(f"command fill {x-5} {y-1} {z-5} {x+5} {y-1} {z+5} minecraft:stone", timeout=10)
        control(f"command fill {x-5} {y} {z-5} {x+5} {y+6} {z+5} minecraft:air", timeout=10)
        # Let the player settle on the fresh floor before laying containers: a
        # block the eye is falling past shifts under the ray every tick, so an
        # interact one frame sees it and the next misses. Take the rested feet
        # height so the block column hangs off where the player really stands.
        deadline = time.monotonic() + 6.0
        settled = None
        while time.monotonic() < deadline:
            state = control("state", timeout=8)
            player = state.get("player") or {}
            now = player.get("position")
            if player.get("on_ground") and now:
                if settled is not None and abs(now[1] - settled[1]) < 0.01:
                    y = round(now[1])
                    break
                settled = now
            time.sleep(0.3)
        result["origin"] = [x, y, z]
        for case in CASES:
            label, block, probe = case[:3]
            min_slot = case[3] if len(case) > 3 else 300
            entry = {"block": block, "probe": probe}
            try:
                for offset in (1, 2, 3):
                    control(f"command setblock {x} {y} {z + offset} minecraft:air", timeout=10)
                    control(f"command setblock {x} {y + 1} {z + offset} minecraft:air", timeout=10)
                control(f"command setblock {x} {y} {z + 2} {block}", timeout=10)
                entry["client_block"] = wait_client_block(control, (x, y, z + 2), block)
                time.sleep(0.4)
                # A known item the player carries: the shift-click sends a real
                # ContainerClick and the server's answer must carry the item back
                # to the client's menu, not just open the screen.
                control("command clear", timeout=10)
                control(f"command give @s {probe} 1", timeout=10)
                time.sleep(0.5)
                ensure_playing(control)
                # Park the cursor in the top-left corner before the screen opens:
                # the previous case can leave it over an offer rectangle (the
                # enchanting table reads a press there as an enchant click), so a
                # fresh screen would take a stray click it never asked for.
                control("click-at 1 1", timeout=10)
                open_station(control, (x, y, z + 2), entry)
                try:
                    control("click-slot 0 shift", timeout=10)
                except (OSError, ValueError, RuntimeError):
                    pass
                time.sleep(1.2)
                entry["screen"] = control("screen", timeout=8)
                entry["menu"] = control("menu", timeout=8)
                slots = entry["screen"].get("slots") or []
                entry["slot_count"] = len(slots) if isinstance(slots, list) else slots
                shown = menu_stacks(entry["menu"])
                drawn = container_stacks(entry["menu"], min_slot)
                entry["shown"] = shown
                entry["drawn"] = drawn
                entry["pass"] = (entry["screen"].get("screen") in ("inventory", "container", "station")
                                 and entry["slot_count"] > 30
                                 and contains(shown, probe.split("[", 1)[0])
                                 and contains(drawn, probe.split("[", 1)[0]))
                if not entry["pass"]:
                    control(f"screenshot {run / (label + '.png')}", timeout=12)
            except Exception as error:
                entry["error"] = str(error)
                entry["pass"] = False
            result["cases"][label] = entry
            print(json.dumps({label: entry.get("pass")}), flush=True)
            close_screen(control, label, result)

        # The enchanting table's offers are buttons, not slots: clicking one
        # sends a ContainerButtonClick the vanilla server runs as
        # EnchantmentMenu.clickMenuButton. A sword in the input must come back
        # enchanted from the server, so the offer path is exercised, not only
        # the input's shift-click above.
        entry = {}
        try:
            for offset in (1, 2, 3):
                control(f"command setblock {x} {y} {z + offset} minecraft:air", timeout=10)
                control(f"command setblock {x} {y + 1} {z + offset} minecraft:air", timeout=10)
            control(f"command setblock {x} {y} {z + 2} minecraft:enchanting_table", timeout=10)
            wait_client_block(control, (x, y, z + 2), "minecraft:enchanting_table")
            time.sleep(0.4)
            control("command clear", timeout=10)
            control("command give @s minecraft:diamond_sword[minecraft:damage=0] 1", timeout=10)
            control("command give @s minecraft:lapis_lazuli 8", timeout=10)
            control("command xp set @s 30 points", timeout=10)
            time.sleep(0.6)
            ensure_playing(control)
            control("click-at 1 1", timeout=10)
            open_station(control, (x, y, z + 2), entry)
            entry["opened"] = control("screen", timeout=8).get("screen")
            # Sword then lapis into the two inputs (hotbar 0, then 1).
            for hotbar in (0, 1):
                try:
                    control(f"click-slot {hotbar} shift", timeout=10)
                except (OSError, ValueError, RuntimeError):
                    pass
                time.sleep(0.7)
            before = control("menu", timeout=8)
            info = before.get("info") or {}
            entry["costs"] = info.get("costs")
            # Offer 0 is the 108x19 rectangle at GUI-local (60,14); the screen
            # is 176x166 and centered in the 960x540 window (GUI scale 2, so
            # 480x270 GUI pixels), which puts its click at (266,75).
            control("click-at 266 75", timeout=10)
            time.sleep(1.2)
            after = control("menu", timeout=8)
            enchanted = any(
                (s.get("stack") or {}).get("enchantments")
                for s in after.get("slots") or [] if isinstance(s.get("slot"), int)
                and 600 <= s["slot"] < 650)
            entry["enchanted"] = enchanted
            entry["pass"] = entry["opened"] == "station" and enchanted
            if not entry["pass"]:
                control(f"screenshot {run / 'enchanting_offer.png'}", timeout=12)
        except Exception as error:
            entry["error"] = str(error)
            entry["pass"] = False
        result["cases"]["enchanting_offer"] = entry
        print(json.dumps({"enchanting_offer": entry.get("pass")}), flush=True)
        close_screen(control, "enchanting_offer", result)

        # The grindstone's result is the client's own (`GrindstoneMenu.createResult`):
        # two damaged swords of one type must show a repaired sword in the
        # drawn result slot (internal 650), not just open the screen.
        entry = {}
        try:
            for offset in (1, 2, 3):
                control(f"command setblock {x} {y} {z + offset} minecraft:air", timeout=10)
                control(f"command setblock {x} {y + 1} {z + offset} minecraft:air", timeout=10)
            control(f"command setblock {x} {y} {z + 2} "
                    "minecraft:grindstone[face=floor,facing=north]", timeout=10)
            wait_client_block(control, (x, y, z + 2), "minecraft:grindstone")
            time.sleep(0.4)
            control("command clear", timeout=10)
            control("command give @s minecraft:stone_sword[minecraft:damage=50] 1", timeout=10)
            control("command give @s minecraft:stone_sword[minecraft:damage=50] 1", timeout=10)
            time.sleep(0.5)
            ensure_playing(control)
            open_station(control, (x, y, z + 2), entry)
            # Two shift-clicks fill both inputs; the result follows the inputs.
            for hotbar in (0, 1):
                try:
                    control(f"click-slot {hotbar} shift", timeout=10)
                except (OSError, ValueError, RuntimeError):
                    pass
                time.sleep(0.8)
            entry["menu"] = control("menu", timeout=8)
            result_slot = next(
                (slot for slot in entry["menu"].get("slots") or [] if slot.get("slot") == 650),
                None)
            entry["result"] = result_slot
            stack = (result_slot or {}).get("stack") or {}
            entry["pass"] = isinstance(stack, dict) and "stone_sword" in str(stack.get("item"))
        except Exception as error:
            entry["error"] = str(error)
            entry["pass"] = False
        result["cases"]["grindstone_result"] = entry
        print(json.dumps({"grindstone_result": entry.get("pass")}), flush=True)
        close_screen(control, "grindstone_result", result)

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
