import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;
import parrot.lang.scheme.Engine;
import parrot.lang.scheme.ResourceLimits;
import parrot.lang.scheme.Source;
import parrot.lang.scheme.Value;

/** 提高逻辑预算以抵达固有行长边界，不改变生产默认配额。 */
public final class PortReadLimitProbe {
    private static String hex(String text) {
        StringBuilder result = new StringBuilder();
        for (byte value : text.getBytes(StandardCharsets.UTF_8)) {
            result.append(Character.forDigit((value & 255) >>> 4, 16));
            result.append(Character.forDigit(value & 15, 16));
        }
        return result.toString();
    }
    public static void main(String[] args) throws Exception {
        String source = Files.readString(Path.of(args[0]));
        StringBuilder output = new StringBuilder();
        ResourceLimits limits = new ResourceLimits(64L << 30, 16L << 20, 32L << 20, 20_000_000_000L);
        try (Engine engine = new Engine(output::append, Map.of(), List.of(), limits)) {
            Engine.Result result = engine.evaluate("port-limit.ss", source, 2_000_000_000L, new AtomicBoolean());
            System.out.println("O\t" + hex(output.toString()));
            for (Value value : result.values)
                if (!Engine.isUnspecified(value)) System.out.println("V\t" + hex(Engine.write(value)));
            System.out.println("S\tnone");
        } catch (Source.Error error) {
            System.out.println("O\t" + hex(output.toString()));
            System.out.println("E\t" + error.code);
        }
    }
}
