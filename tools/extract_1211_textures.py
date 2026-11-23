#!/usr/bin/env python3
"""Copy the 1.21.11 client jar's `assets/minecraft/textures/` into prepared resources.

The native 1.21.11 resource root draws every sprite from its own `assets/`
folder, not from the shared 26.3 atlas. The jar holds the block, item, entity,
gui and effect textures, but the armour-trim sources (`trims/entity/*`,
`trims/color_palettes/*`) and their item bases (`trims/items/*_trim`) are only
reachable through the `armor_trims`/`items` atlas definitions, so a tree
extracted piecemeal can silently lose them: then every `*_trim` item model
(`iron_chestplate_emerald_trim`...) bakes a face whose sprite the atlas never
builds, and the trimmed armour draws vanilla's magenta/black missing texture in
the inventory and on the worn player.

This dev tool unpacks the whole `assets/minecraft/textures/` tree from the
player's own client jar into the prepared root, so no folder is missed and the
paletted trim sprites can be generated. Nothing here is committed (it writes
under .local/ and only touches files the jar already ships).

Usage:
  python tools/extract_1211_textures.py \\
      --jar 1.21.11/1.21.11.jar \\
      --root .local/horizon-client/1.21.11
"""

import argparse
import sys
import zipfile
from pathlib import Path

PREFIX = "assets/minecraft/textures/"


def extract_textures(jar_path, root):
    """Unpack every `assets/minecraft/textures/*.png` of the jar into `root`.

    Returns how many files were written; ones already present with the same
    bytes are left untouched, so a rerun is idempotent."""
    target = Path(root) / "assets" / "minecraft" / "textures"
    written = 0
    with zipfile.ZipFile(jar_path) as jar:
        for name in jar.namelist():
            if not name.startswith(PREFIX) or not name.endswith(".png"):
                continue
            relative = name[len(PREFIX):]
            destination = target / relative
            data = jar.read(name)
            if destination.is_file() and destination.read_bytes() == data:
                continue
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(data)
            written += 1
    return written


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jar", required=True, type=Path)
    parser.add_argument("--root", required=True, type=Path,
                        help="prepared resource root (its assets/minecraft/textures is written)")
    args = parser.parse_args()

    written = extract_textures(args.jar, args.root)
    target = args.root / "assets" / "minecraft" / "textures"
    if written == 0:
        print(f"textures already up to date under {target}", file=sys.stderr)
    else:
        print(f"wrote {written} textures under {target}", file=sys.stderr)


if __name__ == "__main__":
    main()