package dev.horizonlab.parity;

import com.google.gson.Gson;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.feature.ConfiguredFeature;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.feature.FeaturePlaceContext;
import net.minecraft.world.level.levelgen.feature.RandomPatchFeature;
import net.minecraft.world.level.levelgen.feature.configurations.NoneFeatureConfiguration;
import net.minecraft.world.level.levelgen.feature.configurations.RandomPatchConfiguration;
import net.minecraft.world.level.levelgen.placement.PlacedFeature;
import net.minecraft.world.level.levelgen.placement.PlacementContext;
import net.minecraft.world.level.levelgen.placement.PlacementModifier;
import net.minecraft.world.level.levelgen.placement.PlacementModifierType;

/** Run with the player's remapped 1.21.11 server jar, never the pinned jar. */
public final class Vanilla1211RandomPatchOracle {
    record Result(long seed, int tries, int xz, int y, boolean reject,
                  List<List<Integer>> positions, boolean placed, long next) {}

    public static void main(String[] args) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var biome = Holder.Reference.createStandAlone(new net.minecraft.core.HolderOwner<net.minecraft.world.level.biome.Biome>() {}, net.minecraft.world.level.biome.Biomes.PLAINS);
        var generator = new net.minecraft.world.level.levelgen.NoiseBasedChunkGenerator(
            new net.minecraft.world.level.biome.FixedBiomeSource(biome),
            Holder.direct(net.minecraft.world.level.levelgen.NoiseGeneratorSettings.dummy()));
        var results = new ArrayList<Result>();
        for (long seed : new long[]{0, -1}) {
            for (boolean reject : new boolean[]{false, true}) {
                var positions = new ArrayList<List<Integer>>();
                var observer = new PlacementModifier() {
                    public Stream<BlockPos> getPositions(PlacementContext context, RandomSource random, BlockPos pos) {
                        positions.add(List.of(pos.getX(), pos.getY(), pos.getZ()));
                        // The nested feature consumes randomness between patch attempts.
                        int count = random.nextInt(7);
                        return Stream.generate(() -> pos).limit(reject ? 0 : count);
                    }
                    public PlacementModifierType<?> type() { return PlacementModifierType.COUNT; }
                };
                var leaf = new Feature<NoneFeatureConfiguration>(NoneFeatureConfiguration.CODEC) {
                    public boolean place(FeaturePlaceContext<NoneFeatureConfiguration> context) { return true; }
                };
                var placed = new PlacedFeature(Holder.direct(new ConfiguredFeature<>(leaf, NoneFeatureConfiguration.INSTANCE)), List.of(observer));
                var config = new RandomPatchConfiguration(8, 4, seed == 0 ? 3 : 0, Holder.direct(placed));
                var random = new LegacyRandomSource(seed);
                var world = (WorldGenLevel)java.lang.reflect.Proxy.newProxyInstance(
                    WorldGenLevel.class.getClassLoader(), new Class<?>[]{WorldGenLevel.class},
                    (proxy, method, values) -> {
                        if (method.getName().equals("ensureCanWrite")) return true;
                        if (method.getName().equals("getMinY")) return -64;
                        if (method.getName().equals("getHeight")) return 384;
                        throw new AssertionError(method);
                    });
                boolean result = new RandomPatchFeature(RandomPatchConfiguration.CODEC).place(
                    new FeaturePlaceContext<>(Optional.empty(), world, generator, random, new BlockPos(15, 64, -16), config));
                results.add(new Result(seed, 8, 4, config.ySpread(), reject, positions, result, random.nextLong()));
            }
        }
        System.out.println(new Gson().toJson(results));
    }
}
