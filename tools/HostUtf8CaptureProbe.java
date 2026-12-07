import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;
import parrot.lang.scheme.CompilationInspector;
import parrot.lang.scheme.Engine;
import parrot.lang.scheme.ResourceLimits;

public final class HostUtf8CaptureProbe {
    private static void expect(Object actual, Object expected) {
        if (!actual.equals(expected)) throw new AssertionError("expected=" + expected + ", actual=" + actual);
    }
    public static void main(String[] args) {
        String[][] cases = {
            {"255", "\ufffd", "\ufffd"},
            {"237 160 128", "\ufffd", "\ufffd"},
            {"237 160", "\ufffd", ""},
            {"224 128 128", "\ufffd\ufffd\ufffd", "\ufffd\ufffd\ufffd"},
            {"226 130 65", "\ufffdA", "\ufffdA"},
            {"240 159 152 128", "\ud83d\ude00", "\ud83d\ude00"},
            {"244 144 128 128", "\ufffd\ufffd\ufffd\ufffd", "\ufffd\ufffd\ufffd\ufffd"},
            {"237 160 65", "\ufffdA", "\ufffdA"}
        };
        for (String[] row : cases) {
            StringBuilder output = new StringBuilder();
            try (Engine engine = new Engine(output::append)) {
                expect(engine.evaluate("utf8.ss", "(import (rnrs)) (put-bytevector (standard-output-port) #vu8(" + row[0] + ")) 42").value.toString(), "42");
            }
            expect(output.toString(), row[1]);
        }
        System.out.println("PASS\truntime-utf8");
        for (String[] row : cases) {
            String source = "(import (for (rnrs) run expand)) (define-syntax m (lambda (s) "
                + "(put-bytevector (standard-output-port) #vu8(" + row[0] + ")) #'42)) "
                + "(display \"must-not-run\") (m)";
            var result = CompilationInspector.inspect("inspect.ss", source, Map.of(), ResourceLimits.DEFAULT, 100000, new AtomicBoolean());
            expect(result.transformerOutput, row[2]);
        }
        System.out.println("PASS\tinspector-utf8");
    }
}
