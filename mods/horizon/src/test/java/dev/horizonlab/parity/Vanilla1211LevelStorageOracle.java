package dev.horizonlab.parity;

import java.io.DataInputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import com.mojang.serialization.Codec;
import com.mojang.serialization.Dynamic;
import com.mojang.serialization.DynamicOps;
import com.mojang.serialization.Lifecycle;
import com.mojang.serialization.MapCodec;

/** Checks the real 1.21.11 level codecs without opening a server socket or upgrading files. */
public class Vanilla1211LevelStorageOracle {
    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        Class.forName("w").getMethod("a").invoke(null);
        Class.forName("m").getMethod("g").invoke(null);
        Class.forName("amv").getMethod("a").invoke(null);
        Class.forName("amv").getMethod("c").invoke(null);
        Object tag;
        try (var in = new DataInputStream(Files.newInputStream(Path.of(args[0])))) {
            tag = Class.forName("vm").getMethod("a", java.io.DataInput.class).invoke(null, in);
        }
        DynamicOps<Object> ops = (DynamicOps<Object>) Class.forName("vn").getField("a").get(null);
        Dynamic<Object> data = new Dynamic<>(ops, tag).get("Data").get().getOrThrow();
        if (data.get("DataVersion").asInt(0) != 4671) throw new AssertionError("wrong DataVersion");
        if (!data.get("Version").get("Name").asString("").equals("1.21.11")) {
            throw new AssertionError("wrong version name");
        }
        Object config = ((Codec) Class.forName("dxm").getField("c").get(null))
            .parse(data).getOrThrow();
        Object flags = Class.forName("dxm").getMethod("b").invoke(config);
        Codec rules = (Codec) Class.forName("eua").getMethod("a", Class.forName("dgz"))
            .invoke(null, flags);
        rules.parse(data.get("game_rules").orElseEmptyMap()).getOrThrow();
        Object dragon = ((Codec) Class.forName("esk$a").getField("a").get(null))
            .parse(data.get("DragonFight").get().getOrThrow()).getOrThrow();
        Object spawn = ((Codec) Class.forName("fne$a").getField("c").get(null))
            .parse(data.get("spawn").get().getOrThrow()).getOrThrow();
        Object options = ((MapCodec) Class.forName("evo").getField("a").get(null)).codec()
            .parse(data.get("WorldGenSettings").get().getOrThrow()).getOrThrow();
        Object settings = Class.forName("dws").getMethod("a", Dynamic.class, Class.forName("dxm"))
            .invoke(null, data, config);
        Object level = Class.forName("fnm").getMethod("a", Dynamic.class, Class.forName("dws"),
            Class.forName("fnm$a"), Class.forName("evo"), Lifecycle.class)
            .invoke(null, data, settings, Class.forName("fnm$a").getField("a").get(null),
                options, Lifecycle.stable());
        if (!spawn.equals(Class.forName("fnm").getMethod("a").invoke(level))) {
            throw new AssertionError("spawn changed");
        }
        if (!dragon.equals(Class.forName("fnm").getMethod("B").invoke(level))) {
            throw new AssertionError("dragon fight changed");
        }
        for (String[] field : new String[][] {{"Time", "b"}, {"DayTime", "c"},
                {"clearWeatherTime", "e"}, {"rainTime", "i"}, {"thunderTime", "g"}}) {
            long expected = data.get(field[0]).asLong(0);
            long actual = ((Number) Class.forName("fnm").getMethod(field[1]).invoke(level)).longValue();
            if (expected != actual) throw new AssertionError(field[0] + " changed: " + actual);
        }
        long seed = ((Number) Class.forName("evo").getMethod("c").invoke(options)).longValue();
        if (seed != data.get("WorldGenSettings").get("seed").asLong(0)) {
            throw new AssertionError("seed changed");
        }
        System.out.println("LEVEL_OK seed=" + seed + " rules, dragon fight, clocks and weather accepted");
    }
}
