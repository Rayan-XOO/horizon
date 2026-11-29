package dev.horizonlab.parity;

import com.google.gson.JsonParser;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;

/** Reads original 1.21.11 noise parameters and samples the local game's NormalNoise. */
public class Vanilla1211NoiseOracle {
    public static void main(String[] args) throws Exception {
        var noiseClass = Class.forName("fke");
        var parametersClass = Class.forName("fke$a");
        var create = noiseClass.getMethod("b", Class.forName("bgr"), parametersClass);
        var sample = noiseClass.getMethod("a", double.class, double.class, double.class);
        var factor = noiseClass.getDeclaredField("c");
        factor.setAccessible(true);
        double[][] positions = {
            {0, 0, 0}, {-17.25, 64.125, 32.5}, {30e6, -64, -30e6},
            {1.25, -0.5, -3.75}, {33554432, -2048, -33554433}
        };
        try (var input = new BufferedReader(new InputStreamReader(System.in))) {
            for (String line; (line = input.readLine()) != null;) {
                int separator = line.indexOf(' ');
                long seed = Long.parseLong(line.substring(0, separator));
                var json = JsonParser.parseString(line.substring(separator + 1)).getAsJsonObject();
                var amplitudes = new ArrayList<Double>();
                for (var value : json.getAsJsonArray("amplitudes")) amplitudes.add(value.getAsDouble());
                var parameters = parametersClass.getConstructor(int.class, java.util.List.class)
                    .newInstance(json.get("firstOctave").getAsInt(), amplitudes);
                var random = Class.forName("evr").getConstructor(long.class).newInstance(seed);
                var noise = create.invoke(null, random, parameters);
                System.out.println("factor " + factor.getDouble(noise));
                for (var p : positions) {
                    System.out.println("query " + sample.invoke(noise, p[0], 0.0, p[2])
                        + " " + sample.invoke(noise, p[0], p[1], p[2]));
                }
            }
        }
    }
}
