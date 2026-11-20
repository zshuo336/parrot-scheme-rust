import parrot.lang.scheme.Engine;
import parrot.lang.scheme.Source;
import parrot.lang.scheme.Value;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/** 只读使用冻结的 JVM JAR，探针构建产物全部留在 Rust 项目内。 */
public final class JavaProbe {
    private static String hex(String value) {
        StringBuilder result = new StringBuilder();
        for (byte b : value.getBytes(StandardCharsets.UTF_8)) {
            result.append(Character.forDigit((b & 255) >>> 4, 16));
            result.append(Character.forDigit(b & 15, 16));
        }
        return result.toString();
    }
    public static void main(String[] args) throws Exception {
        String source = Files.readString(Path.of(args[0]));
        StringBuilder output = new StringBuilder();
        try (Engine engine = new Engine(output::append)) {
            Engine.Result result = engine.evaluate("differential.ss", source);
            System.out.println("O\t" + hex(output.toString()));
            if (result.exitStatus == null)
                for (Value value : result.values)
                    if (!Engine.isUnspecified(value)) System.out.println("V\t" + hex(Engine.write(value)));
            System.out.println("S\t" + (result.exitStatus == null ? "none" : result.exitStatus));
        } catch (Source.Error error) {
            System.out.println("O\t" + hex(output.toString()));
            System.out.println("E\t" + error.code);
        }
    }
}
