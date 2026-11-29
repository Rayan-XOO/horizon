#!/usr/bin/env python3
"""Copy 1.21.11 sound assets from the official launcher store into prepared resources.

The native 1.21.11 resources are built from mapped server data and exporters; the launcher's
asset objects are the only source of the .ogg files and sounds.json. Every object is verified
against the SHA-1 in the 1.21.11 asset index before it is copied.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import sys

SOUNDS_JSON = "minecraft/sounds.json"
SOUND_PREFIX = "minecraft/sounds/"
DEFAULT_GROUPS = ("block", "step", "item")
DEFAULT_VERSION = "1.21.11"
DEFAULT_INDEX = "29"


def root_dir():
    return Path(__file__).resolve().parents[1]


def default_assets():
    appdata = os.environ.get("APPDATA")
    if appdata:
        return Path(appdata) / ".minecraft" / "assets"
    return Path.home() / ".minecraft" / "assets"


def digest(path, checksum):
    value = hashlib.sha1()
    with open(path, "rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(chunk)
    return checksum == value.hexdigest()


def wanted_names(objects, groups=DEFAULT_GROUPS, all_sounds=False):
    names = [SOUNDS_JSON] if SOUNDS_JSON in objects else []
    group_set = frozenset(groups)
    for name in objects:
        if not name.startswith(SOUND_PREFIX) or not name.endswith(".ogg"):
            continue
        path = PurePosixPath(name)
        if path.is_absolute() or ".." in path.parts or "\\" in name:
            raise ValueError(f"Unsafe asset name: {name}")
        group = name[len(SOUND_PREFIX):].split("/", 1)[0]
        if all_sounds or group in group_set:
            names.append(name)
    return sorted(names)


def prepare(resources, assets, index=DEFAULT_INDEX, groups=DEFAULT_GROUPS,
            all_sounds=False, check=False):
    index_path = assets / "indexes" / f"{index}.json"
    objects = json.loads(index_path.read_text(encoding="utf-8"))["objects"]
    names = wanted_names(objects, groups, all_sounds)
    copied = 0
    missing = []
    corrupted = []
    for name in names:
        checksum = objects[name]["hash"]
        source = assets / "objects" / checksum[:2] / checksum
        destination = resources.joinpath(*PurePosixPath("assets").joinpath(name).parts)
        if check:
            if not destination.is_file():
                missing.append(name)
            elif not digest(destination, checksum):
                corrupted.append(name)
            continue
        if destination.is_file() and digest(destination, checksum):
            continue
        if not source.is_file():
            raise FileNotFoundError(f"Missing asset object {source}")
        if not digest(source, checksum):
            raise ValueError(f"Corrupt asset object {source}")
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, destination)
        copied += 1
    return {"wanted": len(names), "copied": copied, "missing": missing, "corrupted": corrupted}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=root_dir(),
                        help="Project root holding .local/horizon-client/<version>")
    parser.add_argument("--version", default=DEFAULT_VERSION)
    parser.add_argument("--index", default=DEFAULT_INDEX)
    parser.add_argument("--assets", type=Path, default=default_assets(),
                        help="Launcher's assets/ directory")
    parser.add_argument("--group", action="append", choices=["block", "step", "item", "mob", "ambient"],
                        help="Sound groups to copy under sounds/ (repeatable); default: block, step, item")
    parser.add_argument("--all", action="store_true", dest="all_sounds",
                        help="Copy every sound object, not just the selected groups")
    parser.add_argument("--check", action="store_true",
                        help="Verify the prepared files without copying; exit 1 on missing or corrupt files")
    args = parser.parse_args(argv)

    groups = tuple(args.group) if args.group else DEFAULT_GROUPS
    resources = args.root / ".local" / "horizon-client" / args.version
    result = prepare(resources, args.assets, args.index, groups, args.all_sounds, args.check)
    if args.check:
        print(f"checked {result['wanted']} sound assets: "
              f"{len(result['missing'])} missing, {len(result['corrupted'])} corrupt")
        for name in result["missing"]:
            print(f"missing: {name}", file=sys.stderr)
        for name in result["corrupted"]:
            print(f"corrupt: {name}", file=sys.stderr)
        return 1 if result["missing"] or result["corrupted"] else 0
    print(f"copied {result['copied']} of {result['wanted']} sound assets into {resources}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
