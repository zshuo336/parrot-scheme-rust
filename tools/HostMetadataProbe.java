import com.google.gson.Gson;
import java.math.BigInteger;
import java.time.Duration;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import parrot.lang.scheme.Value;
import parrot.lang.scheme.platform.HostFunctionSpec;
import parrot.lang.scheme.platform.HostMetadata;
import parrot.lang.scheme.platform.HostRegistry;

/** 从冻结的 JVM 注册表生成跨语言对照文档。 */
public class HostMetadataProbe {
    public static void main(String[] args) {
        Map<String, HostRegistry.Entry> functions = new HashMap<>();
        List<String> names = List.of("pure", "device", "ui", "write", "read", "store", "network", "\uFF21", "\uD801\uDC00");
        List<HostFunctionSpec.Kind> kinds = List.of(HostFunctionSpec.Kind.ANY, HostFunctionSpec.Kind.BOOLEAN,
            HostFunctionSpec.Kind.EXACT_INTEGER, HostFunctionSpec.Kind.STRING, HostFunctionSpec.Kind.SYMBOL,
            HostFunctionSpec.Kind.BYTEVECTOR, HostFunctionSpec.Kind.VECTOR, HostFunctionSpec.Kind.PROCEDURE);
        for (HostFunctionSpec.Effect effect : HostFunctionSpec.Effect.values()) {
            int i = effect.ordinal();
            var schema = new HostFunctionSpec.Schema(kinds.get(i % kinds.size()), i * 3);
            var reference = new HostFunctionSpec.Schema(new Value.HostType<>("node", Object.class));
            var spec = new HostFunctionSpec("probe.read", effect,
                i == 0 ? HostFunctionSpec.ThreadPolicy.OWNER : HostFunctionSpec.ThreadPolicy.OWNER_NON_MAIN,
                i % 2, List.of(schema), List.of(reference), i + 1, Duration.ofNanos(i * 1000000000L + 1));
            functions.put(names.get(i), new HostRegistry.Entry(spec, (call, values) -> {
                throw new AssertionError("Metadata query invoked the host");
            }));
        }
        try (HostRegistry registry = new HostRegistry("parrot probe", List.of(BigInteger.ZERO, BigInteger.valueOf(Long.MAX_VALUE)),
                functions, () -> false)) {
            System.out.println(new Gson().toJson(HostMetadata.document(registry)));
        }
    }
}
