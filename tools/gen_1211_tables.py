"""Write the 1.21.11 per-version tables the client loads, from local vanilla data.

The 26.3 tables come out of Horizon's Java exporters run against the pinned
server jar. That jar is deobfuscated; the 1.21.11 server jar is not, and the
26.3 exporters are not compiled against it (PLAN-1.21.11-native.md). This dev
tool reads what the 1.21.11 data generator already reported (`--reports`) and
the block models in the prepared resource root's `assets/`, and writes the
same file names the loader expects:

  gameplay-facts.json      per-state facts, in registry order
  block-behaviours.json    block class chains and per-state support flags
  movement-properties.nbt  per-block friction/speed/jump/bounce
  cached-collision.nbt     per-state collision shape (model geometry; full cube / empty kept canonical)
  attributes.json          the entity attribute registry and player bases

For structure generation, also export worldgen/blocks/structure-blocks.json
with export_1211_block_physics.py --structure-output.
After preparing the root, run export_1211_brewing.py with the remapped server
jar and its libraries to add the built-in brewery recipes and item command
component IDs.

Geometry and gameplay values are approximated from the reports and models:
only the values needed to load a world and draw it are derived, and the
output says so in its own way (no invented registry ids). It never reads the
26.3 folder. Nothing here is committed (writes under .local/).

Usage:
  python tools/gen_1211_tables.py \
      --reports .local/1.21.11-datagen/server-reports/reports \
      --root .local/horizon-client/1.21.11
"""

import argparse
import json
import shutil
import struct
from pathlib import Path


def behaviour_state(is_full, solid, physics, *, air, fluid=None):
    flags = int(solid) | (int(air) << 1)
    row = [63 if is_full else 0, flags]
    if fluid is not None or "signal_source" in physics:
        row.extend(fluid or (0, 0, False))
    if "signal_source" in physics:
        if physics["signal_source"]:
            row[1] |= 1 << 3
        row.extend([physics["weak"], physics["strong"]])
    return row


def seagrass_fluid_state(name, properties):
    # Fluid IDs in registry order are flowing_water = 1 and water = 2.
    if name in ("minecraft:seagrass", "minecraft:tall_seagrass"):
        return 2, 8, False
    if name == "minecraft:water":
        level = int(properties["level"])
        if level == 0:
            return 2, 8, False
        return 1, 8 if level >= 8 else 8 - level, level >= 8
    return None


def state_emission(kind, name, properties):
    """Vanilla light emission of one state, as `getLightEmission` reads it.

    `LightBlock` keeps its level in `level` (0..15), not in a table; every
    other block comes from `EMISSION` by name. The server report has no
    emission at all.
    """
    if kind == "minecraft:light":
        try:
            return int(properties.get("level", "0"))
        except (TypeError, ValueError):
            return 0
    for suffix, value in EMISSION.items():
        if name == suffix or name.endswith(":" + suffix.split(":", 1)[1]):
            return value
    return 0


def preserved_map_colors(path, state_count):
    """Map colors per state id from a `gameplay-facts.json` a proper export already wrote.

    The server's own report (`blocks.json`) carries no MapColor, so this dev
    tool cannot read one from the reports. `horizon-prepare` runs
    `VanillaGameplayFactsExporter`, which does emit `map_color` through
    `BlockState.getMapColor`; re-running this tool over such a prepared root
    must keep those colors instead of dropping every block to a blank map.
    A missing file, a bad shape or a null color leaves that state `None`.
    """
    try:
        facts = json.loads(path.read_text(encoding="utf-8"))["states"]
    except (OSError, ValueError, KeyError, TypeError):
        return [None] * state_count
    colors = [None] * state_count
    for entry in facts:
        index = entry.get("id")
        if isinstance(index, int) and 0 <= index < state_count:
            color = entry.get("map_color")
            if isinstance(color, int) and color != 0:
                colors[index] = color
    return colors


def legacy_noise(parameters):
    doc = dict(parameters)
    doc["base_octave"] = doc.pop("firstOctave")
    amplitudes = doc.pop("amplitudes")
    doc["amplitude_modifiers"] = amplitudes
    doc["octave_count"] = len(amplitudes)
    # 1.21.11 scales by the span of nonzero octaves.
    doc["normalize"] = "legacy"
    return doc


def feature_definition(doc):
    """Adapt legacy feature/provider JSON to the engine's bundle representation."""
    if isinstance(doc, list):
        return [feature_definition(value) for value in doc]
    if not isinstance(doc, dict):
        return doc
    result = {key: feature_definition(value) for key, value in doc.items()}
    config = result.get("config")
    if "type" in result and isinstance(config, dict):
        result = {"type": result["type"], **config}
    provider_types = {
        "minecraft:simple_state_provider": "minecraft:simple",
        "minecraft:weighted_state_provider": "minecraft:weighted",
        "minecraft:rotated_block_provider": "minecraft:rotated",
        "minecraft:randomized_int_state_provider": "minecraft:randomized_int",
    }
    kind = result.get("type")
    if kind == "minecraft:random_offset":
        horizontal = result["xz_spread"]
        return {"type": "minecraft:offset", "x": horizontal, "y": result["y_spread"], "z": horizontal}
    if kind in provider_types:
        result["type"] = provider_types[kind]
    if kind in (
        "minecraft:noise_provider",
        "minecraft:noise_threshold_provider",
        "minecraft:dual_noise_provider",
    ):
        result["type"] = kind.removesuffix("_provider")
        result["noise"] = legacy_noise(result["noise"])
        if kind == "minecraft:dual_noise_provider":
            result["slow_noise"] = legacy_noise(result["slow_noise"])
    if kind == "minecraft:disk":
        provider = result.get("state_provider")
        if isinstance(provider, dict) and "type" not in provider and "rules" in provider:
            # 1.21.11 embeds RuleBasedBlockStateProvider without a type tag.
            result["state_provider"] = {"type": "minecraft:rule_based", **provider}
    if kind == "minecraft:forest_rock":
        # BlockBlobFeature in 1.21.11 searches down for non-air dirt or overworld stone.
        result["type"] = "minecraft:block_blob"
        result["can_place_on"] = {"type": "minecraft:all_of", "predicates": [
            {"type": "minecraft:not", "predicate": {
                "type": "minecraft:matching_blocks",
                "blocks": ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"],
            }},
            {"type": "minecraft:any_of", "predicates": [
                {"type": "minecraft:matching_block_tag", "tag": "minecraft:dirt"},
                {"type": "minecraft:matching_block_tag", "tag": "minecraft:base_stone_overworld"},
            ]},
        ]}
    if kind == "minecraft:ice_spike":
        return {
            "type": "minecraft:spike",
            "state": "minecraft:packed_ice",
            "can_place_on": {"type": "minecraft:matching_blocks", "blocks": "minecraft:snow_block"},
            "can_replace": {"type": "minecraft:any_of", "predicates": [
                {"type": "minecraft:matching_block_tag", "tag": "minecraft:dirt"},
                {"type": "minecraft:matching_blocks", "blocks": ["minecraft:snow_block", "minecraft:ice"]},
            ]},
        }
    if kind == "minecraft:pointed_dripstone":
        result["type"] = "minecraft:speleothem"
        result["base_block"] = "minecraft:dripstone_block"
        result["pointed_block"] = "minecraft:pointed_dripstone"
        result["replaceable_blocks"] = "#minecraft:dripstone_replaceable_blocks"
        result["chance_of_taller_generation"] = result.pop("chance_of_taller_dripstone")
    if kind == "minecraft:root_system":
        # The legacy feature only tests the tree's vertical column.
        result["level_test_distance"] = 0
        result["max_level_deviation"] = 0
        result["stop_at_surface"] = False
    if kind == "minecraft:lake":
        # LakeFeature.place in 1.21.11 starts its grid at origin.below(4).
        # The shared feature centers its grid horizontally. Offset its input
        # with constants so the legacy grid and random stream stay the same.
        result["can_place_feature"] = {"type": "minecraft:true"}
        result["can_replace_with_air_or_fluid"] = {"type": "minecraft:not", "predicate": {
            "type": "minecraft:matching_block_tag", "tag": "minecraft:features_cannot_replace",
        }}
        result["can_replace_with_barrier"] = {"type": "minecraft:not", "predicate": {
            "type": "minecraft:matching_block_tag", "tag": "minecraft:lava_pool_stone_cannot_replace",
        }}
        return {"type": "minecraft:sequence", "features": [{
            "feature": result,
            "placement": [{"type": "minecraft:offset", "x": 8, "y": 0, "z": 8}],
        }]}
    if kind in ("minecraft:huge_red_mushroom", "minecraft:huge_brown_mushroom"):
        # AbstractHugeMushroomFeature.isValidPosition checks the block below.
        result["can_place_on"] = {"type": "minecraft:any_of", "predicates": [
            {"type": "minecraft:matching_block_tag", "tag": "minecraft:dirt"},
            {"type": "minecraft:matching_block_tag", "tag": "minecraft:mushroom_grow_block"},
        ]}
    if kind == "minecraft:tree" and "dirt_provider" in result:
        dirt = result.pop("dirt_provider")
        if not result.pop("force_dirt", False):
            # TrunkPlacer.setDirtAt preserves dirt-tagged soil except grass and mycelium.
            replace_soil = {"type": "minecraft:any_of", "predicates": [
                {"type": "minecraft:not", "predicate": {
                    "type": "minecraft:matching_block_tag", "tag": "minecraft:dirt",
                }},
                {"type": "minecraft:matching_blocks", "blocks": [
                    "minecraft:grass_block", "minecraft:mycelium",
                ]},
            ]}
            dirt = {"type": "minecraft:rule_based", "rules": [
                {"if_true": replace_soil, "then": dirt},
            ]}
        result["below_trunk_provider"] = dirt
    if kind == "minecraft:spring_feature" and isinstance(result.get("state"), dict):
        state = result["state"]
        if "Name" in state:
            result["state"] = {"id": state["Name"]}
            if "Properties" in state:
                result["state"]["properties"] = state["Properties"]
    return result


DATA_VERSION = 4671

# SoundType per block of 1.21.11 (SoundType.java): (volume, pitch, the five
# events break, step, place, hit, fall).  These are sounds.json event names,
# not files.  A block whose Properties names no SoundType keeps STONE.
SOUND_TYPES = {
    "AMETHYST": (1.0, 1.0, ["block.amethyst_block.break", "block.amethyst_block.step", "block.amethyst_block.place", "block.amethyst_block.hit", "block.amethyst_block.fall"]),
    "AMETHYST_CLUSTER": (1.0, 1.0, ["block.amethyst_cluster.break", "block.amethyst_cluster.step", "block.amethyst_cluster.place", "block.amethyst_cluster.hit", "block.amethyst_cluster.fall"]),
    "ANCIENT_DEBRIS": (1.0, 1.0, ["block.ancient_debris.break", "block.ancient_debris.step", "block.ancient_debris.place", "block.ancient_debris.hit", "block.ancient_debris.fall"]),
    "ANVIL": (0.3, 1.0, ["block.anvil.break", "block.anvil.step", "block.anvil.place", "block.anvil.hit", "block.anvil.fall"]),
    "AZALEA": (1.0, 1.0, ["block.azalea.break", "block.azalea.step", "block.azalea.place", "block.azalea.hit", "block.azalea.fall"]),
    "AZALEA_LEAVES": (1.0, 1.0, ["block.azalea_leaves.break", "block.azalea_leaves.step", "block.azalea_leaves.place", "block.azalea_leaves.hit", "block.azalea_leaves.fall"]),
    "BAMBOO": (1.0, 1.0, ["block.bamboo.break", "block.bamboo.step", "block.bamboo.place", "block.bamboo.hit", "block.bamboo.fall"]),
    "BAMBOO_SAPLING": (1.0, 1.0, ["block.bamboo_sapling.break", "block.bamboo.step", "block.bamboo_sapling.place", "block.bamboo_sapling.hit", "block.bamboo.fall"]),
    "BAMBOO_WOOD": (1.0, 1.0, ["block.bamboo_wood.break", "block.bamboo_wood.step", "block.bamboo_wood.place", "block.bamboo_wood.hit", "block.bamboo_wood.fall"]),
    "BAMBOO_WOOD_HANGING_SIGN": (1.0, 1.0, ["block.bamboo_wood_hanging_sign.break", "block.bamboo_wood_hanging_sign.step", "block.bamboo_wood_hanging_sign.place", "block.bamboo_wood_hanging_sign.hit", "block.bamboo_wood_hanging_sign.fall"]),
    "BASALT": (1.0, 1.0, ["block.basalt.break", "block.basalt.step", "block.basalt.place", "block.basalt.hit", "block.basalt.fall"]),
    "BIG_DRIPLEAF": (1.0, 1.0, ["block.big_dripleaf.break", "block.big_dripleaf.step", "block.big_dripleaf.place", "block.big_dripleaf.hit", "block.big_dripleaf.fall"]),
    "BONE_BLOCK": (1.0, 1.0, ["block.bone_block.break", "block.bone_block.step", "block.bone_block.place", "block.bone_block.hit", "block.bone_block.fall"]),
    "CACTUS_FLOWER": (1.0, 1.0, ["block.cactus_flower.break", "intentionally_empty", "block.cactus_flower.place", "intentionally_empty", "intentionally_empty"]),
    "CALCITE": (1.0, 1.0, ["block.calcite.break", "block.calcite.step", "block.calcite.place", "block.calcite.hit", "block.calcite.fall"]),
    "CANDLE": (1.0, 1.0, ["block.candle.break", "block.candle.step", "block.candle.place", "block.candle.hit", "block.candle.fall"]),
    "CAVE_VINES": (1.0, 1.0, ["block.cave_vines.break", "block.cave_vines.step", "block.cave_vines.place", "block.cave_vines.hit", "block.cave_vines.fall"]),
    "CHAIN": (1.0, 1.0, ["block.chain.break", "block.chain.step", "block.chain.place", "block.chain.hit", "block.chain.fall"]),
    "CHERRY_LEAVES": (1.0, 1.0, ["block.cherry_leaves.break", "block.cherry_leaves.step", "block.cherry_leaves.place", "block.cherry_leaves.hit", "block.cherry_leaves.fall"]),
    "CHERRY_SAPLING": (1.0, 1.0, ["block.cherry_sapling.break", "block.cherry_sapling.step", "block.cherry_sapling.place", "block.cherry_sapling.hit", "block.cherry_sapling.fall"]),
    "CHERRY_WOOD": (1.0, 1.0, ["block.cherry_wood.break", "block.cherry_wood.step", "block.cherry_wood.place", "block.cherry_wood.hit", "block.cherry_wood.fall"]),
    "CHERRY_WOOD_HANGING_SIGN": (1.0, 1.0, ["block.cherry_wood_hanging_sign.break", "block.cherry_wood_hanging_sign.step", "block.cherry_wood_hanging_sign.place", "block.cherry_wood_hanging_sign.hit", "block.cherry_wood_hanging_sign.fall"]),
    "CHISELED_BOOKSHELF": (1.0, 1.0, ["block.chiseled_bookshelf.break", "block.chiseled_bookshelf.step", "block.chiseled_bookshelf.place", "block.chiseled_bookshelf.hit", "block.chiseled_bookshelf.fall"]),
    "COBWEB": (1.0, 1.0, ["block.cobweb.break", "block.cobweb.step", "block.cobweb.place", "block.cobweb.hit", "block.cobweb.fall"]),
    "COPPER": (1.0, 1.0, ["block.copper.break", "block.copper.step", "block.copper.place", "block.copper.hit", "block.copper.fall"]),
    "COPPER_BULB": (1.0, 1.0, ["block.copper_bulb.break", "block.copper_bulb.step", "block.copper_bulb.place", "block.copper_bulb.hit", "block.copper_bulb.fall"]),
    "COPPER_GOLEM_STATUE": (1.0, 1.0, ["block.copper_golem_statue.break", "block.copper_golem_statue.step", "block.copper_golem_statue.place", "block.copper_golem_statue.hit", "block.copper_golem_statue.fall"]),
    "COPPER_GRATE": (1.0, 1.0, ["block.copper_grate.break", "block.copper_grate.step", "block.copper_grate.place", "block.copper_grate.hit", "block.copper_grate.fall"]),
    "CORAL_BLOCK": (1.0, 1.0, ["block.coral_block.break", "block.coral_block.step", "block.coral_block.place", "block.coral_block.hit", "block.coral_block.fall"]),
    "CREAKING_HEART": (1.0, 1.0, ["block.creaking_heart.break", "block.creaking_heart.step", "block.creaking_heart.place", "block.creaking_heart.hit", "block.creaking_heart.fall"]),
    "CROP": (1.0, 1.0, ["block.crop.break", "block.grass.step", "item.crop.plant", "block.grass.hit", "block.grass.fall"]),
    "DECORATED_POT": (1.0, 1.0, ["block.decorated_pot.break", "block.decorated_pot.step", "block.decorated_pot.place", "block.decorated_pot.hit", "block.decorated_pot.fall"]),
    "DECORATED_POT_CRACKED": (1.0, 1.0, ["block.decorated_pot.shatter", "block.decorated_pot.step", "block.decorated_pot.place", "block.decorated_pot.hit", "block.decorated_pot.fall"]),
    "DEEPSLATE": (1.0, 1.0, ["block.deepslate.break", "block.deepslate.step", "block.deepslate.place", "block.deepslate.hit", "block.deepslate.fall"]),
    "DEEPSLATE_BRICKS": (1.0, 1.0, ["block.deepslate_bricks.break", "block.deepslate_bricks.step", "block.deepslate_bricks.place", "block.deepslate_bricks.hit", "block.deepslate_bricks.fall"]),
    "DEEPSLATE_TILES": (1.0, 1.0, ["block.deepslate_tiles.break", "block.deepslate_tiles.step", "block.deepslate_tiles.place", "block.deepslate_tiles.hit", "block.deepslate_tiles.fall"]),
    "DRIED_GHAST": (1.0, 1.0, ["block.dried_ghast.break", "block.dried_ghast.step", "intentionally_empty", "intentionally_empty", "block.dried_ghast.fall"]),
    "DRIPSTONE_BLOCK": (1.0, 1.0, ["block.dripstone_block.break", "block.dripstone_block.step", "block.dripstone_block.place", "block.dripstone_block.hit", "block.dripstone_block.fall"]),
    "EMPTY": (1.0, 1.0, ["intentionally_empty", "intentionally_empty", "intentionally_empty", "intentionally_empty", "intentionally_empty"]),
    "FLOWERING_AZALEA": (1.0, 1.0, ["block.flowering_azalea.break", "block.flowering_azalea.step", "block.flowering_azalea.place", "block.flowering_azalea.hit", "block.flowering_azalea.fall"]),
    "FROGLIGHT": (1.0, 1.0, ["block.froglight.break", "block.froglight.step", "block.froglight.place", "block.froglight.hit", "block.froglight.fall"]),
    "FROGSPAWN": (1.0, 1.0, ["block.frogspawn.break", "block.frogspawn.step", "block.frogspawn.place", "block.frogspawn.hit", "block.frogspawn.fall"]),
    "FUNGUS": (1.0, 1.0, ["block.fungus.break", "block.fungus.step", "block.fungus.place", "block.fungus.hit", "block.fungus.fall"]),
    "GILDED_BLACKSTONE": (1.0, 1.0, ["block.gilded_blackstone.break", "block.gilded_blackstone.step", "block.gilded_blackstone.place", "block.gilded_blackstone.hit", "block.gilded_blackstone.fall"]),
    "GLASS": (1.0, 1.0, ["block.glass.break", "block.glass.step", "block.glass.place", "block.glass.hit", "block.glass.fall"]),
    "GLOW_LICHEN": (1.0, 1.0, ["block.grass.break", "block.vine.step", "block.grass.place", "block.grass.hit", "block.grass.fall"]),
    "GRASS": (1.0, 1.0, ["block.grass.break", "block.grass.step", "block.grass.place", "block.grass.hit", "block.grass.fall"]),
    "GRAVEL": (1.0, 1.0, ["block.gravel.break", "block.gravel.step", "block.gravel.place", "block.gravel.hit", "block.gravel.fall"]),
    "HANGING_ROOTS": (1.0, 1.0, ["block.hanging_roots.break", "block.hanging_roots.step", "block.hanging_roots.place", "block.hanging_roots.hit", "block.hanging_roots.fall"]),
    "HANGING_SIGN": (1.0, 1.0, ["block.hanging_sign.break", "block.hanging_sign.step", "block.hanging_sign.place", "block.hanging_sign.hit", "block.hanging_sign.fall"]),
    "HARD_CROP": (1.0, 1.0, ["block.wood.break", "block.wood.step", "item.crop.plant", "block.wood.hit", "block.wood.fall"]),
    "HEAVY_CORE": (1.0, 1.0, ["block.heavy_core.break", "block.heavy_core.step", "block.heavy_core.place", "block.heavy_core.hit", "block.heavy_core.fall"]),
    "HONEY_BLOCK": (1.0, 1.0, ["block.honey_block.break", "block.honey_block.step", "block.honey_block.place", "block.honey_block.hit", "block.honey_block.fall"]),
    "IRON": (1.0, 1.0, ["block.iron.break", "block.iron.step", "block.iron.place", "block.iron.hit", "block.iron.fall"]),
    "LADDER": (1.0, 1.0, ["block.ladder.break", "block.ladder.step", "block.ladder.place", "block.ladder.hit", "block.ladder.fall"]),
    "LANTERN": (1.0, 1.0, ["block.lantern.break", "block.lantern.step", "block.lantern.place", "block.lantern.hit", "block.lantern.fall"]),
    "LARGE_AMETHYST_BUD": (1.0, 1.0, ["block.large_amethyst_bud.break", "block.amethyst_cluster.step", "block.large_amethyst_bud.place", "block.amethyst_cluster.hit", "block.amethyst_cluster.fall"]),
    "LEAF_LITTER": (1.0, 1.0, ["block.leaf_litter.break", "block.leaf_litter.step", "block.leaf_litter.place", "block.leaf_litter.hit", "block.leaf_litter.fall"]),
    "LILY_PAD": (1.0, 1.0, ["block.big_dripleaf.break", "block.big_dripleaf.step", "block.lily_pad.place", "block.big_dripleaf.hit", "block.big_dripleaf.fall"]),
    "LODESTONE": (1.0, 1.0, ["block.lodestone.break", "block.lodestone.step", "block.lodestone.place", "block.lodestone.hit", "block.lodestone.fall"]),
    "MANGROVE_ROOTS": (1.0, 1.0, ["block.mangrove_roots.break", "block.mangrove_roots.step", "block.mangrove_roots.place", "block.mangrove_roots.hit", "block.mangrove_roots.fall"]),
    "MEDIUM_AMETHYST_BUD": (1.0, 1.0, ["block.medium_amethyst_bud.break", "block.amethyst_cluster.step", "block.medium_amethyst_bud.place", "block.amethyst_cluster.hit", "block.amethyst_cluster.fall"]),
    "METAL": (1.0, 1.5, ["block.metal.break", "block.metal.step", "block.metal.place", "block.metal.hit", "block.metal.fall"]),
    "MOSS": (1.0, 1.0, ["block.moss.break", "block.moss.step", "block.moss.place", "block.moss.hit", "block.moss.fall"]),
    "MOSS_CARPET": (1.0, 1.0, ["block.moss_carpet.break", "block.moss_carpet.step", "block.moss_carpet.place", "block.moss_carpet.hit", "block.moss_carpet.fall"]),
    "MUD": (1.0, 1.0, ["block.mud.break", "block.mud.step", "block.mud.place", "block.mud.hit", "block.mud.fall"]),
    "MUDDY_MANGROVE_ROOTS": (1.0, 1.0, ["block.muddy_mangrove_roots.break", "block.muddy_mangrove_roots.step", "block.muddy_mangrove_roots.place", "block.muddy_mangrove_roots.hit", "block.muddy_mangrove_roots.fall"]),
    "MUD_BRICKS": (1.0, 1.0, ["block.mud_bricks.break", "block.mud_bricks.step", "block.mud_bricks.place", "block.mud_bricks.hit", "block.mud_bricks.fall"]),
    "NETHERITE_BLOCK": (1.0, 1.0, ["block.netherite_block.break", "block.netherite_block.step", "block.netherite_block.place", "block.netherite_block.hit", "block.netherite_block.fall"]),
    "NETHERRACK": (1.0, 1.0, ["block.netherrack.break", "block.netherrack.step", "block.netherrack.place", "block.netherrack.hit", "block.netherrack.fall"]),
    "NETHER_BRICKS": (1.0, 1.0, ["block.nether_bricks.break", "block.nether_bricks.step", "block.nether_bricks.place", "block.nether_bricks.hit", "block.nether_bricks.fall"]),
    "NETHER_GOLD_ORE": (1.0, 1.0, ["block.nether_gold_ore.break", "block.nether_gold_ore.step", "block.nether_gold_ore.place", "block.nether_gold_ore.hit", "block.nether_gold_ore.fall"]),
    "NETHER_ORE": (1.0, 1.0, ["block.nether_ore.break", "block.nether_ore.step", "block.nether_ore.place", "block.nether_ore.hit", "block.nether_ore.fall"]),
    "NETHER_SPROUTS": (1.0, 1.0, ["block.nether_sprouts.break", "block.nether_sprouts.step", "block.nether_sprouts.place", "block.nether_sprouts.hit", "block.nether_sprouts.fall"]),
    "NETHER_WART": (1.0, 1.0, ["block.nether_wart.break", "block.stone.step", "item.nether_wart.plant", "block.stone.hit", "block.stone.fall"]),
    "NETHER_WOOD": (1.0, 1.0, ["block.nether_wood.break", "block.nether_wood.step", "block.nether_wood.place", "block.nether_wood.hit", "block.nether_wood.fall"]),
    "NETHER_WOOD_HANGING_SIGN": (1.0, 1.0, ["block.nether_wood_hanging_sign.break", "block.nether_wood_hanging_sign.step", "block.nether_wood_hanging_sign.place", "block.nether_wood_hanging_sign.hit", "block.nether_wood_hanging_sign.fall"]),
    "NYLIUM": (1.0, 1.0, ["block.nylium.break", "block.nylium.step", "block.nylium.place", "block.nylium.hit", "block.nylium.fall"]),
    "PACKED_MUD": (1.0, 1.0, ["block.packed_mud.break", "block.packed_mud.step", "block.packed_mud.place", "block.packed_mud.hit", "block.packed_mud.fall"]),
    "PINK_PETALS": (1.0, 1.0, ["block.pink_petals.break", "block.pink_petals.step", "block.pink_petals.place", "block.pink_petals.hit", "block.pink_petals.fall"]),
    "POINTED_DRIPSTONE": (1.0, 1.0, ["block.pointed_dripstone.break", "block.pointed_dripstone.step", "block.pointed_dripstone.place", "block.pointed_dripstone.hit", "block.pointed_dripstone.fall"]),
    "POLISHED_DEEPSLATE": (1.0, 1.0, ["block.polished_deepslate.break", "block.polished_deepslate.step", "block.polished_deepslate.place", "block.polished_deepslate.hit", "block.polished_deepslate.fall"]),
    "POLISHED_TUFF": (1.0, 1.0, ["block.polished_tuff.break", "block.polished_tuff.step", "block.polished_tuff.place", "block.polished_tuff.hit", "block.polished_tuff.fall"]),
    "POWDER_SNOW": (1.0, 1.0, ["block.powder_snow.break", "block.powder_snow.step", "block.powder_snow.place", "block.powder_snow.hit", "block.powder_snow.fall"]),
    "RESIN": (1.0, 1.0, ["block.resin.break", "block.resin.step", "block.resin.place", "intentionally_empty", "block.resin.fall"]),
    "RESIN_BRICKS": (1.0, 1.0, ["block.resin_bricks.break", "block.resin_bricks.step", "block.resin_bricks.place", "block.resin_bricks.hit", "block.resin_bricks.fall"]),
    "ROOTED_DIRT": (1.0, 1.0, ["block.rooted_dirt.break", "block.rooted_dirt.step", "block.rooted_dirt.place", "block.rooted_dirt.hit", "block.rooted_dirt.fall"]),
    "ROOTS": (1.0, 1.0, ["block.roots.break", "block.roots.step", "block.roots.place", "block.roots.hit", "block.roots.fall"]),
    "SAND": (1.0, 1.0, ["block.sand.break", "block.sand.step", "block.sand.place", "block.sand.hit", "block.sand.fall"]),
    "SCAFFOLDING": (1.0, 1.0, ["block.scaffolding.break", "block.scaffolding.step", "block.scaffolding.place", "block.scaffolding.hit", "block.scaffolding.fall"]),
    "SCULK": (1.0, 1.0, ["block.sculk.break", "block.sculk.step", "block.sculk.place", "block.sculk.hit", "block.sculk.fall"]),
    "SCULK_CATALYST": (1.0, 1.0, ["block.sculk_catalyst.break", "block.sculk_catalyst.step", "block.sculk_catalyst.place", "block.sculk_catalyst.hit", "block.sculk_catalyst.fall"]),
    "SCULK_SENSOR": (1.0, 1.0, ["block.sculk_sensor.break", "block.sculk_sensor.step", "block.sculk_sensor.place", "block.sculk_sensor.hit", "block.sculk_sensor.fall"]),
    "SCULK_SHRIEKER": (1.0, 1.0, ["block.sculk_shrieker.break", "block.sculk_shrieker.step", "block.sculk_shrieker.place", "block.sculk_shrieker.hit", "block.sculk_shrieker.fall"]),
    "SCULK_VEIN": (1.0, 1.0, ["block.sculk_vein.break", "block.sculk_vein.step", "block.sculk_vein.place", "block.sculk_vein.hit", "block.sculk_vein.fall"]),
    "SHELF": (1.0, 1.0, ["block.shelf.break", "block.shelf.step", "block.shelf.place", "block.shelf.hit", "block.shelf.fall"]),
    "SHROOMLIGHT": (1.0, 1.0, ["block.shroomlight.break", "block.shroomlight.step", "block.shroomlight.place", "block.shroomlight.hit", "block.shroomlight.fall"]),
    "SLIME_BLOCK": (1.0, 1.0, ["block.slime_block.break", "block.slime_block.step", "block.slime_block.place", "block.slime_block.hit", "block.slime_block.fall"]),
    "SMALL_AMETHYST_BUD": (1.0, 1.0, ["block.small_amethyst_bud.break", "block.amethyst_cluster.step", "block.small_amethyst_bud.place", "block.amethyst_cluster.hit", "block.amethyst_cluster.fall"]),
    "SMALL_DRIPLEAF": (1.0, 1.0, ["block.small_dripleaf.break", "block.small_dripleaf.step", "block.small_dripleaf.place", "block.small_dripleaf.hit", "block.small_dripleaf.fall"]),
    "SNOW": (1.0, 1.0, ["block.snow.break", "block.snow.step", "block.snow.place", "block.snow.hit", "block.snow.fall"]),
    "SOUL_SAND": (1.0, 1.0, ["block.soul_sand.break", "block.soul_sand.step", "block.soul_sand.place", "block.soul_sand.hit", "block.soul_sand.fall"]),
    "SOUL_SOIL": (1.0, 1.0, ["block.soul_soil.break", "block.soul_soil.step", "block.soul_soil.place", "block.soul_soil.hit", "block.soul_soil.fall"]),
    "SPAWNER": (1.0, 1.0, ["block.spawner.break", "block.spawner.step", "block.spawner.place", "block.spawner.hit", "block.spawner.fall"]),
    "SPONGE": (1.0, 1.0, ["block.sponge.break", "block.sponge.step", "block.sponge.place", "block.sponge.hit", "block.sponge.fall"]),
    "SPORE_BLOSSOM": (1.0, 1.0, ["block.spore_blossom.break", "block.spore_blossom.step", "block.spore_blossom.place", "block.spore_blossom.hit", "block.spore_blossom.fall"]),
    "STEM": (1.0, 1.0, ["block.stem.break", "block.stem.step", "block.stem.place", "block.stem.hit", "block.stem.fall"]),
    "STONE": (1.0, 1.0, ["block.stone.break", "block.stone.step", "block.stone.place", "block.stone.hit", "block.stone.fall"]),
    "SUSPICIOUS_GRAVEL": (1.0, 1.0, ["block.suspicious_gravel.break", "block.suspicious_gravel.step", "block.suspicious_gravel.place", "block.suspicious_gravel.hit", "block.suspicious_gravel.fall"]),
    "SUSPICIOUS_SAND": (1.0, 1.0, ["block.suspicious_sand.break", "block.suspicious_sand.step", "block.suspicious_sand.place", "block.suspicious_sand.hit", "block.suspicious_sand.fall"]),
    "SWEET_BERRY_BUSH": (1.0, 1.0, ["block.sweet_berry_bush.break", "block.grass.step", "block.sweet_berry_bush.place", "block.grass.hit", "block.grass.fall"]),
    "TRIAL_SPAWNER": (1.0, 1.0, ["block.trial_spawner.break", "block.trial_spawner.step", "block.trial_spawner.place", "block.trial_spawner.hit", "block.trial_spawner.fall"]),
    "TUFF": (1.0, 1.0, ["block.tuff.break", "block.tuff.step", "block.tuff.place", "block.tuff.hit", "block.tuff.fall"]),
    "TUFF_BRICKS": (1.0, 1.0, ["block.tuff_bricks.break", "block.tuff_bricks.step", "block.tuff_bricks.place", "block.tuff_bricks.hit", "block.tuff_bricks.fall"]),
    "TWISTING_VINES": (1.0, 0.5, ["block.weeping_vines.break", "block.weeping_vines.step", "block.weeping_vines.place", "block.weeping_vines.hit", "block.weeping_vines.fall"]),
    "VAULT": (1.0, 1.0, ["block.vault.break", "block.vault.step", "block.vault.place", "block.vault.hit", "block.vault.fall"]),
    "VINE": (1.0, 1.0, ["block.vine.break", "block.vine.step", "block.vine.place", "block.vine.hit", "block.vine.fall"]),
    "WART_BLOCK": (1.0, 1.0, ["block.wart_block.break", "block.wart_block.step", "block.wart_block.place", "block.wart_block.hit", "block.wart_block.fall"]),
    "WEEPING_VINES": (1.0, 1.0, ["block.weeping_vines.break", "block.weeping_vines.step", "block.weeping_vines.place", "block.weeping_vines.hit", "block.weeping_vines.fall"]),
    "WET_GRASS": (1.0, 1.0, ["block.wet_grass.break", "block.wet_grass.step", "block.wet_grass.place", "block.wet_grass.hit", "block.wet_grass.fall"]),
    "WET_SPONGE": (1.0, 1.0, ["block.wet_sponge.break", "block.wet_sponge.step", "block.wet_sponge.place", "block.wet_sponge.hit", "block.wet_sponge.fall"]),
    "WOOD": (1.0, 1.0, ["block.wood.break", "block.wood.step", "block.wood.place", "block.wood.hit", "block.wood.fall"]),
    "WOOL": (1.0, 1.0, ["block.wool.break", "block.wool.step", "block.wool.place", "block.wool.hit", "block.wool.fall"]),
}
# Blocks by the SoundType they name (Blocks.java); every other block is STONE.
SOUND_BLOCKS = {
    'AMETHYST': 'amethyst_block budding_amethyst',
    'AMETHYST_CLUSTER': 'amethyst_cluster',
    'ANCIENT_DEBRIS': 'ancient_debris',
    'ANVIL': 'anvil bell chipped_anvil damaged_anvil',
    'AZALEA': 'azalea',
    'AZALEA_LEAVES': 'azalea_leaves flowering_azalea_leaves',
    'BAMBOO': 'bamboo',
    'BAMBOO_SAPLING': 'bamboo_sapling',
    'BAMBOO_WOOD': 'bamboo_block bamboo_fence bamboo_mosaic bamboo_mosaic_slab bamboo_planks bamboo_slab stripped_bamboo_block',
    'BAMBOO_WOOD_HANGING_SIGN': '',
    'BASALT': 'basalt polished_basalt',
    'BIG_DRIPLEAF': 'big_dripleaf big_dripleaf_stem',
    'BONE_BLOCK': 'bone_block',
    'CACTUS_FLOWER': 'cactus_flower',
    'CALCITE': 'calcite',
    'CANDLE': '',
    'CAVE_VINES': 'cave_vines cave_vines_plant',
    'CHAIN': 'iron_chain',
    'CHERRY_LEAVES': 'cherry_leaves',
    'CHERRY_SAPLING': 'cherry_sapling',
    'CHERRY_WOOD': 'cherry_fence cherry_log cherry_planks cherry_slab cherry_wood stripped_cherry_log stripped_cherry_wood',
    'CHERRY_WOOD_HANGING_SIGN': '',
    'CHISELED_BOOKSHELF': 'chiseled_bookshelf',
    'COBWEB': 'cobweb',
    'COPPER': 'copper_block copper_chest lightning_rod',
    'COPPER_BULB': 'copper_bulb',
    'COPPER_GOLEM_STATUE': 'copper_golem_statue',
    'COPPER_GRATE': 'copper_grate',
    'CORAL_BLOCK': 'brain_coral_block bubble_coral_block fire_coral_block honeycomb_block horn_coral_block tube_coral_block',
    'CREAKING_HEART': 'creaking_heart',
    'CROP': 'beetroots carrots pitcher_crop pitcher_plant potatoes torchflower_crop wheat',
    'DECORATED_POT': '',
    'DECORATED_POT_CRACKED': '',
    'DEEPSLATE': 'deepslate deepslate_coal_ore deepslate_copper_ore deepslate_diamond_ore deepslate_emerald_ore deepslate_gold_ore deepslate_iron_ore deepslate_lapis_ore deepslate_redstone_ore infested_deepslate reinforced_deepslate',
    'DEEPSLATE_BRICKS': 'chiseled_deepslate deepslate_bricks',
    'DEEPSLATE_TILES': 'deepslate_tiles',
    'DRIED_GHAST': 'dried_ghast',
    'DRIPSTONE_BLOCK': 'dripstone_block',
    'EMPTY': 'bubble_column lava water',
    'FLOWERING_AZALEA': 'flowering_azalea',
    'FROGLIGHT': 'ochre_froglight pearlescent_froglight verdant_froglight',
    'FROGSPAWN': 'frogspawn',
    'FUNGUS': 'crimson_fungus warped_fungus',
    'GILDED_BLACKSTONE': 'gilded_blackstone',
    'GLASS': 'black_stained_glass_pane blue_ice blue_stained_glass_pane brown_stained_glass_pane cyan_stained_glass_pane end_portal_frame frosted_ice glass glass_pane glowstone gray_stained_glass_pane green_stained_glass_pane ice light_blue_stained_glass_pane light_gray_stained_glass_pane lime_stained_glass_pane magenta_stained_glass_pane nether_portal orange_stained_glass_pane packed_ice pink_stained_glass_pane purple_stained_glass_pane red_stained_glass_pane redstone_lamp sea_lantern white_stained_glass_pane yellow_stained_glass_pane',
    'GLOW_LICHEN': 'glow_lichen',
    'GRASS': 'acacia_leaves acacia_sapling allium azure_bluet birch_leaves birch_sapling blue_orchid brown_mushroom bush closed_eyeblossom cornflower dandelion dark_oak_leaves dark_oak_sapling dead_bush dirt_path dried_kelp_block fern grass_block hay_block jungle_leaves jungle_sapling large_fern lilac lily_of_the_valley mangrove_leaves mangrove_propagule mycelium oak_leaves oak_sapling open_eyeblossom orange_tulip oxeye_daisy pale_oak_leaves pale_oak_sapling peony pink_tulip poppy red_mushroom red_tulip rose_bush short_dry_grass short_grass spruce_leaves spruce_sapling sugar_cane sunflower tall_dry_grass tall_grass target tnt torchflower white_tulip wither_rose',
    'GRAVEL': 'clay coarse_dirt dirt farmland gravel podzol',
    'HANGING_ROOTS': 'hanging_roots',
    'HANGING_SIGN': '',
    'HARD_CROP': 'melon_stem pumpkin_stem',
    'HEAVY_CORE': 'heavy_core',
    'HONEY_BLOCK': 'honey_block',
    'IRON': 'iron_bars iron_block',
    'LADDER': 'ladder',
    'LANTERN': 'lantern soul_lantern',
    'LARGE_AMETHYST_BUD': 'medium_amethyst_bud',
    'LEAF_LITTER': 'leaf_litter',
    'LILY_PAD': 'lily_pad',
    'LODESTONE': 'lodestone',
    'MANGROVE_ROOTS': 'mangrove_roots',
    'MEDIUM_AMETHYST_BUD': 'large_amethyst_bud',
    'METAL': 'activator_rail detector_rail diamond_block emerald_block gold_block hopper powered_rail rail redstone_block sniffer_egg turtle_egg',
    'MOSS': 'moss_block pale_moss_block',
    'MOSS_CARPET': 'moss_carpet pale_hanging_moss pale_moss_carpet',
    'MUD': 'mud',
    'MUDDY_MANGROVE_ROOTS': 'muddy_mangrove_roots',
    'MUD_BRICKS': 'mud_brick_slab mud_bricks',
    'NETHERITE_BLOCK': 'netherite_block',
    'NETHERRACK': 'netherrack',
    'NETHER_BRICKS': 'chiseled_nether_bricks cracked_nether_bricks nether_brick_fence nether_brick_slab nether_bricks red_nether_bricks',
    'NETHER_GOLD_ORE': 'nether_gold_ore',
    'NETHER_ORE': 'nether_quartz_ore',
    'NETHER_SPROUTS': 'nether_sprouts',
    'NETHER_WART': 'nether_wart',
    'NETHER_WOOD': 'crimson_fence crimson_planks crimson_slab warped_fence warped_planks warped_slab',
    'NETHER_WOOD_HANGING_SIGN': '',
    'NYLIUM': 'crimson_nylium warped_nylium',
    'PACKED_MUD': 'packed_mud',
    'PINK_PETALS': 'pink_petals wildflowers',
    'POINTED_DRIPSTONE': 'pointed_dripstone',
    'POLISHED_DEEPSLATE': 'polished_deepslate',
    'POLISHED_TUFF': 'polished_tuff',
    'POWDER_SNOW': 'powder_snow',
    'RESIN': 'resin_block resin_clump',
    'RESIN_BRICKS': 'chiseled_resin_bricks resin_brick_slab resin_brick_wall resin_bricks',
    'ROOTED_DIRT': 'rooted_dirt',
    'ROOTS': 'crimson_roots warped_roots',
    'SAND': 'black_concrete_powder blue_concrete_powder brown_concrete_powder cyan_concrete_powder gray_concrete_powder green_concrete_powder light_blue_concrete_powder light_gray_concrete_powder lime_concrete_powder magenta_concrete_powder orange_concrete_powder pink_concrete_powder purple_concrete_powder red_concrete_powder red_sand sand white_concrete_powder yellow_concrete_powder',
    'SCAFFOLDING': 'scaffolding',
    'SCULK': 'sculk',
    'SCULK_CATALYST': 'sculk_catalyst',
    'SCULK_SENSOR': 'sculk_sensor',
    'SCULK_SHRIEKER': 'sculk_shrieker',
    'SCULK_VEIN': 'sculk_vein',
    'SHELF': 'acacia_shelf bamboo_shelf birch_shelf cherry_shelf crimson_shelf dark_oak_shelf jungle_shelf mangrove_shelf oak_shelf pale_oak_shelf spruce_shelf warped_shelf',
    'SHROOMLIGHT': 'shroomlight',
    'SLIME_BLOCK': 'sea_pickle slime_block',
    'SMALL_AMETHYST_BUD': 'small_amethyst_bud',
    'SMALL_DRIPLEAF': 'small_dripleaf',
    'SNOW': 'snow snow_block',
    'SOUL_SAND': 'soul_sand',
    'SOUL_SOIL': 'soul_soil',
    'SPAWNER': 'spawner',
    'SPONGE': 'sponge',
    'SPORE_BLOSSOM': 'spore_blossom',
    'STEM': 'crimson_hyphae stripped_crimson_hyphae stripped_warped_hyphae warped_hyphae',
    'STONE': 'acacia_button acacia_door acacia_fence_gate acacia_hanging_sign acacia_pressure_plate acacia_sign acacia_stairs acacia_trapdoor acacia_wall_hanging_sign acacia_wall_sign air andesite andesite_slab andesite_stairs andesite_wall bamboo_button bamboo_door bamboo_fence_gate bamboo_hanging_sign bamboo_mosaic_stairs bamboo_pressure_plate bamboo_sign bamboo_stairs bamboo_trapdoor bamboo_wall_hanging_sign bamboo_wall_sign barrier beacon bedrock birch_button birch_door birch_fence_gate birch_hanging_sign birch_pressure_plate birch_sign birch_stairs birch_trapdoor birch_wall_hanging_sign birch_wall_sign black_bed black_candle black_candle_cake black_concrete black_glazed_terracotta black_shulker_box black_stained_glass black_terracotta blackstone blackstone_slab blackstone_stairs blackstone_wall blast_furnace blue_bed blue_candle blue_candle_cake blue_concrete blue_glazed_terracotta blue_shulker_box blue_stained_glass blue_terracotta brewing_stand brick_slab brick_stairs brick_wall bricks brown_bed brown_candle brown_candle_cake brown_concrete brown_glazed_terracotta brown_shulker_box brown_stained_glass brown_terracotta calibrated_sculk_sensor candle candle_cake cauldron cave_air chain_command_block cherry_button cherry_door cherry_fence_gate cherry_hanging_sign cherry_pressure_plate cherry_sign cherry_stairs cherry_trapdoor cherry_wall_hanging_sign cherry_wall_sign chiseled_copper chiseled_polished_blackstone chiseled_quartz_block chiseled_red_sandstone chiseled_sandstone chiseled_stone_bricks chiseled_tuff chiseled_tuff_bricks coal_block coal_ore cobbled_deepslate cobbled_deepslate_slab cobbled_deepslate_stairs cobbled_deepslate_wall cobblestone cobblestone_slab cobblestone_stairs cobblestone_wall command_block comparator conduit copper_bars copper_chain copper_door copper_lantern copper_ore copper_trapdoor cracked_deepslate_bricks cracked_deepslate_tiles cracked_polished_blackstone_bricks cracked_stone_bricks crafter creeper_head creeper_wall_head crimson_button crimson_door crimson_fence_gate crimson_hanging_sign crimson_pressure_plate crimson_sign crimson_stairs crimson_stem crimson_trapdoor crimson_wall_hanging_sign crimson_wall_sign crying_obsidian cut_copper cut_copper_slab cut_copper_stairs cut_red_sandstone cut_red_sandstone_slab cut_sandstone cut_sandstone_slab cyan_bed cyan_candle cyan_candle_cake cyan_concrete cyan_glazed_terracotta cyan_shulker_box cyan_stained_glass cyan_terracotta dark_oak_button dark_oak_door dark_oak_fence_gate dark_oak_hanging_sign dark_oak_pressure_plate dark_oak_sign dark_oak_stairs dark_oak_trapdoor dark_oak_wall_hanging_sign dark_oak_wall_sign dark_prismarine dark_prismarine_slab dark_prismarine_stairs dead_brain_coral dead_brain_coral_block dead_brain_coral_fan dead_brain_coral_wall_fan dead_bubble_coral dead_bubble_coral_block dead_bubble_coral_fan dead_bubble_coral_wall_fan dead_fire_coral dead_fire_coral_block dead_fire_coral_fan dead_fire_coral_wall_fan dead_horn_coral dead_horn_coral_block dead_horn_coral_fan dead_horn_coral_wall_fan dead_tube_coral dead_tube_coral_block dead_tube_coral_fan dead_tube_coral_wall_fan decorated_pot deepslate_brick_slab deepslate_brick_stairs deepslate_brick_wall deepslate_tile_slab deepslate_tile_stairs deepslate_tile_wall diamond_ore diorite diorite_slab diorite_stairs diorite_wall dispenser dragon_egg dragon_head dragon_wall_head dropper emerald_ore enchanting_table end_gateway end_portal end_stone end_stone_brick_slab end_stone_brick_stairs end_stone_brick_wall end_stone_bricks ender_chest exposed_chiseled_copper exposed_copper exposed_copper_bars exposed_copper_bulb exposed_copper_chain exposed_copper_chest exposed_copper_door exposed_copper_golem_statue exposed_copper_grate exposed_copper_lantern exposed_copper_trapdoor exposed_cut_copper exposed_cut_copper_slab exposed_cut_copper_stairs exposed_lightning_rod flower_pot furnace gold_ore granite granite_slab granite_stairs granite_wall gray_bed gray_candle gray_candle_cake gray_concrete gray_glazed_terracotta gray_shulker_box gray_stained_glass gray_terracotta green_bed green_candle green_candle_cake green_concrete green_glazed_terracotta green_shulker_box green_stained_glass green_terracotta grindstone heavy_weighted_pressure_plate infested_chiseled_stone_bricks infested_cobblestone infested_cracked_stone_bricks infested_mossy_stone_bricks infested_stone infested_stone_bricks iron_door iron_ore iron_trapdoor jigsaw jungle_button jungle_door jungle_fence_gate jungle_hanging_sign jungle_pressure_plate jungle_sign jungle_stairs jungle_trapdoor jungle_wall_hanging_sign jungle_wall_sign lapis_block lapis_ore lava_cauldron lever light light_blue_bed light_blue_candle light_blue_candle_cake light_blue_concrete light_blue_glazed_terracotta light_blue_shulker_box light_blue_stained_glass light_blue_terracotta light_gray_bed light_gray_candle light_gray_candle_cake light_gray_concrete light_gray_glazed_terracotta light_gray_shulker_box light_gray_stained_glass light_gray_terracotta light_weighted_pressure_plate lime_bed lime_candle lime_candle_cake lime_concrete lime_glazed_terracotta lime_shulker_box lime_stained_glass lime_terracotta magenta_bed magenta_candle magenta_candle_cake magenta_concrete magenta_glazed_terracotta magenta_shulker_box magenta_stained_glass magenta_terracotta magma_block mangrove_button mangrove_door mangrove_fence_gate mangrove_hanging_sign mangrove_pressure_plate mangrove_sign mangrove_stairs mangrove_trapdoor mangrove_wall_hanging_sign mangrove_wall_sign mossy_cobblestone mossy_cobblestone_slab mossy_cobblestone_stairs mossy_cobblestone_wall mossy_stone_brick_slab mossy_stone_brick_stairs mossy_stone_brick_wall mossy_stone_bricks moving_piston mud_brick_stairs mud_brick_wall nether_brick_stairs nether_brick_wall oak_button oak_door oak_fence_gate oak_hanging_sign oak_pressure_plate oak_sign oak_stairs oak_trapdoor oak_wall_hanging_sign oak_wall_sign observer obsidian orange_bed orange_candle orange_candle_cake orange_concrete orange_glazed_terracotta orange_shulker_box orange_stained_glass orange_terracotta oxidized_chiseled_copper oxidized_copper oxidized_copper_bars oxidized_copper_bulb oxidized_copper_chain oxidized_copper_chest oxidized_copper_door oxidized_copper_golem_statue oxidized_copper_grate oxidized_copper_lantern oxidized_copper_trapdoor oxidized_cut_copper oxidized_cut_copper_slab oxidized_cut_copper_stairs oxidized_lightning_rod pale_oak_button pale_oak_door pale_oak_fence_gate pale_oak_hanging_sign pale_oak_pressure_plate pale_oak_sign pale_oak_stairs pale_oak_trapdoor pale_oak_wall_hanging_sign pale_oak_wall_sign petrified_oak_slab piglin_head piglin_wall_head pink_bed pink_candle pink_candle_cake pink_concrete pink_glazed_terracotta pink_shulker_box pink_stained_glass pink_terracotta piston piston_head player_head player_wall_head polished_andesite polished_andesite_slab polished_andesite_stairs polished_blackstone polished_blackstone_brick_slab polished_blackstone_brick_stairs polished_blackstone_brick_wall polished_blackstone_bricks polished_blackstone_button polished_blackstone_pressure_plate polished_blackstone_slab polished_blackstone_stairs polished_blackstone_wall polished_deepslate_slab polished_deepslate_stairs polished_deepslate_wall polished_diorite polished_diorite_slab polished_diorite_stairs polished_granite polished_granite_slab polished_granite_stairs polished_tuff_slab polished_tuff_stairs polished_tuff_wall potted_acacia_sapling potted_allium potted_azalea_bush potted_azure_bluet potted_bamboo potted_birch_sapling potted_blue_orchid potted_brown_mushroom potted_cactus potted_cherry_sapling potted_closed_eyeblossom potted_cornflower potted_crimson_fungus potted_crimson_roots potted_dandelion potted_dark_oak_sapling potted_dead_bush potted_fern potted_flowering_azalea_bush potted_jungle_sapling potted_lily_of_the_valley potted_mangrove_propagule potted_oak_sapling potted_open_eyeblossom potted_orange_tulip potted_oxeye_daisy potted_pale_oak_sapling potted_pink_tulip potted_poppy potted_red_mushroom potted_red_tulip potted_spruce_sapling potted_torchflower potted_warped_fungus potted_warped_roots potted_white_tulip potted_wither_rose powder_snow_cauldron prismarine prismarine_brick_slab prismarine_brick_stairs prismarine_bricks prismarine_slab prismarine_stairs prismarine_wall purple_bed purple_candle purple_candle_cake purple_concrete purple_glazed_terracotta purple_shulker_box purple_stained_glass purple_terracotta purpur_block purpur_pillar purpur_slab purpur_stairs quartz_block quartz_bricks quartz_pillar quartz_slab quartz_stairs raw_copper_block raw_gold_block raw_iron_block red_bed red_candle red_candle_cake red_concrete red_glazed_terracotta red_nether_brick_slab red_nether_brick_stairs red_nether_brick_wall red_sandstone red_sandstone_slab red_sandstone_stairs red_sandstone_wall red_shulker_box red_stained_glass red_terracotta redstone_ore redstone_wire repeater repeating_command_block resin_brick_stairs respawn_anchor sandstone sandstone_slab sandstone_stairs sandstone_wall shulker_box skeleton_skull skeleton_wall_skull smoker smooth_basalt smooth_quartz smooth_quartz_slab smooth_quartz_stairs smooth_red_sandstone smooth_red_sandstone_slab smooth_red_sandstone_stairs smooth_sandstone smooth_sandstone_slab smooth_sandstone_stairs smooth_stone smooth_stone_slab spruce_button spruce_door spruce_fence_gate spruce_hanging_sign spruce_pressure_plate spruce_sign spruce_stairs spruce_trapdoor spruce_wall_hanging_sign spruce_wall_sign sticky_piston stone stone_brick_slab stone_brick_stairs stone_brick_wall stone_bricks stone_button stone_pressure_plate stone_slab stone_stairs stonecutter stripped_crimson_stem stripped_warped_stem structure_block structure_void terracotta test_block test_instance_block tinted_glass tripwire tuff_brick_slab tuff_brick_stairs tuff_brick_wall tuff_slab tuff_stairs tuff_wall void_air warped_button warped_door warped_fence_gate warped_hanging_sign warped_pressure_plate warped_sign warped_stairs warped_stem warped_trapdoor warped_wall_hanging_sign warped_wall_sign water_cauldron waxed_chiseled_copper waxed_copper_bars waxed_copper_block waxed_copper_bulb waxed_copper_chain waxed_copper_chest waxed_copper_door waxed_copper_golem_statue waxed_copper_grate waxed_copper_lantern waxed_copper_trapdoor waxed_cut_copper waxed_cut_copper_slab waxed_cut_copper_stairs waxed_exposed_chiseled_copper waxed_exposed_copper waxed_exposed_copper_bars waxed_exposed_copper_bulb waxed_exposed_copper_chain waxed_exposed_copper_chest waxed_exposed_copper_door waxed_exposed_copper_golem_statue waxed_exposed_copper_grate waxed_exposed_copper_lantern waxed_exposed_copper_trapdoor waxed_exposed_cut_copper waxed_exposed_cut_copper_slab waxed_exposed_cut_copper_stairs waxed_exposed_lightning_rod waxed_lightning_rod waxed_oxidized_chiseled_copper waxed_oxidized_copper waxed_oxidized_copper_bars waxed_oxidized_copper_bulb waxed_oxidized_copper_chain waxed_oxidized_copper_chest waxed_oxidized_copper_door waxed_oxidized_copper_golem_statue waxed_oxidized_copper_grate waxed_oxidized_copper_lantern waxed_oxidized_copper_trapdoor waxed_oxidized_cut_copper waxed_oxidized_cut_copper_slab waxed_oxidized_cut_copper_stairs waxed_oxidized_lightning_rod waxed_weathered_chiseled_copper waxed_weathered_copper waxed_weathered_copper_bars waxed_weathered_copper_bulb waxed_weathered_copper_chain waxed_weathered_copper_chest waxed_weathered_copper_door waxed_weathered_copper_golem_statue waxed_weathered_copper_grate waxed_weathered_copper_lantern waxed_weathered_copper_trapdoor waxed_weathered_cut_copper waxed_weathered_cut_copper_slab waxed_weathered_cut_copper_stairs waxed_weathered_lightning_rod weathered_chiseled_copper weathered_copper weathered_copper_bars weathered_copper_bulb weathered_copper_chain weathered_copper_chest weathered_copper_door weathered_copper_golem_statue weathered_copper_grate weathered_copper_lantern weathered_copper_trapdoor weathered_cut_copper weathered_cut_copper_slab weathered_cut_copper_stairs weathered_lightning_rod white_bed white_candle white_candle_cake white_concrete white_glazed_terracotta white_shulker_box white_stained_glass white_terracotta wither_skeleton_skull wither_skeleton_wall_skull yellow_bed yellow_candle yellow_candle_cake yellow_concrete yellow_glazed_terracotta yellow_shulker_box yellow_stained_glass yellow_terracotta zombie_head zombie_wall_head',
    'SUSPICIOUS_GRAVEL': 'suspicious_gravel',
    'SUSPICIOUS_SAND': 'suspicious_sand',
    'SWEET_BERRY_BUSH': 'firefly_bush sweet_berry_bush',
    'TRIAL_SPAWNER': 'trial_spawner',
    'TUFF': 'tuff',
    'TUFF_BRICKS': 'tuff_bricks',
    'TWISTING_VINES': '',
    'VAULT': 'vault',
    'VINE': 'vine',
    'WART_BLOCK': 'nether_wart_block warped_wart_block',
    'WEEPING_VINES': 'twisting_vines twisting_vines_plant weeping_vines weeping_vines_plant',
    'WET_GRASS': 'brain_coral brain_coral_fan brain_coral_wall_fan bubble_coral bubble_coral_fan bubble_coral_wall_fan fire_coral fire_coral_fan fire_coral_wall_fan horn_coral horn_coral_fan horn_coral_wall_fan kelp kelp_plant seagrass tall_seagrass tube_coral tube_coral_fan tube_coral_wall_fan',
    'WET_SPONGE': 'wet_sponge',
    'WOOD': 'acacia_fence acacia_log acacia_planks acacia_slab acacia_wood attached_melon_stem attached_pumpkin_stem barrel bee_nest beehive birch_fence birch_log birch_planks birch_slab birch_wood black_banner black_wall_banner blue_banner blue_wall_banner bookshelf brown_banner brown_mushroom_block brown_wall_banner campfire cartography_table carved_pumpkin chest chorus_flower chorus_plant cocoa composter copper_torch copper_wall_torch crafting_table cyan_banner cyan_wall_banner dark_oak_fence dark_oak_log dark_oak_planks dark_oak_slab dark_oak_wood daylight_detector end_rod fletching_table gray_banner gray_wall_banner green_banner green_wall_banner jack_o_lantern jukebox jungle_fence jungle_log jungle_planks jungle_slab jungle_wood lectern light_blue_banner light_blue_wall_banner light_gray_banner light_gray_wall_banner lime_banner lime_wall_banner loom magenta_banner magenta_wall_banner mangrove_fence mangrove_log mangrove_planks mangrove_slab mangrove_wood melon pumpkin mushroom_stem note_block oak_fence oak_log oak_planks oak_slab oak_wood orange_banner orange_wall_banner pale_oak_fence pale_oak_log pale_oak_planks pale_oak_slab pale_oak_wood pink_banner pink_wall_banner purple_banner purple_wall_banner red_banner red_mushroom_block red_wall_banner redstone_torch redstone_wall_torch smithing_table soul_campfire soul_torch soul_wall_torch spruce_fence spruce_log spruce_planks spruce_slab spruce_wood stripped_acacia_log stripped_acacia_wood stripped_birch_log stripped_birch_wood stripped_dark_oak_log stripped_dark_oak_wood stripped_jungle_log stripped_jungle_wood stripped_mangrove_log stripped_mangrove_wood stripped_oak_log stripped_oak_wood stripped_pale_oak_log stripped_pale_oak_wood stripped_spruce_log stripped_spruce_wood torch trapped_chest tripwire_hook wall_torch white_banner white_wall_banner yellow_banner yellow_wall_banner',
    'WOOL': 'black_carpet black_wool blue_carpet blue_wool brown_carpet brown_wool cactus cake cyan_carpet cyan_wool fire gray_carpet gray_wool green_carpet green_wool light_blue_carpet light_blue_wool light_gray_carpet light_gray_wool lime_carpet lime_wool magenta_carpet magenta_wool orange_carpet orange_wool pink_carpet pink_wool purple_carpet purple_wool red_carpet red_wool soul_fire white_carpet white_wool yellow_carpet yellow_wool',
}


def sound_entry(block):
    """`BlockState.getSoundType`: the state's block names its SoundType in
    Properties; the silent EMPTY type is `intentionally_empty`."""
    kind = block.split(":", 1)[1]
    sound_type = "STONE"
    for candidate, blocks in SOUND_BLOCKS.items():
        if kind in blocks.split():
            sound_type = candidate
            break
    volume, pitch, events = SOUND_TYPES[sound_type]
    break_sound, step, place, hit, fall = events
    return {
        "volume": volume,
        "pitch": pitch,
        "break": {"id": break_sound},
        "step": {"id": step},
        "place": {"id": place},
        "hit": {"id": hit},
        "fall": {"id": fall},
    }




# block states with no render geometry at all
INVISIBLE_TYPES = {
    "minecraft:air",
    "minecraft:liquid",
    "minecraft:light",
    "minecraft:structure_void",
}

# blocks built with `Properties.noTerrainParticles()`: breaking them leaves no
# terrain crumbs (`BlockStateBase.shouldSpawnTerrainParticles()`).
NO_TERRAIN_PARTICLES = {
    "minecraft:barrier",
    "minecraft:structure_void",
}

# definitions whose model is not a full cube (used only when model lookup fails)
NON_FULL_TYPES = {
    "minecraft:slab",
    "minecraft:stair",
    "minecraft:fence",
    "minecraft:fence_gate",
    "minecraft:wall",
    "minecraft:door",
    "minecraft:trapdoor",
    "minecraft:button",
    "minecraft:pressure_plate",
    "minecraft:weighted_pressure_plate",
    "minecraft:torch",
    "minecraft:wall_torch",
    "minecraft:redstone_torch",
    "minecraft:redstone_wall_torch",
    "minecraft:flower",
    "minecraft:tall_flower",
    "minecraft:flower_bed",
    "minecraft:sapling",
    "minecraft:grass",
    "minecraft:tall_grass",
    "minecraft:double_plant",
    "minecraft:coral_plant",
    "minecraft:coral_fan",
    "minecraft:coral_wall_fan",
    "minecraft:base_coral_plant",
    "minecraft:base_coral_fan",
    "minecraft:base_coral_wall_fan",
    "minecraft:roots",
    "minecraft:nether_sprouts",
    "minecraft:mushroom",
    "minecraft:fungus",
    "minecraft:vine",
    "minecraft:ladder",
    "minecraft:rail",
    "minecraft:powered_rail",
    "minecraft:detector_rail",
    "minecraft:redstone_wire",
    "minecraft:tripwire",
    "minecraft:trip_wire_hook",
    "minecraft:lever",
    "minecraft:iron_bars",
    "minecraft:stained_glass_pane",
    "minecraft:chain",
    "minecraft:lantern",
    "minecraft:weathering_lantern",
    "minecraft:amethyst_cluster",
    "minecraft:amethyst",
    "minecraft:budding_amethyst",
    "minecraft:crop",
    "minecraft:beetroot",
    "minecraft:carrot",
    "minecraft:potato",
    "minecraft:nether_wart",
    "minecraft:stem",
    "minecraft:attached_stem",
    "minecraft:sugar_cane",
    "minecraft:kelp",
    "minecraft:kelp_plant",
    "minecraft:seagrass",
    "minecraft:tall_seagrass",
    "minecraft:waterlily",
    "minecraft:lily_pad",
    "minecraft:scaffolding",
    "minecraft:spore_blossom",
    "minecraft:hanging_roots",
    "minecraft:hanging_moss",
    "minecraft:cave_vines",
    "minecraft:cave_vines_plant",
    "minecraft:twisting_vines",
    "minecraft:twisting_vines_plant",
    "minecraft:weeping_vines",
    "minecraft:weeping_vines_plant",
    "minecraft:glow_lichen",
    "minecraft:multiface",
    "minecraft:sculk_vein",
    "minecraft:leaf_litter",
    "minecraft:mossy_carpet",
    "minecraft:short_dry_grass",
    "minecraft:tall_dry_grass",
    "minecraft:dry_vegetation",
    "minecraft:bush",
    "minecraft:firefly_bush",
    "minecraft:eyeblossom",
    "minecraft:wither_rose",
    "minecraft:small_dripleaf",
    "minecraft:big_dripleaf",
    "minecraft:big_dripleaf_stem",
    "minecraft:pointed_dripstone",
    "minecraft:skull",
    "minecraft:wall_skull",
    "minecraft:candle",
    "minecraft:sea_pickle",
    "minecraft:turtle_egg",
    "minecraft:sniffer_egg",
    "minecraft:brewing_stand",
    "minecraft:cauldron",
    "minecraft:layered_cauldron",
    "minecraft:lava_cauldron",
    "minecraft:farm",
    "minecraft:dirt_path",
    "minecraft:snow_layer",
    "minecraft:cocoa",
    "minecraft:azalea",
    "minecraft:mangrove_propagule",
    "minecraft:mangrove_roots",
    "minecraft:cactus",
    "minecraft:cactus_flower",
    "minecraft:bamboo_sapling",
    "minecraft:decorated_pot",
    "minecraft:conduit",
    "minecraft:hopper",
    "minecraft:comparator",
    "minecraft:repeater",
    "minecraft:end_rod",
    "minecraft:lightning_rod",
    "minecraft:sweet_berry_bush",
    "minecraft:torchflower_crop",
    "minecraft:bubble_column",
    "minecraft:moving_piston",
}

# `getShape` is `Shapes.empty()` whatever the model: the block can never be
# targeted and `addDestroyBlockEffect` spawns nothing. `BubbleColumnBlock`
# draws nothing of its own; a moving piston is drawn by its block entity.
EMPTY_SHAPE_TYPES = {
    "minecraft:bubble_column",
    "minecraft:moving_piston",
}

# non-full definition types that vanilla gives a random `OffsetType` (plants
# and the like). Structural non-full shapes (slabs, stairs, fences, walls,
# doors, ...) must not move: a random offset on them tears gaps into them and
# into the blocks around them. `minecraft:grass` is GrassBlock's type and is
# left out for the same reason (`PLANT_TYPES` also holds it via
# `NON_FULL_TYPES`).
#
# The two sets below are the exact `Properties.offsetType(OffsetType.X..)` calls
# in 1.21.11 `Blocks`, by block name. They name the offset for real: a type in
# `OFFSET_TYPES` but not here (mushroom, coral, sea_pickle, azalea, bush, ...)
# must not jitter, and `bamboo`/`tall_seagrass` jitter though their type is not
# a plant type. `block_offset_kind(name)` is the source of truth; `offset` is
# `kind is not None`.
OFFSET_XZ = {
    "allium",
    "azure_bluet",
    "bamboo",
    "bamboo_sapling",
    "blue_orchid",
    "closed_eyeblossom",
    "cornflower",
    "crimson_roots",
    "dandelion",
    "hanging_roots",
    "large_fern",
    "lilac",
    "lily_of_the_valley",
    "mangrove_propagule",
    "nether_sprouts",
    "open_eyeblossom",
    "orange_tulip",
    "oxeye_daisy",
    "peony",
    "pink_tulip",
    "pitcher_plant",
    "pointed_dripstone",
    "poppy",
    "red_tulip",
    "rose_bush",
    "sunflower",
    "tall_grass",
    "tall_seagrass",
    "torchflower",
    "warped_roots",
    "white_tulip",
    "wither_rose",
}
OFFSET_XYZ = {
    "fern",
    "short_dry_grass",
    "short_grass",
    "small_dripleaf",
    "tall_dry_grass",
}


def block_offset_kind(name):
    """`OffsetType` of `name` in 1.21.11, or None for no offset function."""
    short = name.removeprefix("minecraft:")
    if short in OFFSET_XYZ:
        return "xyz"
    if short in OFFSET_XZ:
        return "xz"
    return None


# definition types whose block has a block entity, so the renderer draws more
# than the block model. 1.21.11 draws beds with `BedRenderer` (its block model
# is a particle-only stub) and its entity texture `entity/bed/<colour>.png`.
BLOCK_ENTITY_TYPES = {
    "minecraft:bed",
}

# definition type -> Horizon's recognised Java class (`level::classes`)
TYPE_CLASSES = {
    "minecraft:air": ["AirBlock", "Block"],
    "minecraft:liquid": ["LiquidBlock", "Block"],
    "minecraft:slab": ["SlabBlock", "Block"],
    "minecraft:stair": ["StairBlock", "Block"],
    "minecraft:fence": ["FenceBlock", "Block"],
    "minecraft:fence_gate": ["FenceGateBlock", "Block"],
    "minecraft:wall": ["WallBlock", "Block"],
    "minecraft:door": ["DoorBlock", "Block"],
    "minecraft:trapdoor": ["TrapDoorBlock", "Block"],
    "minecraft:button": ["ButtonBlock", "Block"],
    "minecraft:pressure_plate": ["PressurePlateBlock", "Block"],
    "minecraft:weighted_pressure_plate": ["WeightedPressurePlateBlock", "Block"],
    "minecraft:torch": ["TorchBlock", "Block"],
    "minecraft:wall_torch": ["WallTorchBlock", "Block"],
    "minecraft:redstone_torch": ["RedstoneTorchBlock", "Block"],
    "minecraft:redstone_wall_torch": ["RedstoneWallTorchBlock", "Block"],
    "minecraft:flower": ["FlowerBlock", "Block"],
    "minecraft:tall_flower": ["DoublePlantBlock", "Block"],
    "minecraft:double_plant": ["DoublePlantBlock", "Block"],
    "minecraft:sapling": ["SaplingBlock", "Block"],
    "minecraft:grass": ["BushBlock", "Block"],
    "minecraft:tall_grass": ["BushBlock", "Block"],
    "minecraft:tinted_particle_leaves": ["LeavesBlock", "Block"],
    "minecraft:untinted_particle_leaves": ["LeavesBlock", "Block"],
    "minecraft:mangrove_leaves": ["MangroveLeavesBlock", "LeavesBlock", "Block"],
    "minecraft:rotated_pillar": ["RotatedPillarBlock", "Block"],
    "minecraft:carpet": ["CarpetBlock", "Block"],
    "minecraft:wool_carpet": ["WoolCarpetBlock", "Block"],
    "minecraft:standing_sign": ["StandingSignBlock", "SignBlock", "Block"],
    "minecraft:wall_sign": ["WallSignBlock", "SignBlock", "Block"],
    "minecraft:ceiling_hanging_sign": [
        "CeilingHangingSignBlock", "SignBlock", "Block",
    ],
    "minecraft:wall_hanging_sign": ["WallHangingSignBlock", "SignBlock", "Block"],
    "minecraft:crop": ["CropBlock", "Block"],
    "minecraft:beetroot": ["BeetrootBlock", "Block"],
    "minecraft:carrot": ["CarrotBlock", "Block"],
    "minecraft:potato": ["PotatoBlock", "Block"],
    "minecraft:nether_wart": ["NetherWartBlock", "Block"],
    "minecraft:stem": ["StemBlock", "Block"],
    "minecraft:attached_stem": ["AttachedStemBlock", "Block"],
    "minecraft:ladder": ["LadderBlock", "Block"],
    "minecraft:rail": ["RailBlock", "Block"],
    "minecraft:powered_rail": ["PoweredRailBlock", "Block"],
    "minecraft:detector_rail": ["DetectorRailBlock", "Block"],
    "minecraft:redstone_wire": ["RedstoneWireBlock", "Block"],
    "minecraft:tripwire": ["TripWireBlock", "Block"],
    "minecraft:trip_wire_hook": ["TripWireHookBlock", "Block"],
    "minecraft:lever": ["LeverBlock", "Block"],
    "minecraft:iron_bars": ["IronBarsBlock", "Block"],
    "minecraft:stained_glass_pane": ["StainedGlassPaneBlock", "Block"],
    "minecraft:chain": ["ChainBlock", "Block"],
    "minecraft:lantern": ["LanternBlock", "Block"],
    "minecraft:weathering_lantern": ["LanternBlock", "Block"],
    "minecraft:sea_pickle": ["SeaPickleBlock", "Block"],
    "minecraft:flower_pot": ["FlowerPotBlock", "Block"],
    "minecraft:anvil": ["AnvilBlock", "Block"],
    "minecraft:piston_base": ["PistonBaseBlock", "Block"],
    "minecraft:piston_head": ["PistonHeadBlock", "Block"],
    "minecraft:fire": ["FireBlock", "Block"],
    "minecraft:soul_fire": ["SoulFireBlock", "Block"],
    "minecraft:pumpkin": ["PumpkinBlock", "Block"],
    "minecraft:jack_o_lantern": ["CarvedPumpkinBlock", "Block"],
    "minecraft:redstone_ore": ["RedStoneOreBlock", "Block"],
    "minecraft:redstone_lamp": ["RedstoneLampBlock", "Block"],
    "minecraft:magma": ["MagmaBlock", "Block"],
    "minecraft:soul_sand": ["SoulSandBlock", "Block"],
    "minecraft:hay": ["HayBlock", "Block"],
    "minecraft:slime": ["SlimeBlock", "Block"],
    "minecraft:honey": ["HoneyBlock", "Block"],
    "minecraft:ice": ["IceBlock", "Block"],
    "minecraft:frosted_ice": ["FrostedIceBlock", "Block"],
    "minecraft:snowy_dirt": ["SnowyBlock", "Block"],
    "minecraft:mycelium": ["MyceliumBlock", "Block"],
    "minecraft:nylium": ["NyliumBlock", "Block"],
    "minecraft:rooted_dirt": ["RootedDirtBlock", "Block"],
    "minecraft:mud": ["MudBlock", "Block"],
    "minecraft:sand": ["SandBlock", "Block"],
    "minecraft:colored_falling": ["ColoredFallingBlock", "Block"],
    "minecraft:concrete_powder": ["ConcretePowderBlock", "Block"],
    "minecraft:infested": ["InfestedBlock", "Block"],
    "minecraft:infested_rotated_pillar": ["InfestedRotatedPillarBlock", "Block"],
    "minecraft:huge_mushroom": ["HugeMushroomBlock", "Block"],
    "minecraft:mushroom": ["MushroomBlock", "Block"],
    "minecraft:note": ["NoteBlock", "Block"],
    "minecraft:jukebox": ["JukeboxBlock", "Block"],
    "minecraft:azalea": ["AzaleaBlock", "BushBlock", "Block"],
    "minecraft:mangrove_propagule": ["MangrovePropaguleBlock", "Block"],
    "minecraft:mangrove_roots": ["MangroveRootsBlock", "Block"],
    "minecraft:amethyst": ["AmethystClusterBlock", "Block"],
    "minecraft:amethyst_cluster": ["AmethystClusterBlock", "Block"],
    "minecraft:budding_amethyst": ["BuddingAmethystBlock", "Block"],
    "minecraft:beehive": ["BeehiveBlock", "Block"],
    "minecraft:campfire": ["CampfireBlock", "Block"],
    "minecraft:bell": ["BellBlock", "Block"],
    "minecraft:big_dripleaf": ["BigDripleafBlock", "Block"],
    "minecraft:big_dripleaf_stem": ["BigDripleafStemBlock", "Block"],
    "minecraft:bamboo_stalk": ["BambooStalkBlock", "Block"],
    "minecraft:bamboo_sapling": ["BambooSaplingBlock", "Block"],
    "minecraft:barrel": ["BarrelBlock", "Block"],
    "minecraft:beacon": ["BeaconBlock", "Block"],
    "minecraft:bed": ["BedBlock", "Block"],
    "minecraft:banner": ["BannerBlock", "Block"],
    "minecraft:wall_banner": ["WallBannerBlock", "Block"],
    "minecraft:blast_furnace": ["AbstractFurnaceBlock", "Block"],
    "minecraft:furnace": ["AbstractFurnaceBlock", "Block"],
    "minecraft:smoker": ["AbstractFurnaceBlock", "Block"],
    "minecraft:brewing_stand": ["BrewingStandBlock", "Block"],
    "minecraft:cake": ["CakeBlock", "Block"],
    "minecraft:candle": ["CandleBlock", "Block"],
    "minecraft:candle_cake": ["CandleCakeBlock", "Block"],
    "minecraft:cartography_table": ["CartographyTableBlock", "Block"],
    "minecraft:cauldron": ["CauldronBlock", "Block"],
    "minecraft:layered_cauldron": ["LayeredCauldronBlock", "Block"],
    "minecraft:lava_cauldron": ["LavaCauldronBlock", "Block"],
    "minecraft:cave_vines": ["CaveVinesBlock", "Block"],
    "minecraft:cave_vines_plant": ["CaveVinesPlantBlock", "Block"],
    "minecraft:chest": ["ChestBlock", "Block"],
    "minecraft:trapped_chest": ["TrappedChestBlock", "Block"],
    "minecraft:copper_chest": ["CopperChestBlock", "Block"],
    "minecraft:ender_chest": ["EnderChestBlock", "Block"],
    "minecraft:chiseled_book_shelf": ["ChiseledBookShelfBlock", "Block"],
    "minecraft:shelf": ["ShelfBlock", "Block"],
    "minecraft:chorus_flower": ["ChorusFlowerBlock", "Block"],
    "minecraft:chorus_plant": ["ChorusPlantBlock", "Block"],
    "minecraft:web": ["WebBlock", "Block"],
    "minecraft:cocoa": ["CocoaBlock", "Block"],
    "minecraft:comparator": ["ComparatorBlock", "Block"],
    "minecraft:repeater": ["RepeaterBlock", "Block"],
    "minecraft:composter": ["ComposterBlock", "Block"],
    "minecraft:conduit": ["ConduitBlock", "Block"],
    "minecraft:crafter": ["CrafterBlock", "Block"],
    "minecraft:crafting_table": ["CraftingTableBlock", "Block"],
    "minecraft:creaking_heart": ["CreakingHeartBlock", "Block"],
    "minecraft:crying_obsidian": ["CryingObsidianBlock", "Block"],
    "minecraft:daylight_detector": ["DaylightDetectorBlock", "Block"],
    "minecraft:decorated_pot": ["DecoratedPotBlock", "Block"],
    "minecraft:dispenser": ["DispenserBlock", "Block"],
    "minecraft:dropper": ["DropperBlock", "Block"],
    "minecraft:dragon_egg": ["DragonEggBlock", "Block"],
    "minecraft:dried_ghast": ["DriedGhastBlock", "Block"],
    "minecraft:enchantment_table": ["EnchantingTableBlock", "Block"],
    "minecraft:end_gateway": ["EndGatewayBlock", "Block"],
    "minecraft:end_portal": ["EndPortalBlock", "Block"],
    "minecraft:end_portal_frame": ["EndPortalFrameBlock", "Block"],
    "minecraft:end_rod": ["EndRodBlock", "Block"],
    "minecraft:lightning_rod": ["LightningRodBlock", "Block"],
    "minecraft:farm": ["FarmBlock", "Block"],
    "minecraft:glazed_terracotta": ["GlazedTerracottaBlock", "Block"],
    "minecraft:glow_lichen": ["GlowLichenBlock", "Block"],
    "minecraft:multiface": ["MultifaceBlock", "Block"],
    "minecraft:sculk_vein": ["SculkVeinBlock", "Block"],
    "minecraft:grindstone": ["GrindstoneBlock", "Block"],
    "minecraft:hanging_roots": ["HangingRootsBlock", "Block"],
    "minecraft:hanging_moss": ["HangingMossBlock", "Block"],
    "minecraft:hopper": ["HopperBlock", "Block"],
    "minecraft:kelp": ["KelpBlock", "Block"],
    "minecraft:kelp_plant": ["KelpPlantBlock", "Block"],
    "minecraft:seagrass": ["SeagrassBlock", "VegetationBlock", "Block"],
    "minecraft:tall_seagrass": ["TallSeagrassBlock", "DoublePlantBlock", "VegetationBlock", "Block"],
    "minecraft:lectern": ["LecternBlock", "Block"],
    "minecraft:lily_pad": ["LilyPadBlock", "Block"],
    "minecraft:waterlily": ["LilyPadBlock", "Block"],
    "minecraft:loom": ["LoomBlock", "Block"],
    "minecraft:moving_piston": ["MovingPistonBlock", "Block"],
    "minecraft:nether_portal": ["NetherPortalBlock", "Block"],
    "minecraft:nether_sprouts": ["NetherSproutsBlock", "Block"],
    "minecraft:netherrack": ["NetherrackBlock", "Block"],
    "minecraft:observer": ["ObserverBlock", "Block"],
    "minecraft:piglinwallskull": ["WallSkullBlock", "Block"],
    "minecraft:player_head": ["SkullBlock", "Block"],
    "minecraft:player_wall_head": ["WallSkullBlock", "Block"],
    "minecraft:skull": ["SkullBlock", "Block"],
    "minecraft:wall_skull": ["WallSkullBlock", "Block"],
    "minecraft:pointed_dripstone": ["PointedDripstoneBlock", "Block"],
    "minecraft:powder_snow": ["PowderSnowBlock", "Block"],
    "minecraft:respawn_anchor": ["RespawnAnchorBlock", "Block"],
    "minecraft:scaffolding": ["ScaffoldingBlock", "Block"],
    "minecraft:sculk": ["SculkBlock", "Block"],
    "minecraft:sculk_catalyst": ["SculkCatalystBlock", "Block"],
    "minecraft:sculk_sensor": ["SculkSensorBlock", "Block"],
    "minecraft:sculk_shrieker": ["SculkShriekerBlock", "Block"],
    "minecraft:shulker_box": ["ShulkerBoxBlock", "Block"],
    "minecraft:small_dripleaf": ["SmallDripleafBlock", "Block"],
    "minecraft:smithing_table": ["SmithingTableBlock", "Block"],
    "minecraft:sniffer_egg": ["SnifferEggBlock", "Block"],
    "minecraft:snow_layer": ["SnowLayerBlock", "Block"],
    "minecraft:spawner": ["SpawnerBlock", "Block"],
    "minecraft:sponge": ["SpongeBlock", "Block"],
    "minecraft:spore_blossom": ["SporeBlossomBlock", "Block"],
    "minecraft:stonecutter": ["StonecutterBlock", "Block"],
    "minecraft:structure": ["StructureBlock", "Block"],
    "minecraft:structure_void": ["StructureVoidBlock", "Block"],
    "minecraft:sugar_cane": ["SugarCaneBlock", "Block"],
    "minecraft:sweet_berry_bush": ["SweetBerryBushBlock", "Block"],
    "minecraft:tall_dry_grass": ["TallDryGrassBlock", "Block"],
    "minecraft:short_dry_grass": ["ShortDryGrassBlock", "Block"],
    "minecraft:dry_vegetation": ["DryVegetationBlock", "Block"],
    "minecraft:target": ["TargetBlock", "Block"],
    "minecraft:tinted_glass": ["TintedGlassBlock", "Block"],
    "minecraft:tnt": ["TntBlock", "Block"],
    "minecraft:powered": ["PoweredBlock", "Block"],
    "minecraft:torchflower_crop": ["CropBlock", "Block"],
    "minecraft:trial_spawner": ["TrialSpawnerBlock", "Block"],
    "minecraft:turtle_egg": ["TurtleEggBlock", "Block"],
    "minecraft:twisting_vines": ["TwistingVinesBlock", "Block"],
    "minecraft:twisting_vines_plant": ["TwistingVinesPlantBlock", "Block"],
    "minecraft:vault": ["VaultBlock", "Block"],
    "minecraft:vine": ["VineBlock", "Block"],
    "minecraft:weeping_vines": ["WeepingVinesBlock", "Block"],
    "minecraft:weeping_vines_plant": ["WeepingVinesPlantBlock", "Block"],
    "minecraft:wet_sponge": ["SpongeBlock", "Block"],
    "minecraft:wither_rose": ["WitherRoseBlock", "Block"],
    "minecraft:wither_skull": ["SkullBlock", "Block"],
    "minecraft:wither_wall_skull": ["WallSkullBlock", "Block"],
    "minecraft:weathering_copper_full": ["WeatheringCopperFullBlock", "Block"],
    "minecraft:weathering_copper_bar": ["IronBarsBlock", "Block"],
    "minecraft:weathering_copper_bulb": ["CopperBulbBlock", "Block"],
    "minecraft:weathering_copper_chain": ["ChainBlock", "Block"],
    "minecraft:weathering_copper_chest": ["CopperChestBlock", "Block"],
    "minecraft:weathering_copper_door": ["DoorBlock", "Block"],
    "minecraft:weathering_copper_golem_statue": ["CopperGolemStatueBlock", "Block"],
    "minecraft:weathering_copper_grate": ["WaterloggedTransparentBlock", "Block"],
    "minecraft:weathering_copper_trap_door": ["TrapDoorBlock", "Block"],
    "minecraft:weathering_copper_slab": ["SlabBlock", "Block"],
    "minecraft:weathering_copper_stair": ["StairBlock", "Block"],
    "minecraft:weathering_lightning_rod": ["LightningRodBlock", "Block"],
    "minecraft:copper_bulb_block": ["CopperBulbBlock", "Block"],
    "minecraft:copper_chest": ["CopperChestBlock", "Block"],
    "minecraft:copper_golem_statue": ["CopperGolemStatueBlock", "Block"],
    "minecraft:transparent": ["TransparentBlock", "Block"],
    "minecraft:half_transparent": ["HalfTransparentBlock", "Block"],
    "minecraft:waterlogged_transparent": ["WaterloggedTransparentBlock", "Block"],
    "minecraft:barrier": ["BarrierBlock", "Block"],
    "minecraft:brushable": ["BrushableBlock", "Block"],
    "minecraft:bubble_column": ["BubbleColumnBlock", "Block"],
    "minecraft:frogspawn": ["FrogspawnBlock", "Block"],
    "minecraft:polished_amethyst": ["AmethystBlock", "Block"],
    "minecraft:test": ["TestBlock", "Block"],
    "minecraft:test_instance": ["TestInstanceBlock", "Block"],
    "minecraft:jigsaw": ["JigsawBlock", "Block"],
}

# Vanilla's placement survival rule by block definition type (the BlockBehaviour
# each type subclasses). Blocks of one type share a rule except the stems, fungi
# and roots, whose rule names their plant.
SURVIVAL_RULES = {
    "minecraft:air": "Always",
    "minecraft:liquid": "Always",
    "minecraft:block": "Always",
    "minecraft:door": "Door",
    "minecraft:weathering_copper_door": "Door",
    "minecraft:double_plant": "DoublePlant",
    "minecraft:tall_flower": "DoublePlant",
    "minecraft:tall_grass": "TagBelow:minecraft:supports_vegetation",
    "minecraft:flower": "TagBelow:minecraft:supports_vegetation",
    "minecraft:flower_bed": "TagBelow:minecraft:supports_vegetation",
    "minecraft:eyeblossom": "TagBelow:minecraft:supports_vegetation",
    "minecraft:firefly_bush": "TagBelow:minecraft:supports_vegetation",
    "minecraft:sapling": "TagBelow:minecraft:supports_vegetation",
    "minecraft:bush": "TagBelow:minecraft:supports_vegetation",
    "minecraft:sweet_berry_bush": "TagBelow:minecraft:supports_vegetation",
    "minecraft:dry_vegetation": "TagBelow:minecraft:supports_dry_vegetation",
    "minecraft:short_dry_grass": "TagBelow:minecraft:supports_dry_vegetation",
    "minecraft:tall_dry_grass": "TagBelow:minecraft:supports_dry_vegetation",
    "minecraft:azalea": "TagBelow:minecraft:supports_azalea",
    "minecraft:nether_sprouts": "TagBelow:minecraft:supports_nether_sprouts",
    "minecraft:nether_wart": "TagBelow:minecraft:supports_nether_wart",
    "minecraft:wither_rose": "TagBelow:minecraft:supports_wither_rose",
    "minecraft:soul_fire": "TagBelow:minecraft:soul_fire_base_blocks",
    "minecraft:crop": "Crop",
    "minecraft:beetroot": "Crop",
    "minecraft:carrot": "Crop",
    "minecraft:potato": "Crop",
    "minecraft:torchflower_crop": "Crop",
    "minecraft:farm": "Farmland",
    "minecraft:dirt_path": "Path",
    "minecraft:cactus": "Cactus",
    "minecraft:cactus_flower": "CactusFlower",
    "minecraft:sugar_cane": "SugarCane",
    "minecraft:waterlily": "LilyPad",
    "minecraft:vine": "Vine",
    "minecraft:kelp": "GrowingPlant",
    "minecraft:kelp_plant": "GrowingPlant",
    "minecraft:cave_vines": "GrowingPlant",
    "minecraft:cave_vines_plant": "GrowingPlant",
    "minecraft:twisting_vines": "GrowingPlant",
    "minecraft:twisting_vines_plant": "GrowingPlant",
    "minecraft:weeping_vines": "GrowingPlant",
    "minecraft:weeping_vines_plant": "GrowingPlant",
    "minecraft:big_dripleaf": "BigDripleaf",
    "minecraft:big_dripleaf_stem": "BigDripleafStem",
    "minecraft:small_dripleaf": "SmallDripleaf",
    "minecraft:seagrass": "Seagrass",
    "minecraft:tall_seagrass": "TallSeagrass",
    "minecraft:sea_pickle": "SeaPickle",
    "minecraft:scaffolding": "Scaffolding",
    "minecraft:pointed_dripstone": "Speleothem",
    "minecraft:chorus_plant": "ChorusPlant",
    "minecraft:chorus_flower": "ChorusFlower",
    "minecraft:pitcher_crop": "PitcherCrop",
    "minecraft:cocoa": "Cocoa",
    "minecraft:fire": "Fire",
    "minecraft:bubble_column": "BubbleColumn",
    "minecraft:frogspawn": "Frogspawn",
    "minecraft:spore_blossom": "SporeBlossom",
    "minecraft:hanging_moss": "HangingMoss",
    "minecraft:mossy_carpet": "MossCarpet",
    "minecraft:mossy_carpet_block": "MossCarpet",
    "minecraft:snow_layer": "SnowLayer",
    "minecraft:mangrove_propagule": "MangrovePropagule",
    "minecraft:bamboo_sapling": "SupportsBamboo",
    "minecraft:bamboo_stalk": "SupportsBamboo",
    "minecraft:bell": "Bell",
    "minecraft:piston_head": "PistonHead",
    "minecraft:redstone_wire": "RedstoneWire",
    "minecraft:multiface": "Multiface",
    "minecraft:glow_lichen": "Multiface",
    "minecraft:sculk_vein": "Multiface",
    "minecraft:torch": "CenterBelow",
    "minecraft:redstone_torch": "CenterBelow",
    "minecraft:candle": "CenterBelow",
    "minecraft:wall_torch": "FullBehind",
    "minecraft:redstone_wall_torch": "FullBehind",
    "minecraft:amethyst_cluster": "FullBehind",
    "minecraft:ladder": "FullBehind",
    "minecraft:base_coral_wall_fan": "FullBehind",
    "minecraft:coral_wall_fan": "FullBehind",
    "minecraft:trip_wire_hook": "FullBehind",
    "minecraft:wall_banner": "SolidBehind",
    "minecraft:wall_sign": "SolidBehind",
    "minecraft:banner": "SolidBelow",
    "minecraft:standing_sign": "SolidBelow",
    "minecraft:cake": "SolidBelow",
    "minecraft:candle_cake": "SolidBelow",
    "minecraft:base_coral_fan": "FullBelow",
    "minecraft:base_coral_plant": "FullBelow",
    "minecraft:coral_fan": "FullBelow",
    "minecraft:coral_plant": "FullBelow",
    "minecraft:leaf_litter": "FullBelow",
    "minecraft:hanging_roots": "FullAbove",
    "minecraft:ceiling_hanging_sign": "CenterAbove",
    "minecraft:button": "FaceAttached",
    "minecraft:lever": "FaceAttached",
    "minecraft:carpet": "NonAirBelow",
    "minecraft:wool_carpet": "NonAirBelow",
    "minecraft:rail": "RigidBelow",
    "minecraft:powered_rail": "RigidBelow",
    "minecraft:detector_rail": "RigidBelow",
    "minecraft:comparator": "RigidBelow",
    "minecraft:repeater": "RigidBelow",
    "minecraft:pressure_plate": "RigidOrCenterBelow",
    "minecraft:weighted_pressure_plate": "RigidOrCenterBelow",
    "minecraft:lantern": "Lantern",
    "minecraft:weathering_lantern": "Lantern",
    "minecraft:mushroom": "Mushroom",
}

# blocks whose vanilla light emission is not 0, by name (the report has none)
EMISSION = {
    "minecraft:lava": 15,
    "minecraft:flowing_lava": 15,
    "minecraft:glowstone": 15,
    "minecraft:sea_lantern": 15,
    "minecraft:shroomlight": 15,
    "minecraft:jack_o_lantern": 15,
    "minecraft:beacon": 15,
    "minecraft:redstone_lamp": 0,
    "minecraft:campfire": 15,
    "minecraft:soul_campfire": 10,
    "minecraft:torch": 14,
    "minecraft:wall_torch": 14,
    "minecraft:fire": 15,
    "minecraft:soul_fire": 10,
    "minecraft:magma_block": 3,
    "minecraft:crying_obsidian": 10,
    "minecraft:respawn_anchor": 0,
    "minecraft:amethyst_block": 0,
    "minecraft:glow_lichen": 7,
    "minecraft:froglight": 15,
    "minecraft:end_rod": 14,
    "minecraft:lantern": 15,
}

HARDNESS = {
    "minecraft:grass_block": 0.6,
    "minecraft:dirt": 0.5,
    "minecraft:stone": 1.5,
    "minecraft:cobblestone": 2.0,
    "minecraft:sand": 0.5,
    "minecraft:gravel": 0.6,
    "minecraft:oak_log": 2.0,
    "minecraft:oak_leaves": 0.2,
    "minecraft:cactus": 0.4,
    "minecraft:water": 100.0,
    "minecraft:lava": 100.0,
    "minecraft:bedrock": -1.0,
}

FRICTION = {
    "minecraft:ice": 0.98,
    "minecraft:packed_ice": 0.98,
    "minecraft:blue_ice": 0.989,
    "minecraft:frosted_ice": 0.98,
    "minecraft:slime_block": 0.8,
}

# Blocks whose other movement coefficients are not the defaults. The
# 26.3 export (movement-properties.nbt) is the reference for the blocks
# both versions share: honey and soul sand slow you, slime and beds
# bounce, a bed halves the fall distance.
SPEED_FACTOR = {
    "minecraft:honey_block": 0.4,
    "minecraft:soul_sand": 0.4,
}
JUMP_FACTOR = {
    "minecraft:honey_block": 0.5,
}
BOUNCE = {
    "minecraft:slime_block": 1.0,
    **{f"minecraft:{color}_bed": 0.75 for color in (
        "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink",
        "gray", "light_gray", "cyan", "purple", "blue", "brown", "green",
        "red", "black",
    )},
}
FALL_DISTANCE_REDUCTION = {
    **{f"minecraft:{color}_bed": 0.5 for color in (
        "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink",
        "gray", "light_gray", "cyan", "purple", "blue", "brown", "green",
        "red", "black",
    )},
}

# Every 1.21.11 leaf block: `Blocks.leavesProperties` is shared by the tinted,
# untinted and mangrove classes, so all of them are `LeavesBlock` subclasses
# with `.noOcclusion()` and `getLightBlock` 1.
LEAVES_TYPES = {
    "minecraft:tinted_particle_leaves",
    "minecraft:untinted_particle_leaves",
    "minecraft:mangrove_leaves",
}

# Block types that vanilla builds with `.noOcclusion()` (or its `ofFullCopy`
# descendants): their occlusion shape stays empty, so `state.canOcclude()` and
# `state.isSolidRender()` are both false however full the drawn model is. A
# full-cube model does not imply a full occlusion shape: glass, ice, honey and
# slime draw a whole cube yet never hide a neighbour's face. Registering them
# as solid here would cull the faces of the blocks beside them (holes in the
# terrain, sky seen through glass) and dampen light like stone.
# `waxed_*copper_grate` copies `copper_grate`'s properties, so its type
# (`waterlogged_transparent`) carries the same answer.
# `stained_glass` is `StainedGlassBlock extends TransparentBlock`, registered
# with `.noOcclusion()` too, so a coloured pane of glass keeps its neighbours'
# faces exactly like clear glass.
NO_OCCLUSION_TYPES = {
    "minecraft:transparent",
    "minecraft:stained_glass",
    "minecraft:tinted_glass",
    "minecraft:ice",
    # `blue_ice` is a `HalfTransparentBlock`, registered `.noOcclusion()` like
    # ice; it draws a full cube but never hides a neighbour's face.
    "minecraft:half_transparent",
    "minecraft:frosted_ice",
    "minecraft:slime",
    "minecraft:honey",
    "minecraft:weathering_copper_grate",
    "minecraft:waterlogged_transparent",
    "minecraft:beacon",
    "minecraft:spawner",
    "minecraft:trial_spawner",
    "minecraft:vault",
    "minecraft:test_instance",
}
# Blocks that call `.noOcclusion()` on their own registration rather than
# sharing a whole type. Leaves are covered by `LEAVES_TYPES` instead: 1.21.11's
# `Blocks.leavesProperties` calls `.noOcclusion()` for every leaf block, so no
# leaf stays solid however full its model is.
NO_OCCLUSION_NAMES = set()

# `SkipRendering` (`render-definitions.json`'s `rule`) by block type, as
# 26.3's Java exporter answers it from each `Block`'s `skipRendering`.
# `same_block`: a face between two blocks of the same type is hidden (glass,
# stained glass, ice, blue ice, frosted ice, slime, honey, copper grate,
# tinted glass, powder snow) — without it two adjacent panes each draw the
# shared face and the seam shows through. `bars`: a face between two of the
# type is hidden only when their connections line up (glass panes, copper and
# iron bars). `leaves`: opaque leaves skip their interior faces. `liquid`:
# water and lava. `mangrove_roots`: its own rule. Everything else is `never`.
SAME_BLOCK_TYPES = {
    "minecraft:transparent",
    "minecraft:stained_glass",
    "minecraft:tinted_glass",
    "minecraft:ice",
    "minecraft:blue_ice",
    "minecraft:half_transparent",
    "minecraft:frosted_ice",
    "minecraft:slime",
    "minecraft:honey",
    "minecraft:weathering_copper_grate",
    "minecraft:waterlogged_transparent",
    "minecraft:powder_snow",
}
BARS_TYPES = {
    "minecraft:iron_bars",
    "minecraft:stained_glass_pane",
    "minecraft:weathering_copper_bar",
}
LIQUID_TYPES = {"minecraft:liquid"}
MANGROVE_ROOTS_TYPES = {"minecraft:mangrove_roots"}


def render_rule(kind):
    """`SkipRendering` for a block definition type (see the sets above). The
    bars tag is separate (`minecraft:bars` membership); a `bars` rule only says
    the shared face is hidden when both blocks connect."""
    if kind in LEAVES_TYPES:
        return "leaves"
    if kind in LIQUID_TYPES:
        return "liquid"
    if kind in MANGROVE_ROOTS_TYPES:
        return "mangrove_roots"
    if kind in SAME_BLOCK_TYPES:
        return "same_block"
    if kind in BARS_TYPES:
        return "bars"
    return "never"


# `TransparentBlock.propagatesSkylightDown` is true, and `StainedGlassBlock`
# inherits it; every other no-occlusion cube keeps `BlockBehaviour`'s default
# (full shape -> false). Matched by type so every coloured pane is covered.
PROPAGATES_SKYLIGHT_TYPES = {"minecraft:transparent", "minecraft:stained_glass"}

# `TintedGlassBlock.getLightBlock` returns 15 and `propagatesSkylightDown`
# false, while its occlusion shape stays empty like glass: it is see-through
# but blocks all light instead of dimming it by one.
LIGHT_BLOCKING_NAMES = {"minecraft:tinted_glass"}

# `WallBlock.propagatesSkylightDown` returns `!WATERLOGGED` and nothing else: a
# dry wall of any shape passes the sky down, while a waterlogged one takes
# `BlockBehaviour`'s default, which denies it under a full model. The wall's
# arms are never full, so only the `up=true` post is affected.
WATERLOGGED_SKYLIGHT_TYPES = {"minecraft:wall"}

# The sign families: `AbstractSignBlock.propagatesSkylightDown` is
# `!WATERLOGGED`, while the hanging signs never override it and read their
# own shape instead.
SIGN_TYPES = {
    "minecraft:standing_sign",
    "minecraft:wall_sign",
    "minecraft:ceiling_hanging_sign",
    "minecraft:wall_hanging_sign",
}
# Families whose `propagatesSkylightDown` depends on the state's shape or on a
# flag other than the block's, so per-state model geometry has to answer it:
# `WallBlock` and `AbstractSignBlock` (`!WATERLOGGED`), the hanging signs and
# every waterlogged state (`BlockBehaviour`'s default, i.e. the state's own
# `blockShapeOccludesSky`), `ShulkerBoxBlock` (always false).
SHAPED_SKYLIGHT_TYPES = WATERLOGGED_SKYLIGHT_TYPES | SIGN_TYPES | {"minecraft:shulker_box"}

# Blocks whose drawn model fills the block on some axes yet whose real
# collision/occlusion shape is narrower: `full_cube` reads the model, so a
# full-bbox element would wrongly make them full, occluding cubes. `CactusBlock`
# draws a full 16x16 down/up element (so its top and bottom cull faces work)
# but is `Block.column(14.0, 0.0, 16.0)` for its shape and
# `Block.column(14.0, 0.0, 15.0)` for its collision: it occludes nothing, and
# marking it solid culls the side faces of every block it touches (holes beside
# a cactus) and dims light like stone. The map names the box (`[min_x, min_y,
# min_z, max_x, max_y, max_z]` in block fractions) the state's `getShape`
# returns; the collision uses the same footprint.
MODEL_FULL_SHAPE_PARTIAL = {
    "minecraft:cactus": [1.0 / 16, 0.0, 1.0 / 16, 15.0 / 16, 1.0, 15.0 / 16],
}
# Blocks registered with `.randomTicks()` that are neither leaves nor plants
# (so they would otherwise never tick): cactus grows taller on a random tick.
RANDOM_TICK_NAMES = {"minecraft:cactus"}

PLANT_TYPES = NON_FULL_TYPES

TAG_END = 0
TAG_BYTE = 1
TAG_INT = 3
TAG_FLOAT = 5
TAG_LONG = 4
TAG_DOUBLE = 6
TAG_BYTE_ARRAY = 7
TAG_STRING = 8
TAG_LIST = 9
TAG_COMPOUND = 10
TAG_INT_ARRAY = 11
TAG_LONG_ARRAY = 12


def nbt_string(text):
    data = text.encode("utf-8")
    return struct.pack(">H", len(data)) + data


def nbt_payload(tag):
    kind, value = tag
    if kind == TAG_BYTE:
        return struct.pack(">b", value)
    if kind == TAG_INT:
        return struct.pack(">i", value)
    if kind == TAG_LONG:
        return struct.pack(">q", value)
    if kind == TAG_FLOAT:
        return struct.pack(">I", struct.unpack(">I", struct.pack(">f", value))[0])
    if kind == TAG_DOUBLE:
        return struct.pack(">d", value)
    if kind == TAG_STRING:
        return nbt_string(value)
    if kind == TAG_BYTE_ARRAY:
        return struct.pack(">i", len(value)) + bytes(value)
    if kind == TAG_INT_ARRAY:
        return struct.pack(">i", len(value)) + struct.pack(">%di" % len(value), *value)
    if kind == TAG_LONG_ARRAY:
        return struct.pack(">i", len(value)) + struct.pack(">%dq" % len(value), *value)
    if kind == TAG_LIST:
        element, items = value
        return struct.pack(">bi", element, len(items)) + b"".join(nbt_payload(i) for i in items)
    if kind == TAG_COMPOUND:
        out = b""
        for name, child in value:
            out += struct.pack(">b", child[0]) + nbt_string(name) + nbt_payload(child)
        return out + b"\x00"
    raise ValueError(f"unsupported tag {kind}")


def write_nbt(path, tag):
    # A named root: TAG_Compound, empty name, then the payload.
    path.write_bytes(b"\x0a\x00\x00" + nbt_payload(tag))


def state_tag(name, properties):
    fields = [("id", (TAG_STRING, name))]
    if properties:
        fields.append(
            ("properties", (TAG_COMPOUND, [(k, (TAG_STRING, str(v))) for k, v in properties.items()]))
        )
    return (TAG_COMPOUND, fields)


def model_name(value):
    return value.split(":", 1)[1] if ":" in value else value


class Models:
    def __init__(self, assets):
        self.assets = assets
        self.cache = {}

    def load(self, name):
        name = model_name(name)
        if name in self.cache:
            return self.cache[name]
        path = self.assets / "models" / (name + ".json")
        data = json.loads(path.read_text(encoding="utf-8")) if path.is_file() else None
        self.cache[name] = data
        return data

    def elements(self, name):
        seen = set()
        while name:
            name = model_name(name)
            if name in seen:
                return None
            seen.add(name)
            model = self.load(name)
            if model is None:
                return None
            if model.get("elements"):
                return model["elements"]
            name = model.get("parent")
        return None


def full_cube(elements):
    if not elements:
        return False
    filled = [[[False] * 16 for _ in range(16)] for _ in range(16)]
    for element in elements:
        if element.get("rotation"):
            return False
        start = element.get("from")
        end = element.get("to")
        if not start or not end:
            continue
        low = [max(0, min(16, int(round(v)))) for v in start]
        high = [max(0, min(16, int(round(v)))) for v in end]
        for x in range(low[0], high[0]):
            for y in range(low[1], high[1]):
                for z in range(low[2], high[2]):
                    filled[x][y][z] = True
    return all(cell for plane in filled for row in plane for cell in row)


def outline_boxes(elements):
    boxes = []
    for element in elements or []:
        start = element.get("from")
        end = element.get("to")
        if not start or not end or element.get("rotation"):
            continue
        boxes.append([v / 16.0 for v in start] + [v / 16.0 for v in end])
    return boxes


# Block families whose vanilla `getCollisionShape` is empty even though their
# model has geometry (flowers and torches are drawn, not walked into).  Blocks
# whose model is flat (rails, wire, vines, crops) already come out
# empty from the voxel fill; listing them keeps the intent explicit.
NO_COLLISION_TYPES = {
    "minecraft:air",
    "minecraft:liquid",
    "minecraft:torch",
    "minecraft:wall_torch",
    "minecraft:redstone_torch",
    "minecraft:redstone_wall_torch",
    "minecraft:flower",
    "minecraft:tall_flower",
    "minecraft:flower_bed",
    "minecraft:sapling",
    "minecraft:grass",
    "minecraft:tall_grass",
    "minecraft:double_plant",
    "minecraft:crop",
    "minecraft:beetroot",
    "minecraft:carrot",
    "minecraft:potato",
    "minecraft:nether_wart",
    "minecraft:stem",
    "minecraft:attached_stem",
    "minecraft:sugar_cane",
    "minecraft:kelp",
    "minecraft:kelp_plant",
    "minecraft:seagrass",
    "minecraft:tall_seagrass",
    "minecraft:waterlily",
    "minecraft:lily_pad",
    "minecraft:vine",
    "minecraft:rail",
    "minecraft:powered_rail",
    "minecraft:detector_rail",
    "minecraft:redstone_wire",
    "minecraft:tripwire",
    "minecraft:trip_wire_hook",
    "minecraft:coral_plant",
    "minecraft:coral_fan",
    "minecraft:coral_wall_fan",
    "minecraft:base_coral_plant",
    "minecraft:base_coral_fan",
    "minecraft:base_coral_wall_fan",
    "minecraft:mushroom",
    "minecraft:fungus",
    "minecraft:roots",
    "minecraft:nether_sprouts",
    "minecraft:cave_vines",
    "minecraft:cave_vines_plant",
    "minecraft:twisting_vines",
    "minecraft:twisting_vines_plant",
    "minecraft:weeping_vines",
    "minecraft:weeping_vines_plant",
    "minecraft:glow_lichen",
    "minecraft:multiface",
    "minecraft:sculk_vein",
    "minecraft:leaf_litter",
    "minecraft:short_dry_grass",
    "minecraft:tall_dry_grass",
    "minecraft:dry_vegetation",
    "minecraft:bush",
    "minecraft:firefly_bush",
    "minecraft:eyeblossom",
    "minecraft:wither_rose",
    "minecraft:spore_blossom",
    "minecraft:hanging_roots",
    "minecraft:hanging_moss",
    "minecraft:big_dripleaf_stem",
    "minecraft:bamboo_sapling",
}


def _variant_matches(key, properties):
    """A blockstate `variants` key (``facing=east,half=bottom``) matches the
    state when every pair it names has that value; extra state properties
    (waterlogged, ...) do not take part."""
    if not key:
        return True
    for pair in key.split(","):
        name, _, value = pair.partition("=")
        if properties.get(name) != value:
            return False
    return True


def _condition_matches(when, properties):
    if when is None:
        return True
    if isinstance(when, list):
        return any(_condition_matches(item, properties) for item in when)
    if "OR" in when:
        return _condition_matches(when["OR"], properties)
    if "AND" in when:
        return _condition_matches(when["AND"], properties)
    for name, expected in when.items():
        actual = properties.get(name)
        if isinstance(expected, list):
            if actual not in expected:
                return False
        elif actual != expected:
            return False
    return True


def state_entries(blockstates, properties):
    """The model apply entries whose variant or multipart condition the state
    selects, which is what `BlockStateModelLoader` resolves for one state."""
    entries = []
    for key, variant in (blockstates.get("variants") or {}).items():
        if _variant_matches(key, properties):
            entries.extend(variant if isinstance(variant, list) else [variant])
    for part in blockstates.get("multipart") or []:
        if not _condition_matches(part.get("when"), properties):
            continue
        apply = part.get("apply") or {}
        for entry in apply if isinstance(apply, list) else [apply]:
            if _condition_matches(entry.get("when"), properties):
                entries.append(entry)
    return entries


def _rotated_box(box, x_degrees, y_degrees):
    """A model box after the variant's `x`/`y` rotation (quarter turns about
    the block center, x before y as the model loader applies them)."""
    corners = []
    for x in (box[0], box[3]):
        for y in (box[1], box[4]):
            for z in (box[2], box[5]):
                point = (x, y, z)
                for _ in range((x_degrees // 90) % 4):
                    point = (point[0], 1.0 - point[2], point[1])
                for _ in range((y_degrees // 90) % 4):
                    point = (1.0 - point[2], point[1], point[0])
                corners.append(point)
    low = [min(c[i] for c in corners) for i in range(3)]
    high = [max(c[i] for c in corners) for i in range(3)]
    return low + high


def _fill_cells(cells, box):
    sizes = [len(cells), len(cells[0]), len(cells[0][0])]
    low = [max(0, min(sizes[i], int(round(box[i] * 16)))) for i in range(3)]
    high = [max(0, min(sizes[i], int(round(box[i + 3] * 16)))) for i in range(3)]
    for x in range(low[0], high[0]):
        for y in range(low[1], high[1]):
            for z in range(low[2], high[2]):
                cells[x][y][z] = True


def ceiling_hanging_sign_boxes(rotation):
    """`CeilingHangingSignBlock.getShape`.

    Cardinal `rotation` segments (0/4/8/12, `RotationSegment.convertToSegment`)
    read `Shapes.rotateHorizontal(Block.column(14, 2, 0, 10))`. Every other
    segment misses that map and falls back to `Block.column(10, 0, 16)`.
    `attached` does not change the shape.
    """
    segment = int(rotation)
    # `column(14, 2, 0, 10)` = box(1, 0, 7, 15, 10, 9): wide on X, thin on Z.
    # A quarter turn swaps the axes; 180° leaves it unchanged.
    if segment in (0, 8):
        return [[1.0 / 16, 0.0, 7.0 / 16, 15.0 / 16, 10.0 / 16, 9.0 / 16]]
    if segment in (4, 12):
        return [[7.0 / 16, 0.0, 1.0 / 16, 9.0 / 16, 10.0 / 16, 15.0 / 16]]
    return column_box(10, 0, 16)


def wall_hanging_sign_boxes(facing):
    """`WallHangingSignBlock.getShape` for one facing.

    `SHAPES` is `rotateHorizontalAxis` of the Z-axis union: the plank
    `column(16, 4, 14, 16)` and the chains `column(14, 2, 0, 10)`. North and
    south share the Z axis; east and west the X axis. Collision is the plank
    alone; the pick ray uses this union.
    """
    plank = [0.0, 14.0 / 16, 6.0 / 16, 1.0, 1.0, 10.0 / 16]
    chains = [1.0 / 16, 0.0, 7.0 / 16, 15.0 / 16, 10.0 / 16, 9.0 / 16]
    if facing in ("east", "west"):
        return [_rotate_horizontal(plank, "east"), _rotate_horizontal(chains, "east")]
    return [plank, chains]


def column_box(width, y0, y1):
    """`Block.column(width, y0, y1)` in block space.

    `column` builds `box(8 - width/2, y0, 8 - width/2, 8 + width/2, y1, 8 + width/2)`
    in pixels. The pick ray and break crumbs read this, not the drawn model.
    """
    half = width / 32.0
    return [[0.5 - half, y0 / 16.0, 0.5 - half, 0.5 + half, y1 / 16.0, 0.5 + half]]


def _named(shape, *shorts):
    return {f"minecraft:{short}": shape for short in shorts}


# A rotated `cross` model has no axis-aligned element, so `outline_boxes` is
# empty and the block cannot be targeted. These are the classes' own
# `getShape`, from 1.21.11, used only when the model produced no box.
# A `"full"` entry is `Shapes.block()`: the class does not override `getShape`.
CROSS_PICK_SHAPES = {}
CROSS_PICK_SHAPES.update(_named(
    (6, 0, 10),
    # `FlowerBlock.SHAPE`.
    "dandelion", "torchflower", "poppy", "blue_orchid", "allium", "azure_bluet",
    "red_tulip", "orange_tulip", "white_tulip", "pink_tulip", "oxeye_daisy",
    "cornflower", "wither_rose", "lily_of_the_valley", "open_eyeblossom",
    "closed_eyeblossom",
))
CROSS_PICK_SHAPES.update(_named(
    (12, 0, 12),
    # `SaplingBlock.SHAPE`.
    "oak_sapling", "spruce_sapling", "birch_sapling", "jungle_sapling",
    "acacia_sapling", "cherry_sapling", "dark_oak_sapling", "pale_oak_sapling",
))
CROSS_PICK_SHAPES.update(_named(
    (12, 0, 13),
    # `TallGrassBlock.SHAPE` (short_grass, fern) and `DryVegetationBlock.SHAPE`.
    "short_grass", "fern", "dead_bush",
))
CROSS_PICK_SHAPES.update(_named((16, 0, 13), "bush"))  # BushBlock
CROSS_PICK_SHAPES.update(_named((12, 0, 10), "short_dry_grass"))  # ShortDryGrassBlock
CROSS_PICK_SHAPES.update(_named((14, 0, 16), "tall_dry_grass"))  # TallDryGrassBlock
CROSS_PICK_SHAPES.update(_named((6, 0, 6), "brown_mushroom", "red_mushroom"))  # MushroomBlock
CROSS_PICK_SHAPES.update(_named((8, 0, 9), "crimson_fungus", "warped_fungus"))  # FungusBlock
CROSS_PICK_SHAPES.update(_named((12, 0, 13), "crimson_roots", "warped_roots"))  # RootsBlock
CROSS_PICK_SHAPES.update(_named((12, 0, 3), "nether_sprouts"))  # NetherSproutsBlock
CROSS_PICK_SHAPES.update(_named((14, 0, 12), "cactus_flower"))  # CactusFlowerBlock
CROSS_PICK_SHAPES.update(_named((10, 0, 10), "dried_ghast"))  # DriedGhastBlock.column(10, 10, 0, 10)
CROSS_PICK_SHAPES.update(_named(
    (10, 0, 14),
    # CopperGolemStatueBlock.column(10, 0, 14), including the weathering type.
    "copper_golem_statue", "weathering_copper_golem_statue",
))
CROSS_PICK_SHAPES.update(_named((12, 10, 16), "hanging_roots"))  # HangingRootsBlock
CROSS_PICK_SHAPES.update(_named(
    "full",
    # `TallFlowerBlock` / `DoublePlantBlock` / `FireflyBushBlock` keep
    # `Shapes.block()`.
    "sunflower", "lilac", "rose_bush", "peony", "tall_grass", "large_fern",
    "pitcher_plant", "firefly_bush",
))
CROSS_PICK_SHAPES["minecraft:pale_hanging_moss"] = "moss"
CROSS_PICK_SHAPES.update(_named((12, 0, 16), "sugar_cane"))  # SugarCaneBlock
CROSS_PICK_SHAPES.update(_named((16, 0, 9), "kelp"))  # KelpBlock
CROSS_PICK_SHAPES["minecraft:kelp_plant"] = "full"  # KelpPlantBlock: Shapes.block()
CROSS_PICK_SHAPES.update(_named((12, 0, 15), "coral_plant", "base_coral_plant"))
CROSS_PICK_SHAPES.update(_named((12, 0, 4), "coral_fan", "base_coral_fan"))
CROSS_PICK_SHAPES.update(_named((8, 0, 12), "bamboo_sapling"))  # BambooSaplingBlock
CROSS_PICK_SHAPES.update(_named((8, 9, 16), "weeping_vines"))
CROSS_PICK_SHAPES.update(_named((14, 0, 16), "weeping_vines_plant"))
CROSS_PICK_SHAPES.update(_named((8, 0, 15), "twisting_vines"))
CROSS_PICK_SHAPES.update(_named((8, 0, 16), "twisting_vines_plant"))
CROSS_PICK_SHAPES.update(_named((14, 0, 16), "cave_vines", "cave_vines_plant"))


def _rotate_all(box, facing):
    """`Shapes.rotateAll` of a north-facing box onto `facing`.

    Horizontal turns are `rotateHorizontal`. Up is `BLOCK_ROT_X_270` (new Y is
    the flipped old Z, new Z the old Y). Down is `BLOCK_ROT_X_90`.
    """
    facing = facing or "north"
    if facing in _HORIZONTAL_ORDER:
        return _rotate_horizontal(box, facing)
    x0, y0, z0, x1, y1, z1 = box
    if facing == "up":
        return [x0, 1.0 - z1, y0, x1, 1.0 - z0, y1]
    if facing == "down":
        return [x0, z0, 1.0 - y1, x1, z1, 1.0 - y0]
    return list(box)


def _box_z(x_width, y0, y1, z0, z1):
    """`Block.boxZ(xWidth, y0, y1, z0, z1)` in block space."""
    half = x_width / 32.0
    return [0.5 - half, y0 / 16.0, z0 / 16.0, 0.5 + half, y1 / 16.0, z1 / 16.0]


# `AmethystClusterBlock` is constructed with (height, width). The report's
# definition carries the same pair; these are the four registrations in Blocks.
_AMETHYST_SIZE = {
    "minecraft:amethyst_cluster": (10.0, 7.0),
    "minecraft:large_amethyst_bud": (10.0, 5.0),
    "minecraft:medium_amethyst_bud": (10.0, 4.0),
    "minecraft:small_amethyst_bud": (8.0, 3.0),
}
_MANGROVE_MIN_Y = (13, 10, 7, 3, 0)


def _class_pick_boxes(name, properties):
    """`getShape` for a rotated model whose elements `outline_boxes` skips."""
    properties = properties or {}
    if name in (
        "minecraft:wall_torch",
        "minecraft:redstone_wall_torch",
        "minecraft:soul_wall_torch",
        "minecraft:copper_wall_torch",
    ):
        # `WallTorchBlock`: rotateHorizontal(boxZ(5, 3, 13, 11, 16)).
        north = _box_z(5.0, 3.0, 13.0, 11.0, 16.0)
        return [_rotate_horizontal(north, properties.get("facing", "north"))]
    if name in ("minecraft:coral_wall_fan", "minecraft:base_coral_wall_fan"):
        # `BaseCoralWallFanBlock`: rotateHorizontal(boxZ(16, 8, 5, 16)).
        north = _box_z(16.0, 4.0, 12.0, 5.0, 16.0)
        return [_rotate_horizontal(north, properties.get("facing", "north"))]
    if name == "minecraft:big_dripleaf_stem":
        # column(6, 0, 16).move(0, 0, 0.25), then rotateHorizontal.
        north = [5.0 / 16, 0.0, 9.0 / 16, 11.0 / 16, 1.0, 15.0 / 16]
        return [_rotate_horizontal(north, properties.get("facing", "north"))]
    if name in _AMETHYST_SIZE:
        width, height = _AMETHYST_SIZE[name]
        half = width / 2.0
        # rotateAll(boxZ(width, 16 - height, 16)); default facing is up.
        north = _box_z(width, 8.0 - half, 8.0 + half, 16.0 - height, 16.0)
        return [_rotate_all(north, properties.get("facing", "up"))]
    if name == "minecraft:pointed_dripstone":
        thickness = properties.get("thickness", "tip")
        if thickness == "tip_merge":
            return column_box(6, 0, 16)
        if thickness == "tip":
            if properties.get("vertical_direction") == "down":
                return column_box(6, 5, 16)
            return column_box(6, 0, 11)
        return {
            "frustum": column_box(8, 0, 16),
            "middle": column_box(10, 0, 16),
            "base": column_box(12, 0, 16),
        }.get(thickness)
    if name == "minecraft:stem":
        age = int(properties.get("age", "0"))
        return column_box(2, 0, 2 + age * 2)
    if name == "minecraft:mangrove_propagule":
        age = int(properties.get("age", "0")) if properties.get("hanging") == "true" else 4
        return column_box(2, _MANGROVE_MIN_Y[age], 16)
    if name == "minecraft:ladder":
        # `LadderBlock.SHAPES = rotateHorizontal(Block.boxZ(16, 13, 16))`
        # = box(0, 0, 13, 16, 16, 16). The model is a zero-thick plane, so the
        # pick and the break crumbs missed the 3-pixel slab on the wall.
        north = [0.0, 0.0, 13.0 / 16, 1.0, 1.0, 1.0]
        return [_rotate_horizontal(north, properties.get("facing", "north"))]
    if name in ("minecraft:attached_melon_stem", "minecraft:attached_pumpkin_stem"):
        # `AttachedStemBlock.SHAPES = rotateHorizontal(boxZ(4, 0, 10, 0, 10))`.
        north = _box_z(4.0, 0.0, 10.0, 0.0, 10.0)
        return [_rotate_horizontal(north, properties.get("facing", "north"))]
    if name == "minecraft:brewing_stand":
        # `BrewingStandBlock.SHAPE = or(column(2, 2, 14), column(14, 0, 2))`.
        # Bottle elements in the model are not part of `getShape`.
        return column_box(2, 2, 14) + column_box(14, 0, 2)
    if name == "minecraft:conduit":
        # `Block.cube(6)` = box(5, 5, 5, 11, 11, 11).
        return [[5.0 / 16, 5.0 / 16, 5.0 / 16, 11.0 / 16, 11.0 / 16, 11.0 / 16]]
    if name == "minecraft:structure_void":
        # `StructureVoidBlock.SHAPE = Block.cube(6)`. The block draws nothing,
        # so a model outline is empty and the pick ray missed it.
        return [[5.0 / 16, 5.0 / 16, 5.0 / 16, 11.0 / 16, 11.0 / 16, 11.0 / 16]]
    return None


def cross_pick_boxes(name, properties):
    """The class `getShape` for a cross-model block, or None if it has none."""
    spec = CROSS_PICK_SHAPES.get(name)
    if spec == "full":
        return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
    if spec == "moss":
        # `HangingMossBlock`: the tip starts two pixels up.
        if (properties or {}).get("tip") == "true":
            return column_box(14, 2, 16)
        return column_box(14, 0, 16)
    properties = properties or {}
    if name == "minecraft:standing_sign":
        # `SignBlock.getShape = Block.column(8, 0, 16)`, rotation-invariant.
        return column_box(8, 0, 16)
    if name == "minecraft:wall_sign":
        # `WallSignBlock`: boxZ(16, 4.5, 12.5, 14, 16) turned to the facing.
        base = [0.0, 4.5 / 16, 14.0 / 16, 1.0, 12.5 / 16, 1.0]
        return [_rotate_horizontal(base, properties.get("facing", "north"))]
    if name in ("minecraft:chain", "minecraft:weathering_copper_chain"):
        # `ChainBlock`: a 3/16 bar the whole length of `axis`.
        axis = properties.get("axis", "y")
        if axis == "x":
            return [[0.0, 6.5 / 16, 6.5 / 16, 1.0, 9.5 / 16, 9.5 / 16]]
        if axis == "z":
            return [[6.5 / 16, 6.5 / 16, 0.0, 9.5 / 16, 9.5 / 16, 1.0]]
        return [[6.5 / 16, 0.0, 6.5 / 16, 9.5 / 16, 1.0, 9.5 / 16]]
    if name == "minecraft:ceiling_hanging_sign":
        return ceiling_hanging_sign_boxes(properties.get("rotation", "0"))
    if name == "minecraft:wall_hanging_sign":
        return wall_hanging_sign_boxes(properties.get("facing", "north"))
    if spec:
        return column_box(*spec)
    return _class_pick_boxes(name, properties)


def wall_pick_shape(properties):
    """`WallBlock.getShape`: the post and each low/tall side of 1.21.11."""
    properties = properties or {}
    boxes = []
    if properties.get("up") == "true":
        boxes.append([0.25, 0.0, 0.25, 0.75, 1.0, 0.75])
    for side in ("north", "east", "south", "west"):
        value = properties.get(side, "none")
        if value == "none":
            continue
        top = 1.0 if value == "tall" else 14.0 / 16.0
        north = [5.0 / 16.0, 0.0, 0.0, 11.0 / 16.0, top, 11.0 / 16.0]
        boxes.append(_rotate_horizontal(north, side))
    return boxes


MULTIFACE_KINDS = {
    "minecraft:glow_lichen",
    "minecraft:multiface",
    "minecraft:sculk_vein",
}

_MULTIFACE_FACE_BOXES = {
    "down": [0.0, 0.0, 0.0, 1.0, 1.0 / 16.0, 1.0],
    "up": [0.0, 15.0 / 16.0, 0.0, 1.0, 1.0, 1.0],
    "north": [0.0, 0.0, 0.0, 1.0, 1.0, 1.0 / 16.0],
    "south": [0.0, 0.0, 15.0 / 16.0, 1.0, 1.0, 1.0],
    "west": [0.0, 0.0, 0.0, 1.0 / 16.0, 1.0, 1.0],
    "east": [15.0 / 16.0, 0.0, 0.0, 1.0, 1.0, 1.0],
}


def multiface_pick_shape(properties):
    """`MultifaceBlock.getShape`: one 1/16 face per true direction."""
    properties = properties or {}
    boxes = [
        _MULTIFACE_FACE_BOXES[face]
        for face in _MULTIFACE_FACE_BOXES
        if properties.get(face) == "true"
    ]
    return boxes or [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


def gate_pick_shape(properties):
    """`FenceGateBlock.getShape`: a 4 px panel, lowered when `in_wall`."""
    properties = properties or {}
    top = 13.0 / 16.0 if properties.get("in_wall") == "true" else 1.0
    if properties.get("facing") in ("east", "west"):
        return [[6.0 / 16.0, 0.0, 0.0, 10.0 / 16.0, top, 1.0]]
    return [[0.0, 0.0, 6.0 / 16.0, 1.0, top, 10.0 / 16.0]]


BAR_KINDS = {"minecraft:iron_bars", "minecraft:weathering_copper_bar"}


def bars_pick_shape(properties):
    """`IronBarsBlock.getShape`: a 2 px core plus arms to connected faces."""
    properties = properties or {}
    boxes = [[7.0 / 16.0, 0.0, 7.0 / 16.0, 9.0 / 16.0, 1.0, 9.0 / 16.0]]
    arm = [7.0 / 16.0, 0.0, 0.0, 9.0 / 16.0, 1.0, 8.0 / 16.0]
    for side in ("north", "east", "south", "west"):
        if properties.get(side) == "true":
            boxes.append(_rotate_horizontal(arm, side))
    return boxes


FIRE_KINDS = {"minecraft:fire", "minecraft:soul_fire"}


def fire_pick_shape(properties):
    """`FireBlock.makeShapes`: a 1 px plate on every burning face, or a flat
    bottom plate when none burns. `BaseFireBlock.SHAPE = column(16, 0, 1)` is
    the empty answer. The drawn cross model's zero-thick planes gave neither
    the cursor nor the break crumbs a shape to hit."""
    properties = properties or {}
    panel = _box_z(16.0, 0.0, 16.0, 0.0, 1.0)
    boxes = [
        _rotate_all(panel, side)
        for side in ("north", "east", "south", "west", "up")
        if properties.get(side) == "true"
    ]
    return boxes or [[0.0, 0.0, 0.0, 1.0, 1.0 / 16.0, 1.0]]


REDSTONE_WIRE_KINDS = {"minecraft:redstone_wire"}


def redstone_wire_pick_shape(properties):
    """`RedStoneWireBlock.makeShapes`: a 10 px center plate, a flat 8 px run
    toward each `side`/`up` neighbour and a rising strip for `up`. `power`
    does not change the shape. The model's thin 1/160 cross planes gave the
    cursor and the break crumbs nothing to hit."""
    properties = properties or {}
    boxes = list(column_box(10, 0, 1))
    flat = _box_z(10.0, 0.0, 1.0, 0.0, 8.0)
    rising = _box_z(10.0, 0.0, 16.0, 0.0, 1.0)
    for side in ("north", "east", "south", "west"):
        value = properties.get(side, "none")
        if value in ("side", "up"):
            boxes.append(_rotate_horizontal(flat, side))
        if value == "up":
            boxes.append(_rotate_horizontal(rising, side))
    return boxes


BIG_DRIPLEAF_KINDS = {"minecraft:big_dripleaf"}


def big_dripleaf_pick_shape(properties):
    """`BigDripleafBlock.makeShapes`: a stem from `column(6,0,13).move(0,0,0.25)`
    (a 4 px shift on z before rotating) plus a leaf column from 11 px up to 15
    px, 13 px for `partial`, and nothing for `full`."""
    properties = properties or {}
    tilt = str(properties.get("tilt", "NONE")).upper()
    leaf = []
    if tilt in ("NONE", "UNSTABLE"):
        leaf = [[0.0, 11 / 16, 0.0, 1.0, 15 / 16, 1.0]]
    elif tilt == "PARTIAL":
        leaf = [[0.0, 11 / 16, 0.0, 1.0, 13 / 16, 1.0]]
    stem = _rotate_horizontal(
        [5 / 16, 0.0, 9 / 16, 11 / 16, 13 / 16, 15 / 16],
        properties.get("facing", "north"),
    )
    return leaf + [stem]


TURTLE_EGG_KINDS = {"minecraft:turtle_egg"}


def turtle_egg_pick_shape(properties):
    """`TurtleEggBlock.getShape`: a single egg is an offset 9x7 box, a nest of
    two or more is the 14 px column. `hatch` does not change the pick box."""
    properties = properties or {}
    if int(properties.get("eggs", "1")) == 1:
        return [[3 / 16, 0.0, 3 / 16, 12 / 16, 7 / 16, 12 / 16]]
    return column_box(14, 0, 7)


LECTERN_KINDS = {"minecraft:lectern"}


def lectern_pick_shape(properties):
    """`LecternBlock.SHAPES = rotateHorizontal(or(column(16,0,2),
    column(8,2,14), boxZ(16,10,14,1,5.333333), boxZ(16,12,16,5.333333,
    9.666667), boxZ(16,14,18,9.666667,14)))`: the desk's top rises above the
    block. Neither `has_book` nor `powered` changes the pick box."""
    properties = properties or {}
    boxes = [
        [0.0, 0.0, 0.0, 1.0, 2 / 16, 1.0],
        [4 / 16, 2 / 16, 4 / 16, 12 / 16, 14 / 16, 12 / 16],
        [0.0, 10 / 16, 1 / 16, 1.0, 14 / 16, 5.333333 / 16],
        [0.0, 12 / 16, 5.333333 / 16, 1.0, 1.0, 9.666667 / 16],
        [0.0, 14 / 16, 9.666667 / 16, 1.0, 18 / 16, 14 / 16],
    ]
    return [_rotate_horizontal(box, properties.get("facing", "north")) for box in boxes]


def shelf_pick_shape(properties):
    """`ShelfBlock.SHAPES`: the back plate, bottom lip and top lip, by facing.

    The chain and powered state change the model, not the pick box.
    """
    base = [
        [0.0, 12 / 16, 11 / 16, 1.0, 1.0, 13 / 16],
        [0.0, 0.0, 13 / 16, 1.0, 1.0, 1.0],
        [0.0, 0.0, 11 / 16, 1.0, 4 / 16, 13 / 16],
    ]
    facing = (properties or {}).get("facing", "north")
    return union_boxes([_rotate_horizontal(box, facing) for box in base])


def bed_pick_shape(properties):
    """`BedBlock.SHAPES`: a 3x9 mat with the two raised foot posts.

    The head turns with `facing` and the foot with its opposite.
    """
    properties = properties or {}
    base = [
        [0.0, 3 / 16, 0.0, 1.0, 9 / 16, 1.0],
        [0.0, 0.0, 0.0, 3 / 16, 3 / 16, 3 / 16],
        [13 / 16, 0.0, 0.0, 1.0, 3 / 16, 3 / 16],
    ]
    facing = properties.get("facing", "north")
    opposite = {
        "north": "south",
        "south": "north",
        "east": "west",
        "west": "east",
    }
    direction = facing if properties.get("part") == "head" else opposite[facing]
    return union_boxes([_rotate_horizontal(box, direction) for box in base])


def bamboo_pick_shape(properties):
    """`BambooStalkBlock.getShape`: a 6 px or 10 px column, before its offset."""
    width = 10 if str((properties or {}).get("leaves", "")).lower() == "large" else 6
    return column_box(width, 0, 16)


def pitcher_crop_pick_shape(properties):
    """`PitcherCropBlock.makeShapes`: the two halves of a growing 6/10 px column."""
    properties = properties or {}
    age = int(properties.get("age", 0))
    heights = (0, 9, 11, 22, 26)
    extent = (4 if age == 0 else 6) + heights[age]
    width = 6 if age == 0 else 10
    if properties.get("half") == "upper":
        top = max(0, -1 + extent - 16)
        return column_box(width, 0, top) if top else []
    return column_box(width, -1, min(16, -1 + extent))


def wall_torch_pick_shape(properties):
    """`WallTorchBlock.SHAPES`: a 5 px wide bracket at the back of the block."""
    facing = (properties or {}).get("facing", "north")
    return [_rotate_horizontal(_box_z(5.0, 3.0, 13.0, 11.0, 16.0), facing)]


def sea_pickle_pick_shape(properties):
    """`SeaPickleBlock.getShape`: one to four pickles, wider as they cluster."""
    count = int((properties or {}).get("pickles", 1))
    if count >= 4:
        return column_box(12, 0, 7)
    if count == 3:
        return column_box(12, 0, 6)
    if count == 2:
        return column_box(10, 0, 6)
    return column_box(4, 0, 6)


def azalea_pick_shape(properties=None):
    """`AzaleaBlock.SHAPE`: a full top slab around a 4 px vertical stem."""
    return union_boxes([column_box(16, 8, 16)[0], column_box(4, 0, 8)[0]])


CLASS_COLUMN_SHAPES = {
    "minecraft:seagrass": column_box(12, 0, 12),
    "minecraft:tall_seagrass": column_box(12, 0, 16),
    "minecraft:waterlily": column_box(14, 0, 1.5),
    "minecraft:spore_blossom": column_box(12, 13, 16),
    "minecraft:mangrove_roots": column_box(16, 0, 16),
}
WALL_TORCH_KINDS = {
    "minecraft:wall_torch",
    "minecraft:redstone_wall_torch",
}
CLASS_SHAPE_KINDS = set(CLASS_COLUMN_SHAPES) | WALL_TORCH_KINDS | {
    "minecraft:azalea",
    "minecraft:flowering_azalea",
    "minecraft:bamboo_stalk",
    "minecraft:pitcher_crop",
    "minecraft:sea_pickle",
}


SEGMENT_KINDS = {"minecraft:flower_bed", "minecraft:leaf_litter"}


def segment_pick_shape(kind, properties):
    """`SegmentableBlock.getShapeCalculator`: `amount` quadrants of an 8 px
    square, starting at `facing` and turning counter-clockwise. The returned
    box is `singleEncompassing()`, so three segments fill the fourth quadrant.
    Flower beds are 3 px tall, leaf litter 1 px."""
    properties = properties or {}
    flower_bed = kind == "minecraft:flower_bed"
    amount_key = "flower_amount" if flower_bed else "segment_amount"
    amount = max(1, min(4, int(properties.get(amount_key, "1"))))
    height = 3 / 16 if flower_bed else 1 / 16
    order = ("north", "west", "south", "east")
    quadrants = {
        "north": (0.0, 0.0, 0.5, 0.5),
        "west": (0.0, 0.5, 0.5, 1.0),
        "south": (0.5, 0.5, 1.0, 1.0),
        "east": (0.5, 0.0, 1.0, 0.5),
    }
    start = order.index(properties.get("facing", "north"))
    picked = [quadrants[order[(start + i) % 4]] for i in range(amount)]
    return [[
        min(q[0] for q in picked),
        0.0,
        min(q[1] for q in picked),
        max(q[2] for q in picked),
        height,
        max(q[3] for q in picked),
    ]]


SMALL_DRIPLEAF_KINDS = {"minecraft:small_dripleaf"}


def small_dripleaf_pick_shape(properties):
    """`SmallDripleafBlock.SHAPE = Block.column(12, 0, 13)`: a 12 px column
    for every facing and waterlogged state. The drawn leaf is not the box."""
    return column_box(12, 0, 13)


LEVER_KINDS = {"minecraft:lever"}


def lever_pick_shape(properties):
    """`LeverBlock.makeShapes` = `rotateAttachFace(boxZ(6, 8, 10, 16))`: a
    6 px base with a 6 px reach out of its floor, ceiling or wall. The drawn
    handle is thinner; `powered` does not change the pick box."""
    properties = properties or {}
    facing = properties.get("facing", "north")
    face = str(properties.get("face", "wall")).upper()
    horizontal = facing in ("north", "south")
    if face == "FLOOR":
        return [
            [5 / 16, 0.0, 4 / 16, 11 / 16, 6 / 16, 12 / 16]
            if horizontal
            else [4 / 16, 0.0, 5 / 16, 12 / 16, 6 / 16, 11 / 16]
        ]
    if face == "CEILING":
        return [
            [5 / 16, 10 / 16, 4 / 16, 11 / 16, 1.0, 12 / 16]
            if horizontal
            else [4 / 16, 10 / 16, 5 / 16, 12 / 16, 1.0, 11 / 16]
        ]
    if facing == "north":
        return [[5 / 16, 4 / 16, 10 / 16, 11 / 16, 12 / 16, 1.0]]
    if facing == "south":
        return [[5 / 16, 4 / 16, 0.0, 11 / 16, 12 / 16, 6 / 16]]
    if facing == "west":
        return [[10 / 16, 4 / 16, 5 / 16, 1.0, 12 / 16, 11 / 16]]
    return [[0.0, 4 / 16, 5 / 16, 6 / 16, 12 / 16, 11 / 16]]


TRIPWIRE_HOOK_KINDS = {"minecraft:trip_wire_hook"}


def tripwire_hook_pick_shape(properties):
    """`TripWireHookBlock.SHAPES = rotateHorizontal(boxZ(6, 0, 10, 10, 16))`:
    the 6 px-wide hook with a 6 px reach from the wall, at every facing."""
    properties = properties or {}
    base = [5 / 16, 0.0, 10 / 16, 11 / 16, 10 / 16, 1.0]
    return [_rotate_horizontal(base, properties.get("facing", "north"))]


BUTTON_KINDS = {"minecraft:button"}


def button_pick_shape(properties):
    """`ButtonBlock.makeShapes`: `boxZ(6, 4, 8, 16)` turned to the attach face
    and clipped by `cube(12)` (or `cube(14)` when powered). The pick box is a
    6 px stick reaching 2 px out of its face, 1 px when pressed."""
    properties = properties or {}
    facing = properties.get("facing", "north")
    face = str(properties.get("face", "wall")).upper()
    depth = 1 / 16 if str(properties.get("powered", "false")).lower() == "true" else 2 / 16
    wide, narrow = (5 / 16, 11 / 16), (6 / 16, 10 / 16)
    if facing in ("north", "south"):
        wx, nz = wide, narrow
    else:
        wx, nz = narrow, wide
    if face == "FLOOR":
        return [[wx[0], 0.0, nz[0], wx[1], depth, nz[1]]]
    if face == "CEILING":
        return [[wx[0], 1.0 - depth, nz[0], wx[1], 1.0, nz[1]]]
    if facing == "north":
        return [[wx[0], narrow[0], 1.0 - depth, wx[1], narrow[1], 1.0]]
    if facing == "south":
        return [[wx[0], narrow[0], 0.0, wx[1], narrow[1], depth]]
    if facing == "west":
        return [[1.0 - depth, narrow[0], nz[0], 1.0, narrow[1], nz[1]]]
    return [[0.0, narrow[0], nz[0], depth, narrow[1], nz[1]]]


CANDLE_KINDS = {"minecraft:candle"}


def candle_pick_shape(properties):
    """`CandleBlock.SHAPES[candles - 1]`: one thin column, then three flat
    boxes for two, three and four candles. The drawn flames do not change the
    pick box, nor does `lit` or `waterlogged`."""
    properties = properties or {}
    count = int(properties.get("candles", "1"))
    if count <= 1:
        return column_box(2, 0, 6)
    boxes = (
        [5 / 16, 0.0, 6 / 16, 11 / 16, 6 / 16, 9 / 16],
        [5 / 16, 0.0, 6 / 16, 10 / 16, 6 / 16, 11 / 16],
        [5 / 16, 0.0, 5 / 16, 11 / 16, 6 / 16, 10 / 16],
    )
    return [boxes[min(count, 4) - 2]]


RAIL_KINDS = {
    "minecraft:rail",
    "minecraft:powered_rail",
    "minecraft:detector_rail",
}


def rail_pick_shape(properties):
    """`RailBlock.getShape`: a 2 px plate, 8 px for an ascending rail. The
    drawn ties and rails are too thin to serve as the pick box."""
    properties = properties or {}
    if str(properties.get("shape", "")).startswith("ascending_"):
        return column_box(16, 0, 8)
    return column_box(16, 0, 2)


LIGHTNING_ROD_KINDS = {
    "minecraft:lightning_rod",
    "minecraft:weathering_lightning_rod",
}


def lightning_rod_pick_shape(properties):
    """`RodBlock.getShape`: a 4 px rod along the facing's axis, from the
    weathering and waxed lightning rods. The drawn spike is not the pick box."""
    properties = properties or {}
    facing = properties.get("facing", "up")
    if facing in ("east", "west"):
        return [[0.0, 6 / 16, 6 / 16, 1.0, 10 / 16, 10 / 16]]
    if facing in ("north", "south"):
        return [[6 / 16, 6 / 16, 0.0, 10 / 16, 10 / 16, 1.0]]
    return [[6 / 16, 0.0, 6 / 16, 10 / 16, 1.0, 10 / 16]]


FENCE_KINDS = {"minecraft:fence"}


def fence_pick_shape(properties):
    """`CrossCollisionBlock.makeShapes(4, 16, 4, 0, 16)`: a 4 px post and a
    4 px arm to every connected side, full height. The drawn rails and the
    `occlusionShapes` use other dimensions; neither is the pick box."""
    properties = properties or {}
    boxes = list(column_box(4, 0, 16))
    arm = _box_z(4.0, 0.0, 16.0, 0.0, 8.0)
    for side in ("north", "east", "south", "west"):
        if str(properties.get(side, "false")).lower() == "true":
            boxes.append(_rotate_horizontal(arm, side))
    return boxes


BELL_KINDS = {"minecraft:bell"}


def bell_pick_shape(properties):
    """`BellBlock.getShape`: the bell body plus a hanger chosen by
    `attachment`; `facing` turns the single/double wall bracket."""
    properties = properties or {}
    attachment = str(properties.get("attachment", "floor")).upper()
    facing = properties.get("facing", "north")
    body = [
        [5 / 16, 6 / 16, 5 / 16, 11 / 16, 13 / 16, 11 / 16],
        [4 / 16, 4 / 16, 4 / 16, 12 / 16, 6 / 16, 12 / 16],
    ]
    if attachment == "CEILING":
        return body + [[7 / 16, 13 / 16, 7 / 16, 9 / 16, 1.0, 9 / 16]]
    if attachment == "FLOOR":
        if facing in ("north", "south"):
            return [[0.0, 0.0, 4 / 16, 1.0, 1.0, 12 / 16]]
        return [[4 / 16, 0.0, 0.0, 12 / 16, 1.0, 1.0]]
    if attachment == "SINGLE_WALL":
        arm = [7 / 16, 13 / 16, 0.0, 9 / 16, 15 / 16, 13 / 16]
        return body + [_rotate_horizontal(arm, facing)]
    if attachment == "DOUBLE_WALL":
        if facing in ("north", "south"):
            return body + [[7 / 16, 13 / 16, 0.0, 9 / 16, 15 / 16, 1.0]]
        return body + [[0.0, 13 / 16, 7 / 16, 1.0, 15 / 16, 9 / 16]]
    return body


CAMPFIRE_KINDS = {"minecraft:campfire"}


def campfire_pick_shape(properties):
    """`CampfireBlock.SHAPE = Block.column(16, 0, 7)` for every lit/waterlogged
    facing variant; the log model's thin sticks are not the pick box."""
    return column_box(16, 0, 7)


SCAFFOLDING_KINDS = {"minecraft:scaffolding"}


def scaffolding_pick_shape(properties):
    """`ScaffoldingBlock`: a top plate and four 2 px corner posts, plus a
    bottom plate when `bottom=true` (the context isn't holding scaffolding).
    The drawn lattice's thin sticks are not the pick/break outline."""
    properties = properties or {}
    boxes = list(column_box(16, 14, 16))
    corner = [0.0, 0.0, 0.0, 2 / 16, 1.0, 2 / 16]
    for side in ("north", "east", "south", "west"):
        boxes.append(_rotate_horizontal(corner, side))
    if str(properties.get("bottom", "false")).lower() == "true":
        boxes.extend(column_box(16, 0, 2))
    return boxes


VINE_KINDS = {"minecraft:vine"}


def vine_pick_shape(properties):
    """`VineBlock.makeShapes`: one 1 px plate per attached face, the full
    cube when no face is attached. The drawn thin quad is not a pick box."""
    properties = properties or {}
    panel = _box_z(16.0, 0.0, 16.0, 0.0, 1.0)
    boxes = [
        _rotate_all(panel, side)
        for side in ("north", "east", "south", "west", "up")
        if str(properties.get(side, "false")).lower() == "true"
    ]
    return boxes or [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


PIPE_KINDS = {"minecraft:chorus_plant"}


def pipe_pick_shape(properties):
    """`PipeBlock(10)` for chorus plants: a 10 px inner cube plus a 10 px
    arm to every connected face. The drawn vine model does not carry the
    pick ray or the destruction particles."""
    properties = properties or {}
    boxes = [column_box(10, 3, 13)[0]]
    arm = _box_z(10.0, 3.0, 13.0, 0.0, 8.0)
    for side in ("north", "east", "south", "west", "up", "down"):
        if str(properties.get(side, "false")).lower() == "true":
            boxes.append(_rotate_all(arm, side))
    return boxes


DIODE_KINDS = {"minecraft:repeater", "minecraft:comparator"}


def diode_pick_shape(properties):
    """`DiodeBlock.SHAPE = Block.column(16, 0, 2)` for every delay/facing/
    power variant; the repeater model's tiny torch and slider boxes are not
    what the pick ray or the destruction particles use."""
    return column_box(16, 0, 2)


HUGE_MUSHROOM_KINDS = {"minecraft:huge_mushroom"}


def huge_mushroom_pick_shape(properties):
    """`HugeMushroomBlock` leaves `getShape` at the default unit cube no
    matter which of its six cap faces are off; the cap model's six thin plates
    must not become the pick/break outline."""
    return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


TRIPWIRE_KINDS = {"minecraft:tripwire"}


def tripwire_pick_shape(properties):
    """`TripWireBlock`: a 1/16..2.5/16 slab when attached, a 0..8/16 one
    otherwise. The model's thin line planes made the pick and break crumbs
    miss a string the player can see."""
    properties = properties or {}
    if str(properties.get("attached", "false")).lower() == "true":
        return column_box(16, 1, 2.5)
    return column_box(16, 0, 8)


MOSSY_CARPET_KINDS = {"minecraft:mossy_carpet"}


def mossy_carpet_pick_shape(properties):
    """`MossyCarpetBlock.makeShapes`: a bottom plate when `bottom` is set, a
    10 px wall strip for `low` and a full-height one for `tall`, each side
    rotated to its face. With no face at all vanilla falls back to the unit
    block. The model's thin cross planes were not the class pick shape."""
    properties = properties or {}
    tall = _box_z(16.0, 0.0, 16.0, 0.0, 1.0)
    low = _box_z(16.0, 0.0, 10.0, 0.0, 1.0)
    boxes = [[0.0, 0.0, 0.0, 1.0, 1.0 / 16.0, 1.0]] if properties.get("bottom") == "true" else []
    for side in ("north", "east", "south", "west"):
        value = properties.get(side, "none")
        if value == "low":
            boxes.append(_rotate_horizontal(low, side))
        elif value == "tall":
            boxes.append(_rotate_horizontal(tall, side))
    return boxes or [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


CROP_KINDS = {
    "minecraft:crop",
    "minecraft:carrot",
    "minecraft:potato",
    "minecraft:beetroot",
    "minecraft:nether_wart",
}


def crop_pick_shape(kind, properties):
    """`getShape` of the 1.21.11 crop classes: a full-width column whose height
    follows `age`, not the thin cross the model draws."""
    age = int((properties or {}).get("age", "0"))
    if kind in ("minecraft:carrot", "minecraft:potato"):
        return column_box(16, 0, 2 + age)
    if kind == "minecraft:nether_wart":
        return column_box(16, 0, 5 + age * 3)
    return column_box(16, 0, 2 + age * 2)


SCULK_SHRIEKER_KINDS = {"minecraft:sculk_shrieker"}


def sculk_shrieker_pick_shape(properties):
    """`SculkShriekerBlock` leaves `getShape` at the default unit cube; its
    bottom-half column is only the collision and occlusion shape."""
    return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


def is_flower_pot(kind):
    """Every `potted_*` block is registered as a `FlowerPotBlock` in 1.21.11."""
    return kind == "minecraft:flower_pot" or kind.startswith("minecraft:potted_")


def flower_pot_pick_shape():
    """`FlowerPotBlock.SHAPE = Block.column(6.0, 0.0, 6.0)`; the plant drawn
    inside a pot is part of the model, not of `getShape`."""
    return column_box(6, 0, 6)


DRAGON_EGG_KINDS = {"minecraft:dragon_egg"}
POWDER_SNOW_KINDS = {"minecraft:powder_snow"}
FROGSPAWN_KINDS = {"minecraft:frogspawn"}


def frogspawn_pick_shape():
    """`FrogspawnBlock.SHAPE = Block.column(16, 0, 1.5)`; the drawn eggs do
    not raise the pick ray."""
    return column_box(16, 0, 1.5)


def dragon_egg_pick_shape():
    """`DragonEggBlock.SHAPE = Block.column(14, 0, 16)`; the model's tapered
    segments are only the drawn egg."""
    return column_box(14, 0, 16)


def powder_snow_pick_shape():
    """`PowderSnowBlock` leaves `getShape` at the default unit cube; neither
    the thin model faces nor the 0.9-high falling collision shape apply."""
    return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


CAULDRON_KINDS = {
    "minecraft:cauldron",
    "minecraft:layered_cauldron",
    "minecraft:lava_cauldron",
}

_CAULDRON_SHAPE = [
    [0.0, 0.0, 0.0, 0.125, 1.0, 0.25],
    [0.0, 0.0, 0.75, 0.125, 1.0, 1.0],
    [0.125, 0.0, 0.0, 0.25, 1.0, 0.125],
    [0.125, 0.0, 0.875, 0.25, 1.0, 1.0],
    [0.75, 0.0, 0.0, 1.0, 1.0, 0.125],
    [0.75, 0.0, 0.875, 1.0, 1.0, 1.0],
    [0.875, 0.0, 0.125, 1.0, 1.0, 0.25],
    [0.875, 0.0, 0.75, 1.0, 1.0, 0.875],
    [0.0, 0.1875, 0.25, 1.0, 0.25, 0.75],
    [0.125, 0.1875, 0.125, 0.875, 0.25, 0.25],
    [0.125, 0.1875, 0.75, 0.875, 0.25, 0.875],
    [0.25, 0.1875, 0.0, 0.75, 1.0, 0.125],
    [0.25, 0.1875, 0.875, 0.75, 1.0, 1.0],
    [0.0, 0.25, 0.25, 0.125, 1.0, 0.75],
    [0.875, 0.25, 0.25, 1.0, 1.0, 0.75],
]


def cauldron_pick_shape():
    """`AbstractCauldronBlock.getShape` is the same `SHAPE` for all levels;
    the contents only appear in the model and in the entity-inside shape."""
    return [list(box) for box in _CAULDRON_SHAPE]


GRINDSTONE_KINDS = {"minecraft:grindstone"}


def grindstone_pick_shape(properties, block_boxes):
    """`GrindstoneBlock.getShape` is built by `rotateAttachFace`. For a wall
    mounting the model faces the opposite of `FACING`, so the boxes are
    mirrored across the axis perpendicular to that wall."""
    props = properties or {}
    if props.get("face") != "wall":
        return block_boxes
    if props.get("facing", "north") in ("north", "south"):
        return [[b[0], b[1], 1.0 - b[5], b[3], b[4], 1.0 - b[2]] for b in block_boxes]
    return [[1.0 - b[3], b[1], b[2], 1.0 - b[0], b[4], b[5]] for b in block_boxes]


CHORUS_FLOWER_KINDS = {"minecraft:chorus_flower"}


def chorus_flower_pick_shape():
    """`ChorusFlowerBlock` overrides only `getBlockSupportShape` with
    `column(14, 0, 15)`; `getShape` stays the default unit cube."""
    return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


END_ROD_KINDS = {"minecraft:end_rod"}


def end_rod_pick_shape(properties):
    """`RodBlock.getShape`: `rotateAllAxis(Block.cube(4, 4, 16))` keyed by the
    `FACING` axis, a single 4x4 rod instead of the model's cap and thin stem."""
    facing = (properties or {}).get("facing", "up")
    rod = [6.0 / 16, 6.0 / 16, 0.0, 10.0 / 16, 10.0 / 16, 1.0]
    return [_rotate_all(rod, facing)]


PISTON_KINDS = {"minecraft:piston_base", "minecraft:piston_head"}


def piston_pick_shape(kind, properties):
    """`PistonBaseBlock`/`PistonHeadBlock.getShape` for 1.21.11. A retracted
    base is the unit cube; an extended one is a plate against the face it
    pushes toward. The head is that plate plus a stem that reaches past the
    block unless `short` is set."""
    properties = properties or {}
    facing = properties.get("facing", "north")
    if kind == "minecraft:piston_base":
        if str(properties.get("extended", "false")).lower() != "true":
            return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        return [_rotate_all(_box_z(16.0, 0.0, 16.0, 4.0, 16.0), facing)]
    z1 = 16.0 if str(properties.get("short", "true")).lower() == "true" else 20.0
    platform = _box_z(16.0, 0.0, 16.0, 0.0, 4.0)
    stem = _box_z(4.0, 6.0, 10.0, 4.0, z1)
    return [_rotate_all(platform, facing), _rotate_all(stem, facing)]


def union_boxes(boxes):
    """Merge overlapping boxes the way `Shapes.or` reports them through `toAabbs`.

    Vanilla stores outlines as a union of voxels on a 1/16 grid (finer where a
    class uses half pixels or thirds, such as a lectern), then greedily joins
    whole rows and slabs before emitting boxes. Writing each model element or
    class part as its own box left the pick ray, destroy cracks and outline
    offset on strips vanilla merges away.
    """
    if not boxes or len(boxes) == 1:
        return boxes
    quantized = None
    for scale in (16, 32, 48, 64):
        candidate = []
        for box in boxes:
            row = []
            for value in box:
                scaled = float(value) * scale
                rounded = round(scaled)
                if abs(scaled - rounded) > 1e-5:
                    break
                row.append(rounded)
            if len(row) != len(box):
                candidate = None
                break
            if row[3] <= row[0] or row[4] <= row[1] or row[5] <= row[2]:
                continue
            candidate.append(row)
        if candidate is not None:
            quantized = candidate
            break
    if quantized is None:
        return boxes
    if not quantized:
        return []

    mins = [min(row[axis] for row in quantized) for axis in range(3)]
    maxs = [max(row[axis + 3] for row in quantized) for axis in range(3)]
    work = set()
    for row in quantized:
        for x in range(row[0], row[3]):
            for y in range(row[1], row[4]):
                for z in range(row[2], row[5]):
                    work.add((x, y, z))

    def z_strip_full(x, y, z0, z1):
        return all((x, y, z) in work for z in range(z0, z1))

    def rectangle_full(x0, x1, z0, z1, y):
        return all(z_strip_full(x, y, z0, z1) for x in range(x0, x1))

    merged = []
    for y in range(mins[1], maxs[1]):
        for x in range(mins[0], maxs[0]):
            start = -1
            for z in range(mins[2], maxs[2] + 1):
                full = z < maxs[2] and (x, y, z) in work
                if full:
                    if start == -1:
                        start = z
                    continue
                if start == -1:
                    continue
                x_end, y_end = x, y
                for zz in range(start, z):
                    work.discard((x, y, zz))
                while x_end < maxs[0] and z_strip_full(x_end + 1, y, start, z):
                    for zz in range(start, z):
                        work.discard((x_end + 1, y, zz))
                    x_end += 1
                while y_end + 1 < maxs[1] and rectangle_full(
                    x, x_end + 1, start, z, y_end + 1
                ):
                    for xx in range(x, x_end + 1):
                        for zz in range(start, z):
                            work.discard((xx, y_end + 1, zz))
                    y_end += 1
                merged.append(
                    [
                        x / scale,
                        y / scale,
                        start / scale,
                        (x_end + 1) / scale,
                        (y_end + 1) / scale,
                        z / scale,
                    ]
                )
                start = -1
    return merged


def special_pick_shape(kind, name, properties):
    """The class outline for families whose model box is not their `getShape`."""
    if kind == "minecraft:wall":
        return wall_pick_shape(properties)
    if kind == "minecraft:shelf":
        return shelf_pick_shape(properties)
    if kind == "minecraft:bed":
        return bed_pick_shape(properties)
    if kind in CLASS_SHAPE_KINDS:
        if kind in ("minecraft:azalea", "minecraft:flowering_azalea"):
            return azalea_pick_shape()
        if kind == "minecraft:bamboo_stalk":
            return bamboo_pick_shape(properties)
        if kind == "minecraft:pitcher_crop":
            return pitcher_crop_pick_shape(properties)
        if kind == "minecraft:sea_pickle":
            return sea_pickle_pick_shape(properties)
        if kind in WALL_TORCH_KINDS:
            return wall_torch_pick_shape(properties)
        return CLASS_COLUMN_SHAPES[kind]
    if kind == "minecraft:fence_gate":
        return gate_pick_shape(properties)
    if kind in BAR_KINDS:
        return bars_pick_shape(properties)
    if kind in FIRE_KINDS:
        return fire_pick_shape(properties)
    if kind in REDSTONE_WIRE_KINDS:
        return redstone_wire_pick_shape(properties)
    if kind in TRIPWIRE_KINDS:
        return tripwire_pick_shape(properties)
    if kind in BIG_DRIPLEAF_KINDS:
        return big_dripleaf_pick_shape(properties)
    if kind in TURTLE_EGG_KINDS:
        return turtle_egg_pick_shape(properties)
    if kind in LECTERN_KINDS:
        return lectern_pick_shape(properties)
    if kind in SEGMENT_KINDS:
        return segment_pick_shape(kind, properties)
    if kind in SMALL_DRIPLEAF_KINDS:
        return small_dripleaf_pick_shape(properties)
    if kind in LEVER_KINDS:
        return lever_pick_shape(properties)
    if kind in TRIPWIRE_HOOK_KINDS:
        return tripwire_hook_pick_shape(properties)
    if kind in BUTTON_KINDS:
        return button_pick_shape(properties)
    if kind in CANDLE_KINDS:
        return candle_pick_shape(properties)
    if kind in RAIL_KINDS:
        return rail_pick_shape(properties)
    if kind in LIGHTNING_ROD_KINDS:
        return lightning_rod_pick_shape(properties)
    if kind in FENCE_KINDS:
        return fence_pick_shape(properties)
    if kind in BELL_KINDS:
        return bell_pick_shape(properties)
    if kind in CAMPFIRE_KINDS:
        return campfire_pick_shape(properties)
    if kind in SCAFFOLDING_KINDS:
        return scaffolding_pick_shape(properties)
    if kind in VINE_KINDS:
        return vine_pick_shape(properties)
    if kind in PIPE_KINDS:
        return pipe_pick_shape(properties)
    if kind in DIODE_KINDS:
        return diode_pick_shape(properties)
    if kind in HUGE_MUSHROOM_KINDS:
        return huge_mushroom_pick_shape(properties)
    if kind in MOSSY_CARPET_KINDS:
        return mossy_carpet_pick_shape(properties)
    if kind in MULTIFACE_KINDS:
        return multiface_pick_shape(properties)
    if kind in CROP_KINDS:
        return crop_pick_shape(kind, properties)
    if kind in PISTON_KINDS:
        return piston_pick_shape(kind, properties)
    if kind in SCULK_SHRIEKER_KINDS:
        return sculk_shrieker_pick_shape(properties)
    if is_flower_pot(kind):
        return flower_pot_pick_shape()
    if kind in END_ROD_KINDS:
        return end_rod_pick_shape(properties)
    if kind in CHORUS_FLOWER_KINDS:
        return chorus_flower_pick_shape()
    if kind in CAULDRON_KINDS:
        return cauldron_pick_shape()
    if kind in DRAGON_EGG_KINDS:
        return dragon_egg_pick_shape()
    if kind in POWDER_SNOW_KINDS:
        return powder_snow_pick_shape()
    if kind in FROGSPAWN_KINDS:
        return frogspawn_pick_shape()
    return class_pick_shape(name, properties)


def _outline_for_state(kind, properties, is_full, block_boxes=None, name=None):
    """The outline boxes of one state as `gameplay-facts.json` carries them,
    in block space: a full state is the unit cube (its model may have several
    identical elements, or none as a family rule), a non-full state its own
    model's boxes, the block's answer otherwise. `UNIT_SHAPE_TYPES` answer
    their `getShape` through `unit_shape_get_shape`, so the drawn model never
    decides their outline. A rotated cross has no box; its class shape does."""
    if kind in GRINDSTONE_KINDS:
        return grindstone_pick_shape(properties, block_boxes)
    if (
        kind == "minecraft:wall"
        or kind == "minecraft:shelf"
        or kind == "minecraft:bed"
        or kind in CLASS_SHAPE_KINDS
        or kind == "minecraft:fence_gate"
        or kind in BAR_KINDS
        or kind in FIRE_KINDS
        or kind in REDSTONE_WIRE_KINDS
        or kind in TRIPWIRE_KINDS
        or kind in BIG_DRIPLEAF_KINDS
        or kind in TURTLE_EGG_KINDS
        or kind in LECTERN_KINDS
        or kind in SEGMENT_KINDS
        or kind in SMALL_DRIPLEAF_KINDS
        or kind in LEVER_KINDS
        or kind in TRIPWIRE_HOOK_KINDS
        or kind in BUTTON_KINDS
        or kind in CANDLE_KINDS
        or kind in RAIL_KINDS
        or kind in LIGHTNING_ROD_KINDS
        or kind in FENCE_KINDS
        or kind in BELL_KINDS
        or kind in CAMPFIRE_KINDS
        or kind in SCAFFOLDING_KINDS
        or kind in VINE_KINDS
        or kind in PIPE_KINDS
        or kind in DIODE_KINDS
        or kind in HUGE_MUSHROOM_KINDS
        or kind in MOSSY_CARPET_KINDS
        or kind in MULTIFACE_KINDS
        or kind in CROP_KINDS
        or kind in PISTON_KINDS
        or kind in SCULK_SHRIEKER_KINDS
        or is_flower_pot(kind)
        or kind in END_ROD_KINDS
        or kind in CHORUS_FLOWER_KINDS
        or kind in CAULDRON_KINDS
        or kind in DRAGON_EGG_KINDS
        or kind in POWDER_SNOW_KINDS
        or kind in FROGSPAWN_KINDS
    ):
        return special_pick_shape(kind, name, properties)
    if kind in UNIT_SHAPE_TYPES:
        return unit_shape_get_shape(kind, properties, name)
    if not block_boxes:
        picked = cross_pick_boxes(name, properties) if name else None
        if not picked:
            picked = cross_pick_boxes(kind, properties)
        if picked:
            return picked
    if is_full:
        return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
    return block_boxes or []


def outline_for_state(kind, properties, is_full, block_boxes=None, name=None):
    """The state's outline after vanilla's `Shapes.or` box merge."""
    return union_boxes(
        _outline_for_state(kind, properties, is_full, block_boxes, name)
    )


# `Shapes.rotateHorizontal`'s order: NORTH is the shape as written, and each
# step of one turns it a quarter clockwise about the block center, which maps
# (x, z) -> (1 - z, x). `Direction.getClockWise` walks the same order.
_HORIZONTAL_ORDER = ["north", "east", "south", "west"]


def _rotate_horizontal(box, direction):
    """A box after `Shapes.rotateHorizontal`'s rotation for `direction`."""
    for _ in range(_HORIZONTAL_ORDER.index(direction)):
        box = [1.0 - box[5], box[1], box[0], 1.0 - box[2], box[4], box[3]]
    return box


def chest_get_shape(properties):
    """`ChestBlock.getShape` for a chest-kind state (also `TrappedChestBlock`,
    `EnderChestBlock`, `CopperChestBlock`/`WeatheringCopperChestBlock`, which
    all inherit it). A single chest is `SHAPE = Block.column(14, 0, 14)`; the
    two halves of a double one are `HALF_SHAPES = rotateHorizontal(boxZ(14, 0,
    14, 0, 15))` keyed by `getConnectedDirection`: LEFT is the facing clockwise,
    RIGHT its counter-clockwise neighbour."""
    properties = properties or {}
    facing = properties.get("facing", "north")
    if properties.get("type", "single") == "single":
        return [[1.0 / 16, 0.0, 1.0 / 16, 15.0 / 16, 14.0 / 16, 15.0 / 16]]
    index = _HORIZONTAL_ORDER.index(facing)
    if properties.get("type") == "left":
        connected = _HORIZONTAL_ORDER[(index + 1) % 4]
    else:
        connected = _HORIZONTAL_ORDER[(index - 1) % 4]
    half = [1.0 / 16, 0.0, 0.0, 15.0 / 16, 14.0 / 16, 15.0 / 16]
    return [_rotate_horizontal(half, connected)]


def skull_get_shape(name, properties):
    """`SkullBlock.getShape` (inherited by `PlayerHeadBlock`,
    `WitherSkullBlock`) and `WallSkullBlock.getShape` (inherited by
    `PlayerWallHeadBlock`, `PiglinWallSkullBlock`, `WitherWallSkullBlock`).
    Standing heads are `column(8, 0, 8)` — `SHAPE_PIGLIN = column(10, 0, 8)`
    for the piglin head alone; wall heads are `rotateHorizontal(boxZ(8, 8,
    16))`, or `boxZ(10, 8, 8, 16)` for `PiglinWallSkullBlock`.
    `powered`/`rotation` do not change the box."""
    name = name or ""
    wall = name.endswith("_wall_head") or name.endswith("_wall_skull")
    piglin = name in ("minecraft:piglin_head", "minecraft:piglin_wall_head")
    width = 10.0 / 16 if piglin else 8.0 / 16
    low = 8.0 / 16 - width / 2
    if wall:
        base = [low, 4.0 / 16, 8.0 / 16, low + width, 12.0 / 16, 1.0]
        return [_rotate_horizontal(base, (properties or {}).get("facing", "north"))]
    return [[low, 0.0, low, low + width, 8.0 / 16, low + width]]


def class_pick_shape(name, properties):
    """`getShape` of a block whose drawn model does not give the pick box, for
    the block families that build it in code. `None` when the model decides.
    A `[]` answer means `Shapes.empty()`: the block cannot be targeted."""
    properties = properties or {}
    if name in EMPTY_SHAPE_TYPES:
        return []
    if name in ("minecraft:end_portal",):
        # `EndPortalBlock.SHAPE = Block.column(16, 6, 12)`.
        return column_box(16, 6, 12)
    if name == "minecraft:sweet_berry_bush":
        # `SweetBerryBushBlock.getShape`: age 0 sapling, 3 the unit block,
        # anything else the growing bush.
        age = int(properties.get("age", "0"))
        if age == 0:
            return column_box(10, 0, 8)
        if age == 3:
            return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        return column_box(14, 0, 16)
    if name == "minecraft:torchflower_crop":
        # `TorchflowerCropBlock.SHAPES = boxes(1, column(6, 0, 6 + age * 4))`.
        age = int(properties.get("age", "0"))
        return column_box(6, 0, 6 + age * 4)
    if name in (
        "minecraft:torch",
        "minecraft:soul_torch",
        "minecraft:copper_torch",
        "minecraft:redstone_torch",
    ):
        # `BaseTorchBlock.SHAPE = Block.column(4, 0, 10)`. The drawn stick is
        # 2px wide, so the pick and the break crumbs missed the outer pixels.
        return column_box(4, 0, 10)
    if name in (
        "minecraft:wall_torch",
        "minecraft:soul_wall_torch",
        "minecraft:copper_wall_torch",
        "minecraft:redstone_wall_torch",
    ):
        # `WallTorchBlock.SHAPES = rotateHorizontal(Block.boxZ(5, 3, 13, 11,
        # 16))`; `RedstoneWallTorchBlock` reuses it. The drawn model is rotated
        # so its elements give no axis-aligned box, and the torch could not be
        # picked or crack while mining.
        base = [5.0 / 16, 3.0 / 16, 11.0 / 16, 11.0 / 16, 13.0 / 16, 1.0]
        return [_rotate_horizontal(base, properties.get("facing", "north"))]
    if name in (
        "minecraft:ladder",
        "minecraft:attached_melon_stem",
        "minecraft:attached_pumpkin_stem",
        "minecraft:brewing_stand",
    ):
        # The drawn model is a plane or includes bottle parts. `getShape` is
        # the class box, so a present model must not win.
        return _class_pick_boxes(name, properties)
    if name.startswith(("minecraft:player_head", "minecraft:player_wall_head",
                        "minecraft:piglin_head", "minecraft:piglin_wall_head",
                        "minecraft:wither_skeleton_skull",
                        "minecraft:wither_skeleton_wall_skull")):
        return skull_get_shape(name, properties)
    return None


def unit_shape_get_shape(kind, properties, name=None):
    """`getShape` of a `UNIT_SHAPE_TYPES` state in block space, box for box.

    These blocks are the unit cube for collision, but `getShape` (the pick box
    and the shape `addDestroyBlockEffect` fills with crumbs) is a narrower box
    from the class's own `Block.box`/`Block.column`/`Block.boxZ` table, turned
    per facing where the shape is directional. Giving them the unit cube put
    the cursor's outline and the break particles round the whole block instead
    of the chest or banner drawn there."""
    properties = properties or {}
    facing = properties.get("facing", "north")
    if kind in (
        "minecraft:chest",
        "minecraft:trapped_chest",
        "minecraft:ender_chest",
        "minecraft:copper_chest",
        "minecraft:weathering_copper_chest",
    ):
        # `ChestBlock.getShape` for every chest family, copper chests included
        # (`CopperChestBlock` inherits it without an override).
        return chest_get_shape(properties)
    if kind == "minecraft:bed":
        return bed_pick_shape(properties)
    if kind == "minecraft:shulker_box":
        # Closed shell is `Shapes.block()`; the open lid grows with the
        # animation (the game's `context_outline` handles the open box).
        return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
    if kind == "minecraft:banner":
        # `BannerBlock.SHAPE = Block.column(8, 0, 16)`: a square post, so its
        # rotation leaves the box unchanged.
        return [[4.0 / 16, 0.0, 4.0 / 16, 12.0 / 16, 1.0, 12.0 / 16]]
    if kind == "minecraft:wall_banner":
        # `WallBannerBlock.SHAPES = rotateHorizontal(boxZ(16, 0, 12.5, 14, 16))`
        # = box(0, 0, 14/16, 1, 12.5/16, 1), turned to the facing.
        base = [0.0, 0.0, 14.0 / 16, 1.0, 12.5 / 16, 1.0]
        return [_rotate_horizontal(base, facing)]
    if kind in (
        "minecraft:skull",
        "minecraft:wall_skull",
        "minecraft:player_head",
        "minecraft:player_wall_head",
        "minecraft:piglinwallskull",
        "minecraft:wither_skull",
        "minecraft:wither_wall_skull",
    ):
        # `SkullBlock`/`WallSkullBlock.getShape`, shared by every head family.
        return skull_get_shape(name, properties)
    if kind == "minecraft:decorated_pot":
        # `DecoratedPotBlock.SHAPE = Block.column(14, 0, 16)`.
        return [[1.0 / 16, 0.0, 1.0 / 16, 15.0 / 16, 1.0, 15.0 / 16]]
    if kind == "minecraft:end_portal":
        # `EndPortalBlock.SHAPE = Block.column(16, 6, 12)`.
        return column_box(16, 6, 12)
    return [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


def state_geometry(models, assets, name, properties):
    """Occupancy cells and outline boxes of the state's own selected models.
    None without a blockstate file (the caller then keeps the block's answer).
    `full_cube` over the whole block also counts a block with a full variant
    (`type=double` slabs, for one), so per-state answers cannot come from it."""
    path = assets / "blockstates" / (name.split(":", 1)[1] + ".json")
    if not path.is_file():
        return None, None
    blockstates = json.loads(path.read_text(encoding="utf-8"))
    cells = [[[False] * 16 for _ in range(16)] for _ in range(16)]
    boxes = []
    for entry in state_entries(blockstates, properties):
        ref = entry.get("model")
        if not ref:
            continue
        elements = models.elements(ref)
        for box in outline_boxes(elements):
            rotated = _rotated_box(box, entry.get("x", 0), entry.get("y", 0))
            boxes.append(rotated)
            _fill_cells(cells, rotated)
    return cells, boxes


def state_collision_cells(models, assets, name, properties):
    """Occupancy at 1/16 of the state's model geometry, before the family rules
    that make a plant empty or a full cube canonical.  None without a
    blockstate file (the caller then keeps the block's full/empty answer)."""
    cells, _ = state_geometry(models, assets, name, properties)
    return cells


def _empty_grid(sizes):
    return [[[False] * sizes[2] for _ in range(sizes[1])] for _ in range(sizes[0])]


def unit_shape_cells(kind, properties, name=None):
    cells = _empty_grid([16, 16, 16])
    for box in unit_shape_get_shape(kind, properties, name):
        _fill_cells(cells, box)
    return cells


def occlusion_cells(kind, models, assets, name, properties):
    if kind in UNIT_SHAPE_TYPES:
        return unit_shape_cells(kind, properties, name)
    return collision_cells(kind, models, assets, name, properties)


def _sided_collision(properties, post, arm):
    """A fence or wall collision: the 1.5-block post and a full-height arm to
    every edge it connects to.  Vanilla's connected collision is taller than
    the drawn post (`FenceBlock`/`WallBlock` use y 0..24) so a jump can never
    carry the player over it; a model-derived 1.0-high shape could be climbed."""
    cells = _empty_grid([16, 24, 16])
    _fill_cells(cells, post)
    for side, box in (
        ("north", [arm[0], 0, 0, arm[1], 1.5, arm[2]]),
        ("south", [arm[0], 0, 1 - arm[2], arm[1], 1.5, 1]),
        ("west", [0, 0, arm[0], arm[2], 1.5, arm[1]]),
        ("east", [1 - arm[2], 0, arm[0], 1, 1.5, arm[1]]),
    ):
        if properties.get(side) not in (None, "false", "none"):
            _fill_cells(cells, box)
    return cells


def fence_collision(properties):
    """`FenceBlock`: a 4x4 px post and a 4 px arm to each connected side, all
    1.5 blocks tall."""
    return _sided_collision(
        properties, [0.375, 0, 0.375, 0.625, 1.5, 0.625], [0.375, 0.625, 0.375]
    )


def wall_collision(properties):
    """`WallBlock`: an 8x8 px post and a 4 px arm to each side (`low`/`tall`),
    all 1.5 blocks tall."""
    return _sided_collision(properties, [0.25, 0, 0.25, 0.75, 1.5, 0.75], [0.25, 0.75, 0.25])


def gate_collision(properties):
    """`FenceGateBlock`: open has no collision; closed is a 4 px thick, full
    width, 1.5-block tall panel across the gate's axis."""
    cells = _empty_grid([16, 24, 16])
    if properties.get("open") != "true":
        if properties.get("facing") in ("east", "west"):
            _fill_cells(cells, [0.375, 0, 0, 0.625, 1.5, 1])
        else:
            _fill_cells(cells, [0, 0, 0.375, 1, 1.5, 0.625])
    return cells


def collision_cells(kind, models, assets, name, properties):
    """The state's collision geometry, with the families whose collision
    differs from their model answered by the vanilla
    rule.  Everything else is the state's own model geometry."""
    if kind == "minecraft:cactus":
        # `CactusBlock.SHAPE_COLLISION = Block.column(14.0, 0.0, 15.0)`: a 14/16
        # footprint, 15/16 tall. The drawn model fills 16 on X (its down/up
        # element), so a model-derived collision would be a full cube.
        cells = _empty_grid([16, 16, 16])
        _fill_cells(cells, [1 / 16, 0.0, 1 / 16, 15 / 16, 15 / 16, 15 / 16])
        return cells
    if kind == "minecraft:fence":
        return fence_collision(properties)
    if kind == "minecraft:wall":
        return wall_collision(properties)
    if kind == "minecraft:fence_gate":
        return gate_collision(properties)
    if kind == "minecraft:ladder":
        # LadderBlock has a three-pixel slab against the supporting face.
        cells = _empty_grid([16, 16, 16])
        box = {
            "north": [0, 0, 13 / 16, 1, 1, 1],
            "east": [0, 0, 0, 3 / 16, 1, 1],
            "south": [0, 0, 0, 1, 1, 3 / 16],
            "west": [13 / 16, 0, 0, 1, 1, 1],
        }[properties["facing"]]
        _fill_cells(cells, box)
        return cells
    return state_collision_cells(models, assets, name, properties)


def state_is_full(cells, block_fallback):
    """Whether one state is a full collision cube. A block's `full` is true
    when any variant is a full cube (`type=double` slabs, for one), so a
    state's own geometry decides whenever the blockstate file gives it."""
    if cells is None:
        return block_fallback
    return all(cell for plane in cells for row in plane for cell in row)


# `getShape`/`getCollisionShape` of these return `Shapes.block()` (the unit
# cube) whatever state they are in, though the blockstate and model files draw
# a narrower or flat picture: the outline and the collision are the whole
# block. `EntityBlock`-style bodies (chests, shulkers, banners, beds, heads,
# pots, the conduit) are `Block.box(...)` per facing, but the client only needs
# the unit cube for `getShape`'s pick and collision, which vanilla's
# `BlockBehaviour` fills in from the model for all of them (see the block
# classes' `getShape` overrides). A crop like `PitcherCropBlock` builds its
# own small box, and a moving piston is an entity, so neither is listed.
UNIT_SHAPE_TYPES = {
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:ender_chest",
    "minecraft:copper_chest",
    "minecraft:shulker_box",
    "minecraft:banner",
    "minecraft:wall_banner",
    "minecraft:bed",
    "minecraft:skull",
    "minecraft:wall_skull",
    "minecraft:decorated_pot",
    "minecraft:weathering_copper_chest",
    "minecraft:player_head",
    "minecraft:player_wall_head",
    "minecraft:piglinwallskull",
    "minecraft:wither_skull",
    "minecraft:wither_wall_skull",
    "minecraft:end_portal",
}
OCCLUDING_ENTITY_TYPES = {
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:ender_chest",
    "minecraft:copper_chest",
    "minecraft:weathering_copper_chest",
    "minecraft:wall_skull",
    "minecraft:player_wall_head",
    "minecraft:piglinwallskull",
    "minecraft:wither_wall_skull",
}
SKYLIGHT_BLOCKING_ENTITY_TYPES = {
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:ender_chest",
    "minecraft:copper_chest",
    "minecraft:weathering_copper_chest",
    "minecraft:shulker_box",
    "minecraft:decorated_pot",
}


def entity_occlusion_facts(kind, properties=None):
    can_occlude = kind in OCCLUDING_ENTITY_TYPES
    skylight_down = kind not in SKYLIGHT_BLOCKING_ENTITY_TYPES
    if (
        kind in SKYLIGHT_BLOCKING_ENTITY_TYPES
        and properties
        and properties.get("waterlogged") == "false"
    ):
        skylight_down = True
    return can_occlude, False, 0 if skylight_down else 1, skylight_down


def state_model_is_full(models, assets, name, properties, kind=None):
    """Whether the state's own model fills the block, without the slab-like
    canonicalisation `state_is_full` applies. `WallBlock` needs it:
    `WallBlock.propagatesSkylightDown` only answers the `WATERLOGGED` flag, so
    a dry wall of any shape passes the sky down, while its *waterlogged*
    states take `BlockBehaviour`'s default and therefore deny it under a full
    model (the `up=true` post). Family rules win over the drawn model: see
    `state_shape`."""
    _, _, full = state_shape(models, assets, name, properties, kind)
    return full


def state_shape(models, assets, name, properties, kind=None):
    """`(cells, boxes, is_full)` of the state's own shape: the drawn model,
    with `UNIT_SHAPE_TYPES` reporting the unit cube vanilla's `BlockBehaviour`
    gives them."""
    if not properties:
        return None, None, None
    cells, boxes = state_geometry(models, assets, name, properties)
    if cells is None and kind not in UNIT_SHAPE_TYPES:
        return None, None, None
    if kind in UNIT_SHAPE_TYPES:
        cells = _empty_grid([16, 16, 16])
        _fill_cells(cells, [0.0, 0.0, 0.0, 1.0, 1.0, 1.0])
        boxes = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
    return cells, boxes, cells_fill_their_footprint(cells)


def cells_fill_their_footprint(cells):
    """Whether the occupied cells rise from bottom to top over every column
    they touch. A post is a 4x4 column: it fills a corner of the block, not
    every 1/16 cell in all 16 rows, so `state_is_full`'s all-cells test never
    holds for it even when its face is fully solid. Vanilla's
    `BlockBehaviour.propagatesSkylightDown` asks `isShapeFullBlock`, which is
    true for such a column."""
    footprint = {
        (x, z) for x in range(16) for z in range(16)
        if any(cells[x][y][z] for y in range(16))
    }
    return bool(footprint) and all(
        cells[x][y][z] for (x, z) in footprint for y in range(16)
    )


def shaped_skylight(kind, properties, shape):
    """`(getLightBlock, propagatesSkylightDown)` of a `SHAPED_SKYLIGHT_TYPES`
    state, from the flags and the state's own model, or `None` when the
    family's own default applies. `shape` is `None` without a model, else
    `(is_flat, shape_full)`: `ShapeUtil.blockShapeOccludesSky` answers the
    sky unless the shape is flat (an empty shape counts as flat, as for air)
    and not a full block."""
    if kind == "minecraft:shulker_box":
        return 1, False
    # `WallBlock` and `AbstractSignBlock` answer `!WATERLOGGED`: a dry state
    # passes the sky whatever its shape, and only these two read the flag.
    if kind in WATERLOGGED_SKYLIGHT_TYPES | SIGN_TYPES and properties.get("waterlogged") == "false":
        return 0, True
    # Hanging signs have no flag; waterlogged walls and signs, and every
    # hanging sign, take `BlockBehaviour`'s default, which asks
    # `blockShapeOccludesSky` of the state's own shape: a thin board or a 4x4
    # post lets the sky down, a solid plate closes it.
    if shape is None:
        return None
    return (1, False) if shape_occludes_sky(*shape) else (0, True)


def shape_occludes_sky(flat, full):
    """`ShapeUtil.blockShapeOccludesSky`: a flat or empty shape lets the sky
    down, and so does a shape that is not a full block (a wall post)."""
    return not flat and full


def state_shape_sky(models, assets, name, properties):
    """`(is_flat, shape_full)` of the state's own model, the two questions
    `BlockBehaviour.propagatesSkylightDown` asks through
    `ShapeUtil.blockShapeOccludesSky`: an empty shape is flat (as air is),
    a 1/16-thin one is flat, and only a shape that is neither flat nor a full
    block occludes the sky. `None` without a model."""
    if not properties:
        return None
    cells, boxes = state_geometry(models, assets, name, properties)
    if cells is None:
        return None
    return shape_sky(cells, boxes)


def shape_sky(cells, boxes):
    """`(is_flat, is_full_block)` of a shape, the two questions
    `ShapeUtil.blockShapeOccludesSky` asks. An empty shape is flat, as air's
    is; a 1/16-thin box is flat; `is_full_block` is the every-cell test, unlike
    the post-friendly `cells_fill_their_footprint`."""
    if not boxes:
        return True, False
    flat = all(
        round((b[3] - b[0]) * 16) == 0
        or round((b[4] - b[1]) * 16) == 0
        or round((b[5] - b[2]) * 16) == 0
        for b in boxes
    )
    return flat, all(c for plane in cells for row in plane for c in row)


def occlusion_facts(kind, name, is_full, liquid, leaves):
    """`canOcclude`, `isSolidRender`, `getLightBlock` and
    `propagatesSkylightDown` of one state, as `BlockBehaviour` and vanilla's
    `.noOcclusion()` registrations give them.

    A drawn full cube does not imply a solid one: a block registered with
    `.noOcclusion()` keeps an empty occlusion shape, so `canOcclude` and
    `isSolidRender` are false even when its model fills the block (glass,
    ice, honey, slime, copper grates). `isSolidRender == getLightBlock == 15`
    only for a solid cube; a see-through cube dims the sky by 1 (0 when it
    propagates sky light, as glass does)."""
    no_occlusion = (
        kind in NO_OCCLUSION_TYPES or name in NO_OCCLUSION_NAMES or leaves
    )
    can_occlude = is_full and not no_occlusion
    solid_render = can_occlude
    if solid_render:
        dampening = 15
        skylight_down = False
    elif name in LIGHT_BLOCKING_NAMES:
        dampening = 15
        skylight_down = False
    elif leaves:
        # `LeavesBlock.getLightBlock` returns 1, and its full collision shape
        # leaves `BlockBehaviour.propagatesSkylightDown` at its default false:
        # a canopy dims the sky by one per leaf instead of hiding it, but does
        # not let it pass straight down.
        dampening = 1
        skylight_down = False
    elif kind in WATERLOGGED_SKYLIGHT_TYPES and is_full:
        # `WallBlock.propagatesSkylightDown` is `!WATERLOGGED`, so a dry wall
        # passes the sky straight down whatever its shape; a waterlogged one
        # falls back to `BlockBehaviour`'s default and dims it by one under a
        # full model (the `up=true` post). The caller only reaches here for a
        # full state, which for a wall is its post.
        dampening = 1
        skylight_down = False
    else:
        # `BlockBehaviour.propagatesSkylightDown`: a non-full shape propagates,
        # TransparentBlock forces it, TintedGlassBlock denies it.
        if kind in PROPAGATES_SKYLIGHT_TYPES:
            propagates = True
        elif no_occlusion:
            propagates = False
        else:
            propagates = not is_full
        dampening = 0 if propagates else 1
        if liquid:
            dampening = 1
        skylight_down = propagates or (not is_full)
    return can_occlude, solid_render, dampening, skylight_down


def _bits(value):
    return struct.unpack(">q", struct.pack(">d", value))[0]


def _change_planes(cells, axis):
    """The 1/16 planes along `axis` where the occupancy changes on some line."""
    sizes = [len(cells), len(cells[0]), len(cells[0][0])]
    others = [a for a in range(3) if a != axis]
    planes = {0, sizes[axis]}
    for a in range(sizes[others[0]]):
        for b in range(sizes[others[1]]):
            previous = None
            for k in range(sizes[axis]):
                index = [0, 0, 0]
                index[axis] = k
                index[others[0]] = a
                index[others[1]] = b
                current = cells[index[0]][index[1]][index[2]]
                if previous is not None and current != previous:
                    planes.add(k)
                previous = current
    return sorted(planes)


def compressed_grid(cells):
    """Collapse a 1/16 grid to the planes where its occupancy changes.

    The geometry stays identical, but Y only holds the block's own step
    planes (a slab is 0 and 0.5, not sixteen 1/16 steps).  Movement's step-up
    search reads those planes as candidate heights, so a fine uniform grid
    made it climb by a sliver, clip the slab and slide back."""
    boundaries = [_change_planes(cells, axis) for axis in range(3)]
    sizes = [len(boundaries[axis]) - 1 for axis in range(3)]
    occupied = []
    for x in range(sizes[0]):
        for y in range(sizes[1]):
            for z in range(sizes[2]):
                indexes = [boundaries[0][x], boundaries[1][y], boundaries[2][z]]
                occupied.append(1 if cells[indexes[0]][indexes[1]][indexes[2]] else 0)
    # Trim empty intervals at both ends; discrete bounds must match occupancy.
    extents = []
    for axis in range(3):
        other = [a for a in range(3) if a != axis]
        filled = []
        for step in range(sizes[axis]):
            hit = False
            for a in range(sizes[other[0]]):
                for b in range(sizes[other[1]]):
                    index = [0, 0, 0]
                    index[axis] = step
                    index[other[0]] = a
                    index[other[1]] = b
                    position = (
                        index[0] * sizes[1] * sizes[2] + index[1] * sizes[2] + index[2]
                    )
                    if occupied[position]:
                        hit = True
                        break
                if hit:
                    break
            filled.append(hit)
        if not any(filled):
            return None
        low = filled.index(True)
        high = len(filled) - 1 - filled[::-1].index(True)
        extents.append((low, high))
    coords = [
        [value / 16.0 for value in boundaries[axis][extents[axis][0] : extents[axis][1] + 2]]
        for axis in range(3)
    ]
    trimmed = []
    for x in range(extents[0][0], extents[0][1] + 1):
        for y in range(extents[1][0], extents[1][1] + 1):
            for z in range(extents[2][0], extents[2][1] + 1):
                trimmed.append(occupied[x * sizes[1] * sizes[2] + y * sizes[2] + z])
    return coords, trimmed


def grid_shape(coords, occupied):
    sizes = [len(coords[axis]) - 1 for axis in range(3)]
    return (
        TAG_COMPOUND,
        [
            ("canonical", (TAG_BYTE, 0)),
            ("cube", (TAG_BYTE, 0)),
            ("cube_axes", (TAG_BYTE, 0)),
            ("occupied", (TAG_BYTE_ARRAY, occupied)),
            ("x", (TAG_LONG_ARRAY, [_bits(v) for v in coords[0]])),
            ("y", (TAG_LONG_ARRAY, [_bits(v) for v in coords[1]])),
            ("z", (TAG_LONG_ARRAY, [_bits(v) for v in coords[2]])),
            ("discrete_min", (TAG_INT_ARRAY, [0, 0, 0])),
            ("discrete_max", (TAG_INT_ARRAY, sizes)),
        ],
    )


def collision_shapes(states, full, kinds, models, assets, empty_shape, block_shape):
    """Shapes list and per-state index: empty and unit cube stay the canonical
    0 and 1, every other state gets its own model geometry (slabs, stairs,
    fences, walls, panes, doors, trapdoors, snow layers, ...).  The earlier
    full-cube-or-empty answer made slabs and stairs full blocks and let a
    player walk through fences, so the client's prediction disagreed with the
    server's collision on a live 1.21.11 world."""
    shapes = [empty_shape, block_shape]
    keys = {}
    cached = []
    for name, properties in states:
        kind = kinds[name]
        cells = (
            None
            if kind in NO_COLLISION_TYPES
            else collision_cells(kind, models, assets, name, properties)
        )
        if kind in NO_COLLISION_TYPES or cells is None:
            cached.append(1 if cells is None and full[name] else 0)
            continue
        grid = compressed_grid(cells)
        if grid is None:
            cached.append(0)
            continue
        coords, occupied = grid
        if (
            coords == [[0.0, 1.0], [0.0, 1.0], [0.0, 1.0]]
            and all(occupied)
        ):
            cached.append(1)
            continue
        key = (
            tuple(_bits(v) for axis in coords for v in axis),
            bytes(occupied),
        )
        index = keys.get(key)
        if index is None:
            index = len(shapes)
            keys[key] = index
            shapes.append(grid_shape(coords, occupied))
        cached.append(index)
    return shapes, cached


def block_models(assets, name):
    short = name.split(":", 1)[1]
    path = assets / "blockstates" / (short + ".json")
    if not path.is_file():
        return []
    data = json.loads(path.read_text(encoding="utf-8"))
    names = []
    for variant in (data.get("variants") or {}).values():
        entries = variant if isinstance(variant, list) else [variant]
        names.extend(e.get("model") for e in entries if e.get("model"))
    for part in data.get("multipart") or []:
        apply = part.get("apply") or {}
        for entry in apply if isinstance(apply, list) else [apply]:
            if entry.get("model"):
                names.append(entry["model"])
    return names


def classify(models, assets, name, definition):
    kind = definition.get("type", "minecraft:block")
    if kind in INVISIBLE_TYPES:
        return False, [], 0
    # A model that fills the block on some axes (a full down/up element) does
    # not make a narrow block full: cactus is 14/16 wide for both its shape and
    # its collision, so it never occludes its neighbours' side faces.
    if name in MODEL_FULL_SHAPE_PARTIAL:
        return False, [MODEL_FULL_SHAPE_PARTIAL[name]], 1
    if kind in UNIT_SHAPE_TYPES:
        # `BlockBehaviour` gives these the unit cube for shape and collision
        # whatever their drawn model, so they are full occluding cubes.
        return True, [], 0
    refs = block_models(assets, name)
    shapes = []
    for ref in dict.fromkeys(refs):
        elements = models.elements(ref)
        if elements is None:
            continue
        if full_cube(elements):
            return True, [], len(refs)
        shapes.extend(outline_boxes(elements))
    if not shapes and kind not in NON_FULL_TYPES:
        return True, [], len(refs)
    return False, shapes, len(refs)


def block_tag_bundle(data, blocks, kinds, full):
    # JSON text, plus the heightmap motion and suffocation tags 1.21.11 does
    # not have yet (26.3's generator adds them).
    tags = {}
    for namespace in sorted(data.glob("*/tags/block")):
        ns = namespace.parent.parent.name
        for path in sorted(namespace.glob("*.json")):
            tags[f"{ns}:{path.stem}"] = path.read_text(encoding="utf-8")
    suffix = lambda name: name.split(":", 1)[1]
    motion = sorted(
        name for name in blocks if full[name] or kinds[name] == "minecraft:liquid"
    )
    no_leaves = [name for name in motion if "leaves" not in name]
    tag_text = lambda values: json.dumps({"replace": False, "values": values})
    # BambooStalkBlock.canSurvive and BambooFeature.place in 1.21.11.
    for alias, native in (
        ("minecraft:supports_bamboo", "minecraft:bamboo_plantable_on"),
        ("minecraft:beneath_bamboo_podzol_replaceable", "minecraft:dirt"),
    ):
        if native in tags:
            tags.setdefault(alias, tag_text([f"#{native}"]))
    # ChorusPlantFeature and ChorusFlowerBlock check END_STONE directly in 1.21.11.
    if "minecraft:end_stone" in blocks:
        for name in ("supports_chorus_plant", "supports_chorus_flower"):
            tags.setdefault(f"minecraft:{name}", tag_text(["minecraft:end_stone"]))
    # Both seagrass classes exclude MAGMA_BLOCK directly in 1.21.11.
    if "minecraft:magma_block" in blocks:
        tags.setdefault("minecraft:cannot_support_seagrass", tag_text(["minecraft:magma_block"]))
    tags["minecraft:blocks_motion"] = tag_text(motion)
    tags["minecraft:blocks_motion_no_leaves"] = tag_text(no_leaves)
    # Ocean-floor heightmaps use blocksMotion. Motion-blocking heightmaps
    # already account for fluid states independently.
    tags["minecraft:blocks_motion_in_heightmap"] = tag_text(
        [name for name in motion if kinds[name] != "minecraft:liquid"]
    )
    tags["minecraft:blocks_motion_in_heightmap_no_leaves"] = tag_text(
        [name for name in no_leaves if kinds[name] != "minecraft:liquid"]
    )
    tags["minecraft:blocks_fluid_flow"] = tag_text(
        ["#minecraft:blocks_motion", "#minecraft:all_signs"]
    )
    tags["minecraft:causes_suffocation"] = tag_text(["#minecraft:blocks_motion"])
    tags["minecraft:suppresses_bounce"] = tag_text(
        sorted(name for name in blocks if suffix(name) == "honey_block")
    )
    tags["minecraft:uncarvable"] = tag_text(["minecraft:bedrock"])
    return tags


def write_feature_command_ids(root, features):
    path = root / "command-registries.json"
    commands = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    registries = commands.setdefault("by_registry", {})
    # Horizon's command registry uses the 26.3 name for configured features.
    registries.setdefault("minecraft:worldgen/feature", {})["ids"] = sorted(features)
    path.write_text(json.dumps(commands, indent=2) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--reports", type=Path, required=True)
    parser.add_argument("--root", type=Path, required=True)
    args = parser.parse_args()

    root = args.root
    assets = root / "assets" / "minecraft"
    blocks = json.loads((args.reports / "blocks.json").read_text(encoding="utf-8"))
    items = json.loads((args.reports / "items.json").read_text(encoding="utf-8"))
    registries = json.loads((args.reports / "registries.json").read_text(encoding="utf-8"))
    item_names = set(items)
    physics_path = root / "block-physics.json"
    block_physics = {}
    item_bindings = {}
    if physics_path.is_file():
        physics = json.loads(physics_path.read_text(encoding="utf-8"))
        if physics.get("version") != "1.21.11" or physics.get("data_version") != DATA_VERSION:
            raise ValueError("block physics must come from 1.21.11 (DataVersion 4671)")
        block_physics = physics["blocks"]
        item_bindings = physics.get("items", {})

    # Map colors are not in the server report; keep the ones an earlier
    # `horizon-prepare` export (Java `VanillaGameplayFactsExporter`) wrote.
    # Registry order: state id -> everything else.
    state_count = 0
    for block in blocks.values():
        for state in block.get("states", []):
            state_count = max(state_count, state["id"] + 1)
    preserved_colors = preserved_map_colors(root / "gameplay-facts.json", state_count)
    states = [None] * state_count
    blocks_by_name = {}
    for name, block in blocks.items():
        blocks_by_name[name] = block
        for state in block.get("states", []):
            states[state["id"]] = (name, state.get("properties") or {})

    models = Models(assets)
    kinds = {}
    full = {}
    outlines = {}
    offset_kinds = {}
    for name, block in blocks.items():
        definition = block.get("definition") or {}
        kinds[name] = definition.get("type", "minecraft:block")
        offset_kinds[name] = block_offset_kind(name)
        is_full, boxes, _ = classify(models, assets, name, definition)
        full[name] = is_full
        outlines[name] = boxes or ([[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]] if is_full else [])

    facts = []
    behaviour_states = []
    for state_id, (name, properties) in enumerate(states):
        kind = kinds[name]
        is_full = full[name]
        offset_kind = offset_kinds[name]
        # `minecraft:grass` is both GrassBlock's type and the plant family's
        # name in `NON_FULL_TYPES`: a full cube is never a plant, whatever its
        # type says. A block that is only narrow in its shape (cactus draws a
        # full down/up element but is `Block.column(14, ...)`) is not a plant
        # either: it keeps its hardness and never becomes replaceable.
        plant = kind in PLANT_TYPES and not is_full and name not in MODEL_FULL_SHAPE_PARTIAL
        # `LightBlock` draws nothing; its light level comes from the block, not
        # the report (`getLightEmission` = `state.level`), so `light[level=15]`
        # is as bright as glowstone and still invisible like air.
        invisible = kind in INVISIBLE_TYPES
        air = kind == "minecraft:air"
        liquid = kind == "minecraft:liquid"
        leaves = kind in LEAVES_TYPES
        boxes = outlines[name]
        if not invisible:
            # The block's `full` is true when any variant is a full cube (a
            # slab's double variant), so a state's facts come from its own
            # model: otherwise a bottom slab reads as a full, suffocating cube
            # and LocalPlayer's closest-space nudge pushes the player off it.
            # A block in `MODEL_FULL_SHAPE_PARTIAL` keeps the narrow shape its
            # own `getShape`/`getCollisionShape` report, whatever its model's
            # bounding box says.
            if kind in UNIT_SHAPE_TYPES:
                # Collision and occlusion are the unit cube (the shapes list
                # keeps 0/1 canonical), but `getShape` (the pick box and the
                # destroy-particle volume) is the class's own narrower box.
                is_full = True
                boxes = unit_shape_get_shape(kind, properties, name)
            else:
                cells, state_boxes = state_geometry(models, assets, name, properties)
                picked = special_pick_shape(kind, name, properties)
                if name in MODEL_FULL_SHAPE_PARTIAL:
                    is_full = False
                elif cells is not None:
                    is_full = state_is_full(cells, is_full)
                    if picked is not None:
                        # A block family whose `getShape` is built in code
                        # (berry bush, crop, heads) overrides the drawn model.
                        boxes = union_boxes(picked)
                        if not picked:
                            is_full = False
                    elif is_full or state_boxes:
                        boxes = outline_for_state(kind, properties, is_full, state_boxes, name)
                    elif fallback := (
                        cross_pick_boxes(name, properties) or cross_pick_boxes(kind, properties)
                    ):
                        # A rotated cross, or an empty block-entity model, has
                        # no box. The class `getShape` is still the pick ray.
                        boxes = fallback
                elif picked is not None:
                    boxes = union_boxes(picked)
                    if not picked:
                        is_full = False
                elif fallback := (
                    cross_pick_boxes(name, properties) or cross_pick_boxes(kind, properties)
                ):
                    boxes = fallback
        elif picked := outline_for_state(kind, properties, False, [], name):
            # Invisible blocks skip the model path. `structure_void` still has
            # `StructureVoidBlock.SHAPE`; air, fluids and light stay empty.
            boxes = picked
        emission = state_emission(kind, name, properties)
        # `BlockBehaviour.propagatesSkylightDown` (and `isShapeFullBlock`, the
        # only thing its default reads) looks at the state's own shape, not the
        # block's full variant. A wall post fills its 4x4 footprint alone; a
        # tall sign's hanging board touches neither edge. Both must be read
        # per state, or a see-through shape takes a full cube's light rules.
        sky = None
        if kind in SHAPED_SKYLIGHT_TYPES:
            sky = shaped_skylight(
                kind, properties, state_shape_sky(models, assets, name, properties)
            )
        if kind in UNIT_SHAPE_TYPES:
            can_occlude, solid_render, dampening, skylight_down = entity_occlusion_facts(
                kind, properties
            )
        else:
            can_occlude, solid_render, dampening, skylight_down = occlusion_facts(
                kind, name, is_full, liquid, leaves
            )
        if sky is not None:
            dampening, skylight_down = sky
        facts.append(
            {
                "id": state_id,
                "emission": emission,
                "dampening": dampening,
                "skylight_down": skylight_down,
                "shape_occlusion": False if kind in UNIT_SHAPE_TYPES else is_full,
                "can_occlude": can_occlude,
                "solid_render": solid_render,
                "hardness": HARDNESS.get(name, 0.0 if plant else 0.6),
                "requires_tool": False,
                "replaceable": plant or air or liquid,
                "random_ticks": leaves or plant or name in RANDOM_TICK_NAMES,
                "block_entity": kind in BLOCK_ENTITY_TYPES,
                "render_shape": "INVISIBLE" if invisible else "MODEL",
                "terrain_particles": name not in NO_TERRAIN_PARTICLES,
                "liquid": liquid,
                "ignited_by_lava": False,
                "push": "NORMAL",
                "offset": offset_kind is not None and not is_full,
                "offset_kind": offset_kind if not is_full else None,
                "full_collision": is_full,
                "friction": FRICTION.get(name, 0.6),
                "explosion_resistance": block_physics.get(name, {}).get("explosion_resistance", 0.0),
                "item": name if name in item_names else "minecraft:air",
                "sound": sound_entry(name),
                "outline": boxes,
                "outline_edges": [],
                "map_color": preserved_colors[state_id],
            }
        )
        behaviour_states.append(behaviour_state(
            is_full, not (air or liquid), block_physics.get(name, {}),
            air=air, fluid=seagrass_fluid_state(name, properties),
        ))

    gameplay = {"states": facts}
    with (root / "gameplay-facts.json").open("w", encoding="utf-8") as stream:
        json.dump(gameplay, stream, separators=(",", ":"))

    # The behaviour export lists blocks in registry order: the order their
    # first state appears in the state ids.
    registry_blocks = []
    seen_blocks = set()
    for name, _ in states:
        if name not in seen_blocks:
            seen_blocks.add(name)
            registry_blocks.append(name)
    behaviour_blocks = []
    for name in registry_blocks:
        kind = kinds[name]
        classes = TYPE_CLASSES.get(kind, ["Block"])
        entry = {"name": name, "class": classes, "fields": {}}
        if any("SignBlock" in cls for cls in classes):
            wood = name.split(":", 1)[1]
            for suffix in (
                "_wall_hanging_sign",
                "_hanging_sign",
                "_wall_sign",
                "_sign",
            ):
                if wood.endswith(suffix):
                    wood = wood[: -len(suffix)]
                    break
            entry["fields"]["type"] = {"name": wood}
        if any(cls in ("LeavesBlock", "MangroveLeavesBlock") for cls in classes):
            entry["fields"]["leaves"] = {"persistent": False}
        behaviour_blocks.append(entry)
    fluid_registry = registries.get("minecraft:fluid", {}).get("entries", {})
    fluids = [
        name
        for name, _ in sorted(
            fluid_registry.items(), key=lambda item: item[1].get("protocol_id", 0)
        )
    ]
    behaviours = {
        "blocks": behaviour_blocks,
        "states": behaviour_states,
        "fluids": fluids,
        "items": item_bindings,
        "fire": {},
    }
    with (root / "block-behaviours.json").open("w", encoding="utf-8") as stream:
        json.dump(behaviours, stream, separators=(",", ":"))

    # movement-properties.nbt
    names = list(blocks)
    movement_blocks = []
    for name in names:
        movement_blocks.append(
            (
                name,
                (
                    TAG_COMPOUND,
                    [
                        ("friction", (TAG_FLOAT, FRICTION.get(name, 0.6))),
                        ("speedFactor", (TAG_FLOAT, SPEED_FACTOR.get(name, 1.0))),
                        ("jumpFactor", (TAG_FLOAT, JUMP_FACTOR.get(name, 1.0))),
                        (
                            "bounceRestitution",
                            (TAG_FLOAT, BOUNCE.get(name, 0.0)),
                        ),
                        (
                            "fallDistanceReduction",
                            (TAG_FLOAT, FALL_DISTANCE_REDUCTION.get(name, 0.0)),
                        ),
                        ("fenceGate", (TAG_BYTE, 1 if kinds[name] == "minecraft:fence_gate" else 0)),
                    ],
                ),
            )
        )
    movement = (
        TAG_COMPOUND,
        [
            ("DataVersion", (TAG_INT, DATA_VERSION)),
            (
                "states",
                (TAG_LIST, (TAG_COMPOUND, [state_tag(n, p) for n, p in states])),
            ),
            ("blocks", (TAG_COMPOUND, movement_blocks)),
        ],
    )
    write_nbt(root / "movement-properties.nbt", movement)

    # cached-collision.nbt: two canonical shapes (empty, unit cube) and a
    # per-state index into them.
    empty_shape = (
        TAG_COMPOUND,
        [
            ("canonical", (TAG_BYTE, 1)),
            ("cube", (TAG_BYTE, 0)),
            ("cube_axes", (TAG_BYTE, 0)),
            ("occupied", (TAG_BYTE_ARRAY, [])),
            ("x", (TAG_LONG_ARRAY, [0])),
            ("y", (TAG_LONG_ARRAY, [0])),
            ("z", (TAG_LONG_ARRAY, [0])),
            ("discrete_min", (TAG_INT_ARRAY, [0, 0, 0])),
            ("discrete_max", (TAG_INT_ARRAY, [0, 0, 0])),
        ],
    )
    one = struct.unpack(">q", struct.pack(">d", 1.0))[0]
    block_shape = (
        TAG_COMPOUND,
        [
            ("canonical", (TAG_BYTE, 2)),
            ("cube", (TAG_BYTE, 1)),
            ("cube_axes", (TAG_BYTE, 7)),
            ("occupied", (TAG_BYTE_ARRAY, [1])),
            ("x", (TAG_LONG_ARRAY, [0, one])),
            ("y", (TAG_LONG_ARRAY, [0, one])),
            ("z", (TAG_LONG_ARRAY, [0, one])),
            ("discrete_min", (TAG_INT_ARRAY, [0, 0, 0])),
            ("discrete_max", (TAG_INT_ARRAY, [1, 1, 1])),
        ],
    )
    collision_shapes_list, cached = collision_shapes(
        states, full, kinds, models, assets, empty_shape, block_shape
    )
    collision = (
        TAG_COMPOUND,
        [
            ("DataVersion", (TAG_INT, DATA_VERSION)),
            (
                "states",
                (TAG_LIST, (TAG_COMPOUND, [state_tag(n, p) for n, p in states])),
            ),
            (
                "shapes",
                (TAG_LIST, (TAG_COMPOUND, collision_shapes_list)),
            ),
            ("cached_shapes", (TAG_INT_ARRAY, cached)),
        ],
    )
    write_nbt(root / "cached-collision.nbt", collision)

    # occlusion.nbt: the per-state occlusion shape (`getFaceOcclusionShape`
    # feeds `BlockStatePairKey`'s face test), in the same `cached_shapes`
    # layout as cached-collision.nbt. A state that does not occlude
    # (`can_occlude` false — glass, ice, leaves, fluids, doors, every plant)
    # gets the empty canonical shape, so its face never hides a neighbour's.
    # A full occluding cube is the canonical block shape; anything else keeps
    # its own geometry, whose faces `FaceVisibility` reads per direction.
    # `FaceVisibility::new` then culls glass-against-glass, leaves and panes
    # exactly as vanilla's `skipRendering` does.
    occlusion_shapes = [empty_shape, block_shape]
    occlusion_keys = {}
    occlusion_cached = []
    can_occlude_by_block = {}
    for name in names:
        kind = kinds[name]
        can_occlude_by_block[name] = occlusion_facts(
            kind, name, full[name], kind == "minecraft:liquid", kind in LEAVES_TYPES
        )[0]
    for name, properties in states:
        kind = kinds[name]
        if not can_occlude_by_block[name]:
            occlusion_cached.append(0)
            continue
        cells = occlusion_cells(kind, models, assets, name, properties)
        if cells is None:
            occlusion_cached.append(1)
            continue
        grid = compressed_grid(cells)
        if grid is None:
            occlusion_cached.append(0)
            continue
        coords, occupied = grid
        if coords == [[0.0, 1.0], [0.0, 1.0], [0.0, 1.0]] and all(occupied):
            occlusion_cached.append(1)
            continue
        key = (
            tuple(_bits(v) for axis in coords for v in axis),
            bytes(occupied),
        )
        index = occlusion_keys.get(key)
        if index is None:
            index = len(occlusion_shapes)
            occlusion_keys[key] = index
            occlusion_shapes.append(grid_shape(coords, occupied))
        occlusion_cached.append(index)
    occlusion = (
        TAG_COMPOUND,
        [
            ("DataVersion", (TAG_INT, DATA_VERSION)),
            (
                "states",
                (TAG_LIST, (TAG_COMPOUND, [state_tag(n, p) for n, p in states])),
            ),
            (
                "shapes",
                (TAG_LIST, (TAG_COMPOUND, occlusion_shapes)),
            ),
            ("cached_shapes", (TAG_INT_ARRAY, occlusion_cached)),
        ],
    )
    write_nbt(root / "occlusion.nbt", occlusion)

    # render-definitions.json: per block the `SkipRendering` rule, the bars tag
    # and the occlusion flags the mesher reads. Without it the 1.21.11 client
    # fell back to an empty `FaceVisibility`, which draws every face with no
    # neighbour-pair culling: two glass blocks each drew their shared face.
    state_ids = {}
    for state_id, (name, _properties) in enumerate(states):
        state_ids.setdefault(name, []).append(state_id)
    # `bars_tag` is membership in the `minecraft:bars` block tag (the copper
    # and iron bars), not the `IronBarsBlock` type: plain and stained glass
    # panes share that type but are not bars, so their joining shape is the
    # pane rule alone.
    bars_members = set()
    for bars_path in root.glob("data/*/tags/block/bars.json"):
        for value in json.loads(bars_path.read_text(encoding="utf-8")).get("values", []):
            bars_members.add(value)
    render_definitions = {}
    for name in names:
        kind = kinds[name]
        rule = render_rule(kind)
        bars_tag = rule == "bars" and name in bars_members
        render_definitions[name] = {
            "can_occlude": can_occlude_by_block[name],
            "bars_tag": bars_tag,
            "rule": rule,
            "states": state_ids[name],
            "default": state_ids[name][0],
        }
    (root / "render-definitions.json").write_text(
        json.dumps(render_definitions, ensure_ascii=False, sort_keys=True),
        encoding="utf-8",
    )

    tags = block_tag_bundle(root / "data", blocks, kinds, full)
    with (root / "block-tags.json").open("w", encoding="utf-8") as stream:
        json.dump(tags, stream, separators=(",", ":"))

    # The world generator's bundle. 26.3's prepare builds it from the same
    # data folders; 1.21.11 has no prepare yet. `rules` and `conditions` are
    # the 26.3 material-rule registries, which 1.21.11 does not have: empty.
    worldgen = root / "worldgen"
    worldgen.mkdir(exist_ok=True)

    def fix_density(node):
        if isinstance(node, dict):
            if "argument1" in node:
                node["left"] = node.pop("argument1")
            if "argument2" in node:
                node["right"] = node.pop("argument2")
            # 26.3 renamed the End islands density node and keeps one cache
            # node; the finer caches only differ in how often they recompute.
            if node.get("type") == "minecraft:end_islands":
                node["type"] = "minecraft:end_outer_islands"
            if node.get("type") in (
                "minecraft:cache_once",
                "minecraft:cache_all_in_cell",
                "minecraft:flat_cache",
                "minecraft:cache_2d",
            ):
                node["type"] = "minecraft:cache"
            if node.get("type") == "minecraft:y_clamped_gradient":
                node["type"] = "minecraft:gradient"
                node["axis"] = "y"
                node["from_coordinate"] = node.pop("from_y")
                node["to_coordinate"] = node.pop("to_y")
            if node.get("type") == "minecraft:invert":
                # 1.21.11's invert is the graph's reciprocal.
                node["type"] = "minecraft:reciprocal"
            # Vanilla names a node's single child `argument`; the 26.3 graph
            # calls it `input`.
            if "argument" in node:
                node["input"] = node.pop("argument")
            if node.get("type") in (
                "minecraft:shift",
                "minecraft:shift_a",
                "minecraft:shift_b",
            ) and isinstance(node.get("input"), str):
                # 1.21.11 names the offset noise `input`.
                node["noise"] = node.pop("input")
            if node.get("type") == "minecraft:interpolated":
                if "xz_cell_count" in node:
                    node["cell_size_xz"] = node.pop("xz_cell_count")
                if "y_cell_count" in node:
                    node["cell_size_y"] = node.pop("y_cell_count")
            for child in node.values():
                fix_density(child)
        elif isinstance(node, list):
            for child in node:
                fix_density(child)

    material_rules = {}

    def bundle(folder):
        out = {}
        for namespace in (root / "data").glob("*"):
            path = namespace / folder
            if not path.is_dir():
                continue
            for file in sorted(path.rglob("*.json")):
                key = f"{namespace.name}:{file.relative_to(path).with_suffix('').as_posix()}"
                text = file.read_text(encoding="utf-8")
                if folder == "worldgen/configured_carver":
                    # The carver decoders read type and config at the top level.
                    doc = json.loads(text)
                    if isinstance(doc.get("config"), dict):
                        doc = {"type": doc.get("type"), **doc["config"]}
                        # 1.21.11 spells the canyon's vertical scale `yScale`
                        # beside the shape; the decoder reads it inside.
                        if "yScale" in doc:
                            scale = doc.pop("yScale")
                            if isinstance(doc.get("shape"), dict):
                                doc["shape"]["y_scale"] = scale
                            else:
                                doc["y_scale"] = scale
                        text = json.dumps(doc, separators=(",", ":"))
                elif folder in ("worldgen/configured_feature", "worldgen/placed_feature"):
                    text = json.dumps(feature_definition(json.loads(text)), separators=(",", ":"))
                elif folder == "worldgen/noise":
                    # The noise decoder reads the 26.3 export's field names.
                    doc = legacy_noise(json.loads(text))
                    text = json.dumps(doc, separators=(",", ":"))
                elif folder == "worldgen/noise_settings":
                    doc = json.loads(text)
                    # 26.3 calls the preliminary surface router field
                    # chunk_surface_level; the router holds inline densities.
                    router = doc.get("noise_router")
                    if isinstance(router, dict):
                        if "preliminary_surface_level" in router:
                            router["chunk_surface_level"] = router.pop(
                                "preliminary_surface_level"
                            )
                        for value in router.values():
                            fix_density(value)
                    # 1.21.11 carries the surface rule inline; 26.3 names a
                    # material rule for it. The rule keeps the settings' id.
                    if "material_rule" not in doc and "surface_rule" in doc:
                        material_rules[key] = json.dumps(
                            doc.pop("surface_rule"), separators=(",", ":")
                        )
                        doc["material_rule"] = key
                    text = json.dumps(doc, separators=(",", ":"))
                elif folder == "worldgen/density_function":
                    doc = json.loads(text)
                    fix_density(doc)
                    text = json.dumps(doc, separators=(",", ":"))
                out[key] = text
        return out

    def write_bundle(name, value):
        with (worldgen / f"{name}.json").open("w", encoding="utf-8") as stream:
            json.dump(value, stream, separators=(",", ":"))

    air_names = {name for name in blocks if kinds[name] == "minecraft:air"}
    fluid_names = {name for name in blocks if kinds[name] == "minecraft:liquid"}
    write_bundle(
        "block_flags", [[name in air_names, name in fluid_names] for name, _ in states]
    )
    write_bundle("block_tags", tags)
    write_bundle("fluid_tags", bundle("tags/fluid"))
    configured_features = bundle("worldgen/configured_feature")
    write_bundle("features", configured_features)
    write_feature_command_ids(root, configured_features)
    for name, folder in {
        "biomes": "worldgen/biome",
        "biome_tags": "tags/worldgen/biome",
        "carvers": "worldgen/configured_carver",
        "conditions": None,
        "densities": "worldgen/density_function",
        "feature_tags": "tags/worldgen/feature",
        "noises": "worldgen/noise",
        "placed_features": "worldgen/placed_feature",
        "processor_lists": "worldgen/processor_list",
        "settings": "worldgen/noise_settings",
        "state_providers": None,
        "structure_sets": "worldgen/structure_set",
        "structures": "worldgen/structure",
        "template_pools": "worldgen/template_pool",
        "world_presets": "worldgen/world_preset",
    }.items():
        write_bundle(name, {} if folder is None else bundle(folder))
    write_bundle("rules", material_rules)

    # The generator's block behaviour bundle. 26.3 exports it from the server
    # jar's block classes; 1.21.11 has only the registry report, so the same
    # loader formats are written from the definitions: properties and survival
    # rules from the definition type, and the canonical full/empty cube for
    # collision, support and occlusion shapes.
    blocks_dir = worldgen / "blocks"
    blocks_dir.mkdir(exist_ok=True)
    flags = {}
    for name in blocks:
        kind = kinds[name]
        value = 0
        if full[name]:
            value |= 16
        if (kind in PLANT_TYPES and not full[name]) or kind in ("minecraft:air", "minecraft:liquid"):
            value |= 4
        if kind == "minecraft:liquid":
            value |= 8
        flags[name] = value
    table = (
        TAG_COMPOUND,
        [
            ("DataVersion", (TAG_INT, DATA_VERSION)),
            (
                "states",
                (TAG_LIST, (TAG_COMPOUND, [state_tag(n, p) for n, p in states])),
            ),
            (
                "shapes",
                (TAG_LIST, (TAG_COMPOUND, collision_shapes_list)),
            ),
            ("cached_shapes", (TAG_INT_ARRAY, cached)),
        ],
    )
    write_nbt(blocks_dir / "cached-collision.nbt", table)
    write_nbt(
        blocks_dir / "cached-support.nbt",
        (TAG_COMPOUND, [("Kind", (TAG_STRING, "block_support"))] + table[1]),
    )
    write_nbt(
        blocks_dir / "block-properties.nbt",
        (
            TAG_COMPOUND,
            [
                ("DataVersion", (TAG_INT, DATA_VERSION)),
                (
                    "states",
                    (TAG_LIST, (TAG_COMPOUND, [state_tag(n, p) for n, p in states])),
                ),
                ("blocks", (TAG_COMPOUND, [(n, (TAG_BYTE, f)) for n, f in flags.items()])),
                ("occlusion", table),
            ],
        ),
    )
    survival = {}
    for name in blocks:
        kind = kinds[name]
        rule = SURVIVAL_RULES.get(kind, "Always")
        if kind in ("minecraft:stem", "minecraft:attached_stem"):
            rule = (
                "TagBelow:minecraft:supports_melon_stem"
                if "melon" in name
                else "TagBelow:minecraft:supports_pumpkin_stem"
            )
        elif kind == "minecraft:fungus":
            rule = (
                "TagBelow:minecraft:supports_crimson_fungus"
                if "crimson" in name
                else "TagBelow:minecraft:supports_warped_fungus"
            )
        elif kind == "minecraft:roots":
            rule = (
                "TagBelow:minecraft:supports_crimson_roots"
                if "crimson" in name
                else "TagBelow:minecraft:supports_warped_roots"
            )
        survival[name] = rule
    with (blocks_dir / "survival-rules.json").open("w", encoding="utf-8") as stream:
        json.dump(survival, stream, separators=(",", ":"))
    with (blocks_dir / "survival-extra-definitions.json").open(
        "w", encoding="utf-8"
    ) as stream:
        json.dump(
            {
                "fence_gates": sorted(
                    name for name in blocks if kinds[name] == "minecraft:fence_gate"
                ),
                "ignition_odds": {name: 0 for name in blocks},
            },
            stream,
            separators=(",", ":"),
        )
    with (blocks_dir / "placement-definitions.json").open(
        "w", encoding="utf-8"
    ) as stream:
        json.dump(
            {
                "double_plants": sorted(
                    name
                    for name in blocks
                    if kinds[name]
                    in (
                        "minecraft:double_plant",
                        "minecraft:tall_flower",
                        "minecraft:tall_seagrass",
                        "minecraft:pitcher_crop",
                        "minecraft:small_dripleaf",
                    )
                ),
                "mossy_carpets": sorted(
                    name for name in blocks if kinds[name] == "minecraft:mossy_carpet"
                ),
            },
            stream,
            separators=(",", ":"),
        )
    biome_parameters = args.reports / "biome_parameters"
    if biome_parameters.is_dir():
        shutil.copytree(biome_parameters, worldgen / "biome_parameters", dirs_exist_ok=True)
    template_source = root / "data/minecraft/structure"
    if template_source.is_dir():
        shutil.copytree(template_source, worldgen / "structure/minecraft", dirs_exist_ok=True)
        # The loader reads packed paths before loose files and rebuilds a missing cache.
        (root / "horizon-data.bin").unlink(missing_ok=True)
    # The data generator nests the reports under the namespace; the loader
    # reads one JSON file per preset at the top of the folder.
    nested = worldgen / "biome_parameters/minecraft"
    if nested.is_dir():
        for file in nested.glob("*.json"):
            shutil.copy2(file, worldgen / "biome_parameters" / file.name)

    defaults = {name: doc.get("components", {}) for name, doc in items.items()}
    with (root / "items.json").open("w", encoding="utf-8") as stream:
        json.dump(defaults, stream, separators=(",", ":"))

    landing = {}
    for name in blocks:
        short = name.split(":", 1)[1]
        landing[name] = {"fall": "Block", "bounce": False}
        if short in ("hay_block",):
            landing[name]["fall"] = "HayBlock"
        elif short in ("slime_block",):
            landing[name]["fall"] = "SlimeBlock"
        elif short in ("honey_block",):
            landing[name]["fall"] = "HoneyBlock"
            landing[name]["volume"] = float_bits(1.0)
            landing[name]["pitch"] = float_bits(0.5)
        elif short in ("powder_snow",):
            landing[name]["fall"] = "PowderSnowBlock"
        elif short in ("pointed_dripstone", "stalactite"):
            landing[name]["fall"] = "PointedDripstoneBlock"
        elif short in ("farmland",):
            landing[name]["fall"] = "FarmlandBlock"
            landing[name]["base"] = "minecraft:dirt"
        elif short in ("turtle_egg",):
            landing[name]["fall"] = "TurtleEggBlock"
        elif short in ("shelf_mushroom", "brown_mushroom_block"):
            landing[name]["bounce"] = True
    with (root / "landing-definitions.json").open("w", encoding="utf-8") as stream:
        json.dump(landing, stream, separators=(",", ":"))

    damage = []
    damage_dir = root / "data/minecraft/damage_type"
    if damage_dir.is_dir():
        for path in sorted(damage_dir.glob("*.json")):
            definition = json.loads(path.read_text(encoding="utf-8"))
            damage.append(
                {
                    "id": f"minecraft:{path.stem}",
                    "message_id": definition.get("message_id", path.stem),
                    "exhaustion": float_bits(definition.get("exhaustion", 0.1)),
                    "scaling": definition.get(
                        "scaling", "when_caused_by_living_non_player"
                    ),
                    "effects": definition.get("effects", "hurt"),
                    "death_message_type": definition.get("death_message_type", "default"),
                }
            )
    catalog = {"data_version": DATA_VERSION, "types": damage}
    with (root / "damage-catalog.json").open("w", encoding="utf-8") as stream:
        json.dump(catalog, stream, separators=(",", ":"))
    with (root / "player-float-ids.json").open("w", encoding="utf-8") as stream:
        json.dump({"health": 9, "absorption": 17}, stream, separators=(",", ":"))

    # The creative tabs are code, not data: 1.21.11 has no export for them yet
    # (the server jar is obfuscated), so the tab list stays empty rather than
    # inventing ids. Opening the creative inventory shows no tabs.
    if not (root / "creative-inventory.json").exists() and not (
        root / "creative-tabs.json"
    ).exists():
        (root / "creative-tabs.json").write_text("[]", encoding="utf-8")

    # attributes.json: the registered attributes and the player's bases. Mob
    # bases are left absent; they are not needed to open a world and fight.
    attributes = []
    attribute_ids = []
    for name, entry in registries.get("minecraft:attribute", {}).get("entries", {}).items():
        attributes.append({"id": name, "default": bits(0.0), "syncable": False})
        attribute_ids.append(name)
    player = {}
    for name, value in PLAYER_ATTRIBUTES.items():
        if name in attribute_ids:
            player[name] = bits(value)
    catalog = {
        "data_version": DATA_VERSION,
        "attributes": attributes,
        "entities": {"minecraft:player": player},
    }
    with (root / "attributes.json").open("w", encoding="utf-8") as stream:
        json.dump(catalog, stream, separators=(",", ":"))

    print(
        f"states {len(states)}, blocks {len(blocks)}, full cubes "
        f"{sum(1 for v in full.values() if v)}, items {len(defaults)}, "
        f"attributes {len(attributes)}"
    )


def bits(value):
    return f"{struct.unpack('>Q', struct.pack('>d', float(value)))[0]:016x}"


def float_bits(value):
    return f"{struct.unpack('>I', struct.pack('>f', float(value)))[0]:08x}"


PLAYER_ATTRIBUTES = {
    "minecraft:max_health": 20.0,
    "minecraft:max_absorption": 0.0,
    "minecraft:movement_speed": 0.1,
    "minecraft:flying_speed": 0.05,
    "minecraft:attack_damage": 1.0,
    "minecraft:attack_speed": 4.0,
    "minecraft:armor": 0.0,
    "minecraft:armor_toughness": 0.0,
    "minecraft:knockback_resistance": 0.0,
    "minecraft:luck": 0.0,
    "minecraft:scale": 1.0,
    "minecraft:step_height": 0.6,
    "minecraft:gravity": 0.08,
    "minecraft:jump_strength": 0.42,
    "minecraft:safe_fall_distance": 3.0,
    "minecraft:fall_damage_multiplier": 1.0,
    "minecraft:burning_time": 1.0,
    "minecraft:explosion_knockback_resistance": 0.0,
    "minecraft:mining_efficiency": 0.0,
    "minecraft:movement_efficiency": 0.0,
    "minecraft:sneaking_speed": 0.3,
    "minecraft:water_movement_efficiency": 0.0,
    "minecraft:block_interaction_range": 4.5,
    "minecraft:entity_interaction_range": 3.0,
    "minecraft:block_break_speed": 1.0,
    "minecraft:camera_distance": 4.0,
    "minecraft:oxygen_bonus": 0.0,
    "minecraft:submerged_mining_speed": 0.2,
}


if __name__ == "__main__":
    main()

