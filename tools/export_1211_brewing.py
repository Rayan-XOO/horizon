#!/usr/bin/env python3
"""Export brewing mixes and item command components from a remapped 1.21.11 server."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile


def read_export(jar, libraries_root, java):
    with zipfile.ZipFile(jar) as source:
        version = json.loads(source.read("version.json"))
    if version.get("id") != "1.21.11" or version.get("world_version") != 4671:
        raise ValueError("expected a remapped Minecraft 1.21.11 server jar (DataVersion 4671)")

    repo = Path(__file__).resolve().parents[1]
    oracle = repo / "mods/horizon/src/test/java/dev/horizonlab/parity/Vanilla1211BrewingOracle.java"
    classpath = os.pathsep.join(map(str, [jar.resolve(), *sorted(libraries_root.resolve().rglob("*.jar"))]))
    with tempfile.TemporaryDirectory(prefix="horizon-1211-brewing-") as scratch:
        output = Path(scratch) / "brewing.json"
        subprocess.run(
            [java, "-Xmx512M", "-XX:ActiveProcessorCount=2", "-cp", classpath, str(oracle), str(output)],
            cwd=scratch, check=True, timeout=90,
        )
        return json.loads(output.read_text(encoding="utf-8"))


def write_prepared(root, export):
    version = json.loads((root / "version.json").read_text(encoding="utf-8"))
    if version.get("id") != "1.21.11" or version.get("world_version") != 4671:
        raise ValueError("expected a prepared Minecraft 1.21.11 resource root")

    recipes = {}
    for bottle, potion, reagent, result_bottle, result_potion in export["brewing"]:
        name = "_".join(value.removeprefix("minecraft:") for value in (bottle, potion, reagent))
        if name in recipes:
            raise ValueError(f"duplicate brewing mix {name}")
        recipes[name] = {
            "type": "minecraft:brewing",
            "input": {"item": bottle, "potion_contents": {"potions": potion}},
            "reagent": {"item": reagent},
            "output": {
                "id": result_bottle,
                "components": {"minecraft:potion_contents": {"potion": result_potion}},
            },
        }

    command_path = root / "command-registries.json"
    commands = json.loads(command_path.read_text(encoding="utf-8")) if command_path.exists() else {}
    components = commands.setdefault("by_registry", {}).setdefault("minecraft:data_component_type", {})
    components["ids"] = sorted(set(components.get("ids", [])) | set(export["components"]))
    commands["persistent_components"] = sorted(
        set(commands.get("persistent_components", [])) | set(export["persistent_components"])
    )

    directory = root / "data/minecraft/recipe/brewing"
    directory.mkdir(parents=True, exist_ok=True)
    for name, recipe in recipes.items():
        (directory / f"{name}.json").write_text(json.dumps(recipe, indent=2) + "\n", encoding="utf-8")
    command_path.write_text(json.dumps(commands, indent=2) + "\n", encoding="utf-8")
    return len(recipes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jar", required=True, type=Path)
    parser.add_argument("--libraries-root", required=True, type=Path)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--java", default="java")
    args = parser.parse_args()

    export = read_export(args.jar, args.libraries_root, args.java)
    print(f"{write_prepared(args.root, export)} brewing recipes written to the 1.21.11 bundle")


if __name__ == "__main__":
    main()
