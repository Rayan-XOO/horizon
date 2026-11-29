package dev.horizonlab.parity;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.StandingAndWallBlockItem;
import net.minecraft.world.RandomizableContainer;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.Mirror;
import net.minecraft.world.level.block.PoweredBlock;
import net.minecraft.world.level.block.Rotation;

/** Query 1.21.11's block resistance, constant powered-block signals and block items. */
public final class Vanilla1211BlockPhysicsOracle {
    public static void main(String[] args) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var blocks = new JsonObject();
        for (var block : BuiltInRegistries.BLOCK) {
            var entry = new JsonObject();
            entry.addProperty("explosion_resistance", block.getExplosionResistance());
            if (block instanceof PoweredBlock) {
                var state = block.defaultBlockState();
                entry.addProperty("signal_source", state.isSignalSource());
                int weak = 0, strong = 0;
                for (var direction : Direction.values()) {
                    weak |= state.getSignal(null, BlockPos.ZERO, direction) << (4 * direction.ordinal());
                    strong |= state.getDirectSignal(null, BlockPos.ZERO, direction) << (4 * direction.ordinal());
                }
                entry.addProperty("weak", weak);
                entry.addProperty("strong", strong);
            }
            blocks.add(BuiltInRegistries.BLOCK.getKey(block).toString(), entry);
        }
        var result = new JsonObject();
        result.addProperty("version", "1.21.11");
        result.addProperty("data_version", 4671);
        result.add("blocks", blocks);
        result.add("items", blockItems());
        Files.writeString(Path.of(args[0]), result.toString());
        if (args.length > 1) {
            Files.writeString(Path.of(args[1]), structureBlocks().toString());
        }
    }

    private static JsonObject structureBlocks() {
        var rotate = new JsonArray();
        var mirror = new JsonArray();
        var fullBlocks = new JsonArray();
        var lootContainers = new JsonArray();
        var entityTypes = new JsonObject();
        var rotations = new Rotation[]{Rotation.CLOCKWISE_90, Rotation.CLOCKWISE_180, Rotation.COUNTERCLOCKWISE_90};
        var mirrors = new Mirror[]{Mirror.LEFT_RIGHT, Mirror.FRONT_BACK};
        for (var state : Block.BLOCK_STATE_REGISTRY) {
            var rotated = new JsonArray();
            for (var rotation : rotations) {
                rotated.add(Block.getId(state.rotate(rotation)));
            }
            rotate.add(rotated);
            var mirrored = new JsonArray();
            for (var direction : mirrors) {
                mirrored.add(Block.getId(state.mirror(direction)));
            }
            mirror.add(mirrored);
            fullBlocks.add(!state.getBlock().hasDynamicShape()
                    && state.isCollisionShapeFullBlock(EmptyBlockGetter.INSTANCE, BlockPos.ZERO));
            if (state.hasBlockEntity() && state.getBlock() instanceof EntityBlock block) {
                var entity = block.newBlockEntity(BlockPos.ZERO, state);
                if (entity == null) {
                    continue;
                }
                int id = Block.getId(state);
                if (entity instanceof RandomizableContainer) {
                    lootContainers.add(id);
                }
                String type = BuiltInRegistries.BLOCK_ENTITY_TYPE.getKey(entity.getType()).toString();
                if (!entityTypes.has(type)) {
                    entityTypes.add(type, new JsonArray());
                }
                entityTypes.getAsJsonArray(type).add(id);
            }
        }
        var result = new JsonObject();
        result.addProperty("states", Block.BLOCK_STATE_REGISTRY.size());
        result.add("rotate", rotate);
        result.add("mirror", mirror);
        result.add("full_block", fullBlocks);
        result.add("loot_containers", lootContainers);
        result.add("block_entities", entityTypes);
        return result;
    }

    private static JsonObject blockItems() throws ReflectiveOperationException {
        var wall = StandingAndWallBlockItem.class.getDeclaredField("wallBlock");
        var attachment = StandingAndWallBlockItem.class.getDeclaredField("attachmentDirection");
        wall.setAccessible(true);
        attachment.setAccessible(true);
        var items = new JsonObject();
        for (var item : BuiltInRegistries.ITEM) {
            if (!(item instanceof BlockItem blockItem)) {
                continue;
            }
            var classes = new JsonArray();
            for (Class<?> type = item.getClass(); BlockItem.class.isAssignableFrom(type);
                    type = type.getSuperclass()) {
                if (!type.getSimpleName().isEmpty()) {
                    classes.add(type.getSimpleName());
                }
            }
            var fields = new JsonObject();
            fields.addProperty("block", BuiltInRegistries.BLOCK.getKey(blockItem.getBlock()).toString());
            if (item instanceof StandingAndWallBlockItem) {
                fields.addProperty("wallBlock", BuiltInRegistries.BLOCK.getKey((Block) wall.get(item)).toString());
                fields.addProperty("attachmentDirection", ((Direction) attachment.get(item)).name());
            }
            var entry = new JsonObject();
            entry.add("class", classes);
            entry.add("fields", fields);
            items.add(BuiltInRegistries.ITEM.getKey(item).toString(), entry);
        }
        return items;
    }
}
