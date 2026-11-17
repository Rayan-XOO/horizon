#!/usr/bin/env python3
"""Check level.dat and an overworld chunk with real 1.21.11 storage decoders, without a socket.

Pass --classpath-file pointing at the locally extracted vanilla server's classpath.
The world is only read. Vanilla re-encodes a copy in a temporary directory; every
block, biome cell and heightmap must survive. This does not test integrated-server
startup or world generation parity. Mojang's jars remain outside the public tree.
"""
import argparse
import gzip
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zlib

from world_compare import container, parse_nbt

ROOT = Path(__file__).resolve().parents[1]
ORACLE = "dev.horizonlab.parity.Vanilla1211ChunkStorageOracle"
LEVEL_ORACLE = "dev.horizonlab.parity.Vanilla1211LevelStorageOracle"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("world", type=Path)
    parser.add_argument("--classpath-file", required=True, type=Path)
    parser.add_argument("--java", default=shutil.which("java"))
    parser.add_argument("--javac", default=shutil.which("javac"))
    parser.add_argument("--chunk", type=int, nargs=2, default=(0, 0), metavar=("X", "Z"))
    args = parser.parse_args()
    x, z = args.chunk
    region = args.world / "region" / f"r.{x // 32}.{z // 32}.mca"
    data = region.read_bytes()
    slot = ((z % 32) * 32 + x % 32) * 4
    offset = int.from_bytes(data[slot:slot + 3], "big") * 4096
    if not offset:
        raise ValueError(f"chunk {(x, z)} is absent")
    length = int.from_bytes(data[offset:offset + 4], "big")
    payload = data[offset + 5:offset + 4 + length]
    decompress = {1: gzip.decompress, 2: zlib.decompress, 3: lambda b: b}
    raw = decompress[data[offset + 4]](payload)
    before = parse_nbt(raw)
    assert before["DataVersion"] == 4671, "expected an unconverted 1.21.11 chunk"
    assert (before["xPos"], before["zPos"]) == (x, z)
    classpath = args.classpath_file.resolve().read_text(encoding="utf-8").strip()
    with tempfile.TemporaryDirectory(prefix="horizon-1211-chunk-") as scratch:
        run = Path(scratch)
        env = os.environ.copy()
        for key in ("HORIZON_HOME", "HORIZON_LAUNCHER_HOME", "XDG_DATA_HOME",
                    "XDG_CONFIG_HOME", "HORIZON_LAUNCHER_TRASH",
                    "HORIZON_LAUNCHER_CLIPBOARD", "HORIZON_LAUNCHER_DESKTOP"):
            folder = run / key.lower()
            folder.mkdir()
            env[key] = str(folder)
        env.update(HORIZON_NO_AUDIO="1", HORIZON_LAUNCHER_NO_SELF_UPDATE="1")
        sources = [ROOT / "mods/horizon/src/test/java" / (name.replace(".", "/") + ".java")
                   for name in (ORACLE, LEVEL_ORACLE)]
        subprocess.run([args.javac, "-J-Xmx64M", "-J-XX:+UseSerialGC",
                        "-J-XX:ActiveProcessorCount=2", "-cp", classpath,
                        "-d", str(run), *map(str, sources)],
                       cwd=run, env=env, check=True, timeout=60)
        level = gzip.decompress((args.world / "level.dat").read_bytes())
        root = parse_nbt(level)
        assert root["Data"]["DataVersion"] == 4671, "expected a 1.21.11 level.dat"
        # Keep the original NBT types when handing the level to vanilla.
        (run / "level.nbt").write_bytes(level)
        java = [args.java, "-Xmx256M", "-Xss256k", "-XX:+UseSerialGC",
                "-XX:ActiveProcessorCount=2", "-XX:ReservedCodeCacheSize=32M",
                "-XX:CompressedClassSpaceSize=32M", "-cp", str(run) + os.pathsep + classpath]
        checked = subprocess.run([*java, LEVEL_ORACLE, str(run / "level.nbt")],
                                 cwd=run, env=env, capture_output=True, text=True, timeout=90)
        assert checked.returncode == 0, checked.stdout + checked.stderr
        assert "LEVEL_OK" in checked.stdout, checked.stdout + checked.stderr
        print(checked.stdout.strip())
        (run / "input.nbt").write_bytes(raw)
        result = subprocess.run(
            [*java, ORACLE,
             str(run / "input.nbt"), str(run / "output.nbt")],
            cwd=run, env=env, capture_output=True, text=True, timeout=90,
        )
        assert result.returncode == 0, result.stdout + result.stderr
        after = parse_nbt((run / "output.nbt").read_bytes())
    old = {section["Y"]: section for section in before["sections"]}
    new = {section["Y"]: section for section in after["sections"]}
    for key in ("DataVersion", "xPos", "zPos", "Status", "block_entities",
                "block_ticks", "fluid_ticks"):
        assert before.get(key) == after.get(key), f"{key} changed in vanilla"
    for y in range(-4, 20):
        for field, count, bits in (("block_states", 4096, 4), ("biomes", 64, 1)):
            expected = container(old.get(y, {}).get(field), count, bits)
            actual = container(new.get(y, {}).get(field), count, bits)
            assert expected == actual, f"section {y}: {field} changed in vanilla"
    assert before["Heightmaps"] == after["Heightmaps"], "heightmaps changed in vanilla"
    print(f"PASS {x},{z}: vanilla 1.21.11 preserved 98304 blocks, 1536 biomes and heightmaps")


if __name__ == "__main__":
    main()
