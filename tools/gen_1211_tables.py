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
    if kind in provider_types:
        result["type"] = provider_types[kind]
    if kind == "minecraft:spring_feature" and isinstance(result.get("state"), dict):
        state = result["state"]
        if "Name" in state:
            result["state"] = {"id": state["Name"]}
            if "Properties" in state:
                result["state"]["properties"] = state["Properties"]
    return result

DATA_VERSION = 4671

# block states with no render geometry at all
INVISIBLE_TYPES = {
    "minecraft:air",
    "minecraft:liquid",
    "minecraft:light",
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
}

# non-full definition types that vanilla gives a random `OffsetType` (plants
# and the like). Structural non-full shapes (slabs, stairs, fences, walls,
# doors, ...) must not move: a random offset on them tears gaps into them and
# into the blocks around them. `minecraft:grass` is GrassBlock's type and is
# left out for the same reason (`PLANT_TYPES` also holds it via
# `NON_FULL_TYPES`).
OFFSET_TYPES = {
    "minecraft:flower",
    "minecraft:tall_flower",
    "minecraft:flower_bed",
    "minecraft:sapling",
    "minecraft:tall_grass",
    "minecraft:double_plant",
    "minecraft:mushroom",
    "minecraft:fungus",
    "minecraft:roots",
    "minecraft:nether_sprouts",
    "minecraft:coral_plant",
    "minecraft:coral_fan",
    "minecraft:base_coral_plant",
    "minecraft:base_coral_fan",
    "minecraft:sea_pickle",
    "minecraft:mangrove_propagule",
    "minecraft:azalea",
    "minecraft:bush",
    "minecraft:cactus_flower",
    "minecraft:eyeblossom",
    "minecraft:short_dry_grass",
    "minecraft:tall_dry_grass",
    "minecraft:dry_vegetation",
    "minecraft:firefly_bush",
    "minecraft:waterlily",
}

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
    "minecraft:enchantment_table": ["EnchantmentTableBlock", "Block"],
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
    "minecraft:seagrass": ["SeagrassBlock", "Block"],
    "minecraft:tall_seagrass": ["TallSeagrassBlock", "Block"],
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

# blocks that let sky light straight through (LeavesBlock.propagatesSkylightDown)
SKYLIGHT_DOWN = {"minecraft:tinted_particle_leaves", "minecraft:untinted_particle_leaves"}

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
# whose model is flat (rails, wire, ladders, vines, crops) already come out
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
    "minecraft:ladder",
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
    differs from their model (fences, walls, gates) answered by the vanilla
    rule.  Everything else is the state's own model geometry."""
    if kind == "minecraft:fence":
        return fence_collision(properties)
    if kind == "minecraft:wall":
        return wall_collision(properties)
    if kind == "minecraft:fence_gate":
        return gate_collision(properties)
    return state_collision_cells(models, assets, name, properties)


def state_is_full(cells, block_fallback):
    """Whether one state is a full collision cube. A block's `full` is true
    when any variant is a full cube (`type=double` slabs, for one), so a
    state's own geometry decides whenever the blockstate file gives it."""
    if cells is None:
        return block_fallback
    return all(cell for plane in cells for row in plane for cell in row)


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

    # Registry order: state id -> everything else.
    state_count = 0
    for block in blocks.values():
        for state in block.get("states", []):
            state_count = max(state_count, state["id"] + 1)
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
    for name, block in blocks.items():
        definition = block.get("definition") or {}
        kinds[name] = definition.get("type", "minecraft:block")
        is_full, boxes, _ = classify(models, assets, name, definition)
        full[name] = is_full
        outlines[name] = boxes or ([[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]] if is_full else [])

    facts = []
    behaviour_states = []
    for state_id, (name, properties) in enumerate(states):
        kind = kinds[name]
        is_full = full[name]
        # `minecraft:grass` is both GrassBlock's type and the plant family's
        # name in `NON_FULL_TYPES`: a full cube is never a plant, whatever its
        # type says.
        plant = kind in PLANT_TYPES and not is_full
        invisible = kind in INVISIBLE_TYPES and kind != "minecraft:light"
        air = kind == "minecraft:air"
        liquid = kind == "minecraft:liquid"
        leaves = kind in SKYLIGHT_DOWN
        boxes = outlines[name]
        if not invisible:
            # The block's `full` is true when any variant is a full cube (a
            # slab's double variant), so a state's facts come from its own
            # model: otherwise a bottom slab reads as a full, suffocating cube
            # and LocalPlayer's closest-space nudge pushes the player off it.
            cells, state_boxes = state_geometry(models, assets, name, properties)
            if cells is not None:
                is_full = state_is_full(cells, is_full)
                if is_full:
                    boxes = []
                elif state_boxes:
                    boxes = state_boxes
        emission = 0
        for suffix, value in EMISSION.items():
            if name == suffix or name.endswith(":" + suffix.split(":", 1)[1]):
                emission = value
                break
        facts.append(
            {
                "id": state_id,
                "emission": emission,
                "dampening": 15 if is_full else (1 if liquid else 0),
                "skylight_down": (not is_full) or leaves,
                "shape_occlusion": is_full,
                "can_occlude": is_full,
                "solid_render": is_full,
                "hardness": HARDNESS.get(name, 0.0 if plant else 0.6),
                "requires_tool": False,
                "replaceable": plant or air or liquid,
                "random_ticks": leaves or plant,
                "block_entity": kind in BLOCK_ENTITY_TYPES,
                "render_shape": "INVISIBLE" if invisible else "MODEL",
                "liquid": liquid,
                "ignited_by_lava": False,
                "push": "NORMAL",
                "offset": kind in OFFSET_TYPES and not is_full,
                "full_collision": is_full,
                "friction": FRICTION.get(name, 0.6),
                "explosion_resistance": 0.0,
                "item": name if name in item_names else "minecraft:air",
                "sound": {
                    "volume": 1.0,
                    "pitch": 1.0,
                    "break": {"id": "minecraft:block.grass.break"},
                    "step": {"id": "minecraft:block.grass.step"},
                    "place": {"id": "minecraft:block.grass.place"},
                    "hit": {"id": "minecraft:block.grass.hit"},
                    "fall": {"id": "minecraft:block.grass.fall"},
                },
                "outline": boxes,
                "outline_edges": [],
                "map_color": None,
            }
        )
        flags = 0 if (air or liquid) else 1
        behaviour_states.append([63 if is_full else 0, flags])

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
        "items": {},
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


    # JSON text, plus the heightmap motion and suffocation tags 1.21.11 does
    # not have yet (26.3's generator adds them).
    tags = {}
    tags_dir = root / "data"
    for namespace in sorted(tags_dir.glob("*/tags/block")):
        ns = namespace.parent.parent.name
        for path in sorted(namespace.glob("*.json")):
            tags[f"{ns}:{path.stem}"] = path.read_text(encoding="utf-8")
    suffix = lambda name: name.split(":", 1)[1]
    motion = sorted(
        name for name in blocks if full[name] or kinds[name] == "minecraft:liquid"
    )
    no_leaves = [name for name in motion if "leaves" not in name]
    tag_text = lambda values: json.dumps({"replace": False, "values": values})
    tags["minecraft:blocks_motion"] = tag_text(motion)
    tags["minecraft:blocks_motion_no_leaves"] = tag_text(no_leaves)
    tags["minecraft:blocks_motion_in_heightmap"] = tag_text(motion)
    tags["minecraft:blocks_motion_in_heightmap_no_leaves"] = tag_text(no_leaves)
    tags["minecraft:blocks_fluid_flow"] = tag_text(
        ["#minecraft:blocks_motion", "#minecraft:all_signs"]
    )
    tags["minecraft:causes_suffocation"] = tag_text(["#minecraft:blocks_motion"])
    tags["minecraft:suppresses_bounce"] = tag_text(
        sorted(name for name in blocks if suffix(name) == "honey_block")
    )
    tags["minecraft:uncarvable"] = tag_text(["minecraft:bedrock"])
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
                elif folder == "worldgen/configured_feature":
                    text = json.dumps(feature_definition(json.loads(text)), separators=(",", ":"))
                elif folder == "worldgen/noise":
                    # The noise decoder reads the 26.3 export's field names.
                    doc = json.loads(text)
                    doc["base_octave"] = doc.pop("firstOctave")
                    amplitudes = doc.pop("amplitudes")
                    doc["amplitude_modifiers"] = amplitudes
                    doc["octave_count"] = len(amplitudes)
                    # 1.21.11 scales by the span of nonzero octaves; 26.3's
                    # default variance normalization changes terrain amplitudes.
                    doc["normalize"] = "legacy"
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
    for name, folder in {
        "biomes": "worldgen/biome",
        "biome_tags": "tags/worldgen/biome",
        "carvers": "worldgen/configured_carver",
        "conditions": None,
        "densities": "worldgen/density_function",
        "feature_tags": "tags/worldgen/feature",
        "features": "worldgen/configured_feature",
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
    for source, target in (
        (args.reports / "biome_parameters", worldgen / "biome_parameters"),
        (root / "data/minecraft/structure", worldgen / "structure"),
    ):
        if source.is_dir():
            shutil.copytree(source, target, dirs_exist_ok=True)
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
    "minecraft:camera_distance": 1.0,
    "minecraft:oxygen_bonus": 0.0,
    "minecraft:submerged_mining_speed": 0.2,
}


if __name__ == "__main__":
    main()
