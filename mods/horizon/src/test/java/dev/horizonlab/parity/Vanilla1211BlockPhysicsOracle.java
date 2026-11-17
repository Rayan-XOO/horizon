package dev.horizonlab.parity;

import com.google.gson.JsonObject;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.level.block.PoweredBlock;

/** Query 1.21.11's block resistance and constant powered-block signals. */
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
        Files.writeString(Path.of(args[0]), result.toString());
    }
}
