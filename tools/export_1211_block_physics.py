#!/usr/bin/env python3
"""Query block physics, block items and structure transforms from a remapped 1.21.11 jar."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jar", required=True, type=Path)
    parser.add_argument("--libraries-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--structure-output", type=Path,
                        help="write worldgen/blocks/structure-blocks.json for the prepared resource root")
    parser.add_argument("--java", default="java")
    parser.add_argument("--javac", default="javac")
    args = parser.parse_args()
    with zipfile.ZipFile(args.jar) as jar:
        version = json.loads(jar.read("version.json"))
    if version["id"] != "1.21.11" or version["world_version"] != 4671:
        raise SystemExit("expected the player's remapped 1.21.11 jar (DataVersion 4671)")
    root = Path(__file__).resolve().parents[1]
    source = root / "mods/horizon/src/test/java/dev/horizonlab/parity/Vanilla1211BlockPhysicsOracle.java"
    jars = [args.jar.resolve(), *args.libraries_root.resolve().rglob("*.jar")]
    with tempfile.TemporaryDirectory(prefix="horizon-1211-physics-") as scratch:
        run = Path(scratch)
        cp = os.pathsep.join(map(str, [run, *jars]))
        subprocess.run([args.javac, "-J-Xmx256M", "-proc:none", "-cp", cp,
                        "-d", str(run), str(source)], cwd=run, check=True, timeout=60)
        output = run / "block-physics.json"
        structures = run / "structure-blocks.json"
        outputs = [str(output)]
        if args.structure_output:
            outputs.append(str(structures))
        subprocess.run([args.java, "-Xmx512M", "-XX:+UseSerialGC", "-XX:ActiveProcessorCount=2",
                        "-cp", cp, "dev.horizonlab.parity.Vanilla1211BlockPhysicsOracle", *outputs],
                       cwd=run, check=True, timeout=90)
        data = json.loads(output.read_text(encoding="utf-8"))
        assert len(data["blocks"]) == 1166, "unexpected block registry"
        if args.structure_output:
            structure_text = structures.read_text(encoding="utf-8")
            table = json.loads(structure_text)
            states = table["states"]
            assert states == 29671 and all(len(table[key]) == states for key in (
                "rotate", "mirror", "full_block",
            )), "unexpected structure state table size"
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(data, separators=(",", ":")) + "\n", encoding="utf-8")
        print(f"{len(data['blocks'])} native block physics entries and "
              f"{len(data['items'])} block item bindings written")
        if args.structure_output:
            args.structure_output.parent.mkdir(parents=True, exist_ok=True)
            args.structure_output.write_text(structure_text + "\n", encoding="utf-8")
            print(f"{states} native structure block transforms written")


if __name__ == "__main__":
    main()
