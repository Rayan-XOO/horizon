package dev.horizonlab.parity;

import io.netty.buffer.Unpooled;
import java.io.PrintWriter;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.protocol.configuration.ClientboundSelectKnownPacks;
import net.minecraft.network.protocol.configuration.ServerboundSelectKnownPacks;

/** The known-packs codecs against raw packet bytes: the serverbound list's 64-pack limit
 *  (ByteBufCodecs.list(64)) and the clientbound list's lack of one, with cursor positions. */
public final class VanillaKnownPacksOracle {
    public static void main(String[] args) throws Exception {
        try (var input = Files.newBufferedReader(Path.of(args[0]));
             var output = new PrintWriter(Files.newBufferedWriter(Path.of(args[1])))) {
            String line;
            while ((line = input.readLine()) != null) {
                int split = line.indexOf(' ');
                String direction = line.substring(0, split);
                var buffer = new FriendlyByteBuf(Unpooled.wrappedBuffer(HexFormat.of().parseHex(line.substring(split + 1))));
                try {
                    int count = switch (direction) {
                        case "sb" -> ServerboundSelectKnownPacks.STREAM_CODEC.decode(buffer).knownPacks().size();
                        case "cb" -> ClientboundSelectKnownPacks.STREAM_CODEC.decode(buffer).knownPacks().size();
                        default -> throw new AssertionError(direction);
                    };
                    output.println("OK " + buffer.readerIndex() + " " + count);
                } catch (RuntimeException error) {
                    output.println("ERR " + buffer.readerIndex());
                } finally {
                    buffer.release();
                }
            }
        }
    }
}
