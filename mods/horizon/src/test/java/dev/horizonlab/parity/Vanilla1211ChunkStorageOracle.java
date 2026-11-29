package dev.horizonlab.parity;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import com.mojang.serialization.Lifecycle;

// Offline call of 1.21.11's SerializableChunkData.parse/write, using its real biome registry.
public class Vanilla1211ChunkStorageOracle {
    public static void main(String[] args) throws Exception {
        call("w", "a"); call("m", "g"); call("amv", "a"); call("amv", "c");
        Object lookup = call("pc", "a");
        Object biomeKey = Class.forName("mj").getField("aS").get(null);
        Object biomes = Class.forName("jl").getConstructor(Class.forName("amt"), Lifecycle.class).newInstance(biomeKey, Lifecycle.stable());
        Object entries = Class.forName("jf$a").getMethod("e", Class.forName("amt")).invoke(lookup, biomeKey);
        var holders = (java.util.stream.Stream<?>)Class.forName("jf").getMethod("c").invoke(entries);
        var register = Class.forName("jl").getMethod("a", Class.forName("amt"), Object.class, Class.forName("jp"));
        var keyMethod = Class.forName("jd$c").getMethod("h");
        var valueMethod = Class.forName("jd$c").getMethod("a");
        for (Object holder : holders.toList()) register.invoke(biomes, keyMethod.invoke(holder), valueMethod.invoke(holder), Class.forName("jp").getField("a").get(null));
        Class.forName("jl").getMethod("n").invoke(biomes);
        Object access = Class.forName("jr$c").getConstructor(List.class).newInstance(List.of(biomes));
        Object factory = Class.forName("eqz").getMethod("a",Class.forName("jr")).invoke(null,access);
        Object tag;
        try (var in = new DataInputStream(Files.newInputStream(Path.of(args[0])))) {
            tag = Class.forName("vm").getMethod("a",DataInput.class).invoke(null,(DataInput)in);
        }
        if (!Class.forName("uz").getMethod("b",String.class,int.class).invoke(tag,"DataVersion",0).equals(4671)) throw new AssertionError("wrong data version");
        Object height = Class.forName("dwq").getMethod("e",int.class,int.class).invoke(null,-64,384);
        Object decoded = Class.forName("esc").getMethod("a",Class.forName("dwq"),Class.forName("eqz"),Class.forName("uz")).invoke(null,height,factory,tag);
        if (decoded == null) throw new AssertionError("chunk rejected");
        Object encoded = Class.forName("esc").getMethod("a").invoke(decoded);
        try (var out = new DataOutputStream(Files.newOutputStream(Path.of(args[1])))) {
            Class.forName("vm").getMethod("a",Class.forName("uz"),DataOutput.class).invoke(null,encoded,(DataOutput)out);
        }
        System.out.println("CHUNK_OK sections=" + ((List<?>)Class.forName("esc").getMethod("p").invoke(decoded)).size());
    }
    static Object call(String cls,String method) throws Exception { return Class.forName(cls).getMethod(method).invoke(null); }
}
