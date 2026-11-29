"""Build the 1.21.11 per-block sound table from the client jar's own sources.

The 1.21.11 `gameplay-facts.json` carries each block state's `SoundType`,
which is what `gen_1211_tables.py` writes from its `SOUND_TYPES` and
`SOUND_BLOCKS` tables.  This tool rebuilds those tables from
`net/minecraft/sounds/SoundEvents.java` (event field -> sounds.json name),
`net/minecraft/world/level/block/SoundType.java` (volume, pitch and the five
events) and `net/minecraft/world/level/block/Blocks.java` (which block names
which SoundType), and prints them ready to paste:

  * `SOUND_TYPES`: SoundType -> (volume, pitch, [break, step, place, hit, fall])
  * `SOUND_BLOCKS`: SoundType -> the blocks of the registry that name it

A block whose `Properties` name no SoundType keeps `BlockBehaviour.Properties
.of()`'s default, STONE; a block whose blockstate file is missing from the
reports stays STONE too.

Usage (sources: a client jar unpacked with its names, e.g. the remapped jar
under .local/, reports: the data generator's `reports/` folder):

  python tools/gen_1211_sounds.py --sources .local/1.21.11-remap/sources/client \
      --reports .local/1.21.11-datagen/server-reports/reports [--check]

`--check` rebuilds the tables and compares them with the ones in
`gen_1211_tables.py`, exiting 1 on any difference.
"""

import argparse
import json
import re
import sys
from pathlib import Path

SOUND_EVENT = re.compile(r'public static final SoundEvent ([A-Z0-9_]+) = register\("([^"]+)"\)')
SOUND_TYPE = re.compile(r"public static final SoundType ([A-Z_]+) = new SoundType\(")
BLOCK_NAME = re.compile(r'ldc_w "([a-z0-9_]+)"$')
BLOCK_KEY = re.compile(r"getstatic net/minecraft/references/Blocks\.([A-Z0-9_]+) Lnet/minecraft/resources/ResourceKey;")
BLOCK_SOUND = re.compile(r"SoundType\.([A-Z_]+)")


def sound_types(minecraft):
    """SoundType -> (volume, pitch, [five events]); SoundEvents fields become
    sounds.json names without the namespace."""
    events = {
        m.group(1): m.group(2)
        for m in SOUND_EVENT.finditer((minecraft / "sounds" / "SoundEvents.java").read_text(encoding="utf-8", errors="replace"))
    }
    lines = (minecraft / "world" / "level" / "block" / "SoundType.java").read_text(encoding="utf-8", errors="replace").splitlines()
    types = {}
    i = 0
    while i < len(lines):
        m = SOUND_TYPE.search(lines[i])
        if not m:
            i += 1
            continue
        name = m.group(1)
        body = ""
        while True:
            i += 1
            body += lines[i]
            if ");" in lines[i]:
                break
        args = [a.strip() for a in body.replace(");", "").split(",")]
        types[name] = (
            float(args[0].rstrip("Ff")),
            float(args[1].rstrip("Ff")),
            [events[a.split(".", 1)[1]] for a in args[2:]],
        )
    return types


def block_sounds(minecraft, report_blocks):
    """The `register("name", ...)` calls of Blocks in order, each with the last
    SoundType named before the call registers it."""
    lines = (minecraft / "world" / "level" / "block" / "Blocks.java").read_text(encoding="utf-8", errors="replace").splitlines()
    calls = []
    for line in lines:
        m = BLOCK_NAME.search(line.strip())
        if m:
            calls.append([m.group(1), None])
            continue
        m = BLOCK_KEY.search(line)
        if m:
            calls.append([m.group(1).lower(), None])
            continue
        if calls:
            m = BLOCK_SOUND.search(line)
            if m:
                calls[-1][1] = m.group(1)
    named = {}
    for i, (name, sound) in enumerate(calls):
        if sound:
            named.setdefault(name, sound)
        elif i + 1 < len(calls):
            # No sound() call before this register: Properties.of()'s default.
            named.setdefault(name, "STONE")
    table = {}
    for block in report_blocks:
        kind = block.split(":", 1)[1]
        table[kind] = named.get(kind, "STONE")
    return table


def render(types, blocks):
    groups = {}
    for kind, sound in blocks.items():
        groups.setdefault(sound, []).append(kind)
    lines = []
    for sound, (volume, pitch, events) in sorted(types.items()):
        lines.append("    %r: (%r, %r, [%s])," % (sound, volume, pitch, ", ".join('"%s"' % e for e in events)))
    return "\n".join(lines), {
        sound: " ".join(sorted(groups.get(sound, []))) for sound in sorted(types)
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sources", type=Path, required=True, help="unpacked client jar (net/ inside)")
    parser.add_argument("--reports", type=Path, required=True, help="the data generator's reports folder")
    parser.add_argument("--check", action="store_true", help="compare with gen_1211_tables.py instead of printing")
    args = parser.parse_args()
    minecraft = args.sources / "net" / "minecraft"
    report_blocks = json.loads((args.reports / "blocks.json").read_text(encoding="utf-8"))
    types = sound_types(minecraft)
    blocks = block_sounds(minecraft, report_blocks)
    table_lines, groups = render(types, blocks)
    if not args.check:
        print(table_lines)
        for sound, names in groups.items():
            print("    %r: %r," % (sound, names))
        return 0
    spec = __import__("importlib.util").util.spec_from_file_location(
        "gen_1211_tables", Path(__file__).with_name("gen_1211_tables.py")
    )
    module = __import__("importlib.util").util.module_from_spec(spec)
    sys.dont_write_bytecode = True
    spec.loader.exec_module(module)
    failures = []
    if module.SOUND_TYPES != types:
        failures.append("SOUND_TYPES")
    def normalized(table):
        return {key: " ".join(sorted(value.split())) for key, value in table.items()}

    if normalized(module.SOUND_BLOCKS) != normalized(groups):
        failures.append("SOUND_BLOCKS")
    print("ok" if not failures else "behind: " + ", ".join(failures))
    return 0 if not failures else 1


if __name__ == "__main__":
    raise SystemExit(main())
