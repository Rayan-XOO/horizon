#!/usr/bin/env python3
"""Open a Horizon save in vanilla 1.21.11, then reopen vanilla's changes in a window.

The input save is copied. Pass the world produced by check_native_window.py's
1.21.11 smoke run and the locally extracted vanilla server directory. This checks
storage interoperability, not generation parity. All artifacts remain in .local.
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading

from lab import game_env


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--world", required=True, type=Path)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--resources", required=True, type=Path)
    parser.add_argument("--vanilla", required=True, type=Path)
    parser.add_argument("--java", required=True, type=Path)
    parser.add_argument("--port", type=int, default=25569)
    parser.add_argument("--fresh", action="store_true", help="generate a new vanilla world first")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    binary, resources = args.binary.resolve(), args.resources.resolve()
    vanilla, java = args.vanilla.resolve(), args.java.resolve()
    jar = vanilla / "versions/1.21.11/server-1.21.11.jar"
    assert jar.is_file() and java.is_file() and binary.is_file()
    # Never reuse or stop an existing server on this port.
    with socket.socket() as check:
        check.bind(("127.0.0.1", args.port))
    run = Path(tempfile.mkdtemp(prefix="interop-1211-", dir=root / ".local"))
    folder = run / "vanilla"
    world = folder / "world"
    if args.fresh:
        folder.mkdir()
    else:
        shutil.copytree(args.world.resolve(), world)
    classpath = os.pathsep.join(map(str, [jar, *sorted((vanilla / "libraries").rglob("*.jar"))]))
    cpfile = run / "classpath.txt"
    cpfile.write_text(classpath, encoding="utf-8")
    homes = {}
    for key in ("HORIZON_HOME", "HORIZON_LAUNCHER_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME",
                "HORIZON_LAUNCHER_TRASH", "HORIZON_LAUNCHER_CLIPBOARD", "HORIZON_LAUNCHER_DESKTOP"):
        path = run / key.lower()
        path.mkdir()
        homes[key] = str(path)
    env = game_env(**homes)
    if not args.fresh:
        with (run / "storage-codecs.log").open("w", encoding="utf-8") as output:
            subprocess.run([sys.executable, str(root / "tools/check_1211_world.py"), str(world),
                            "--classpath-file", str(cpfile), "--java", str(java),
                            "--javac", str(java.with_name("javac.exe" if os.name == "nt" else "javac"))],
                           stdout=output, stderr=subprocess.STDOUT, env=env, check=True, timeout=150)
    (folder / "eula.txt").write_text("eula=true\n", encoding="utf-8")
    props = {"gamemode": "creative", "force-gamemode": "true", "level-seed": "1",
             "server-ip": "127.0.0.1", "server-port": str(args.port), "online-mode": "false",
             "enforce-secure-profile": "false", "level-name": "world", "view-distance": "2",
             "simulation-distance": "2", "spawn-protection": "0", "sync-chunk-writes": "true",
             "enable-rcon": "false", "enable-query": "false", "pause-when-empty-seconds": "-1"}
    (folder / "server.properties").write_text(
        "".join(f"{key}={value}\n" for key, value in props.items()), encoding="utf-8")
    process = subprocess.Popen(
        [str(java), "-Xmx768M", "-XX:+UseSerialGC", "-XX:ActiveProcessorCount=2", "-cp",
         classpath, "net.minecraft.server.Main", "--nogui"],
        cwd=folder, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    print(json.dumps({"java_pid": process.pid, "run": str(run)}), flush=True)
    ready = threading.Event()
    marker = threading.Event()
    lines = []

    def pump():
        with (run / "vanilla.log").open("w", encoding="utf-8") as output:
            for line in process.stdout:
                lines.append(line)
                output.write(line)
                output.flush()
                if "Done (" in line or "/ERROR]" in line:
                    ready.set()
                if "HORIZON_GOLD_OK" in line:
                    marker.set()
        ready.set()  # Wake immediately on a failed startup, too.
        marker.set()

    thread = threading.Thread(target=pump, daemon=True)
    thread.start()

    def kill():
        if process.poll() is None:
            if os.name == "nt":
                subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True)
            else:
                process.kill()

    deadline = threading.Timer(175, kill)
    deadline.start()
    try:
        assert (ready.wait(100) and any("Done (" in line for line in lines)
                and process.poll() is None), "vanilla startup failed; inspect vanilla.log"
        commands = ["forceload add 0 0"]
        if not args.fresh:
            commands.append("execute if block 2 132 2 minecraft:oak_log[axis=x] run say HORIZON_IMPORT_OK")
        commands += ["setblock 3 132 2 minecraft:gold_block",
                     "execute if block 3 132 2 minecraft:gold_block run say HORIZON_GOLD_OK"]
        process.stdin.write("\n".join(commands) + "\n")
        process.stdin.flush()
        assert marker.wait(30) and process.poll() is None, "vanilla did not acknowledge block changes"
        process.stdin.write("save-all flush\nstop\n")
        process.stdin.flush()
        process.wait(timeout=40)
        thread.join(timeout=5)
        assert process.returncode == 0, process.returncode
        messages = "".join(lines)
        assert "HORIZON_GOLD_OK" in messages, "vanilla did not save the gold block"
        if not args.fresh:
            assert "HORIZON_IMPORT_OK" in messages, "vanilla lost Horizon's oriented oak log"
        assert not re.search(r"\bERROR\b|Exception|Couldn.t load|Skipping entity|corrupt", messages), (
            "vanilla rejected saved data; inspect vanilla.log")
    finally:
        kill()
        deadline.cancel()
    with (run / "horizon-reopen.log").open("w", encoding="utf-8") as output:
        subprocess.run([sys.executable, str(root / "tools/check_native_window.py"),
                        "--binary", str(binary), "--resources", str(resources), "--profile", "1.21.11",
                        "--port", str(args.port), "--source-world", str(world),
                        "--expect-block", "3", "132", "2", "minecraft:gold_block"],
                       stdout=output, stderr=subprocess.STDOUT, env=env, check=True, timeout=195)
    result = {"vanilla_loaded_horizon": not args.fresh, "fresh_vanilla_world": args.fresh,
              "horizon_read_vanilla_gold_block": True, "binary": str(binary)}
    (run / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"interop": str(run / "result.json")}), flush=True)


if __name__ == "__main__":
    main()
