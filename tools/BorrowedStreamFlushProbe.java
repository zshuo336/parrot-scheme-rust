import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import parrot.lang.scheme.Engine;
import parrot.lang.scheme.HostIO;
import parrot.lang.scheme.Source;

/** 在冻结JVM上独立复现借用流的写入、刷新和关闭顺序。 */
public final class BorrowedStreamFlushProbe {
    private final List<String> events = new ArrayList<>();
    private int failures;
    private OutputStream sink(String name) {
        return new OutputStream() {
            public void write(int octet) { events.add("write:" + name + ":[" + (octet & 255) + "]"); }
            public void flush() throws IOException {
                events.add("flush:" + name);
                if (failures > 0) { failures--; throw new IOException("flush failed"); }
            }
        };
    }
    private Engine engine() {
        return new Engine(new HostIO(new ByteArrayInputStream(new byte[0]), sink("Output"), sink("Error")), Map.of());
    }
    private static void expect(Object actual, Object expected) {
        if (!actual.equals(expected)) throw new AssertionError("expected=" + expected + ", actual=" + actual);
    }
    public static void main(String[] args) {
        BorrowedStreamFlushProbe a = new BorrowedStreamFlushProbe();
        expect(a.engine().evaluate("flush.ss", "(import (rnrs)) (display \"中\") (put-u8 (standard-error-port) 66) 42").value.toString(), "42");
        expect(a.events, List.of("write:Output:[228]", "flush:Output", "write:Output:[184]", "flush:Output", "write:Output:[173]", "flush:Output", "write:Error:[66]", "flush:Error", "flush:Output", "flush:Error"));
        System.out.println("PASS\twrite-order");
        BorrowedStreamFlushProbe b = new BorrowedStreamFlushProbe(); b.failures = 1;
        expect(b.engine().evaluate("flush.ss", "(import (rnrs)) (define p (current-output-port)) (guard (c ((i/o-write-error? c) (eq? (i/o-error-port c) p))) (display \"ab\" p))").value.toString(), "#t");
        expect(b.events, List.of("write:Output:[97]", "flush:Output", "flush:Output", "flush:Error"));
        System.out.println("PASS\tcatchable-write-flush");
        BorrowedStreamFlushProbe c = new BorrowedStreamFlushProbe(); c.failures = 1;
        expect(c.engine().evaluate("flush.ss", "(import (rnrs)) (define p (standard-output-port)) (define failed (guard (c ((i/o-write-error? c) (eq? (i/o-error-port c) p))) (close-port p))) (close-port p) (list failed (guard (c ((assertion-violation? c) #t)) (put-u8 p 65)))").value.toString(), "(#t #t)");
        expect(c.events, List.of("flush:Output", "flush:Output", "flush:Error"));
        System.out.println("PASS\tclosed-after-failed-flush");
        BorrowedStreamFlushProbe d = new BorrowedStreamFlushProbe();
        expect(d.engine().evaluate("expansion-flush.ss", "(import (for (rnrs) run expand)) "
            + "(define-syntax m (lambda (s) #'42)) (list (m) (m))").value.toString(), "(42 42)");
        expect(d.events, List.of("flush:Output", "flush:Error", "flush:Output", "flush:Error"));
        System.out.println("PASS\texpansion-session-flush");
        StringBuilder captured = new StringBuilder();
        try (Engine engine = new Engine(captured::append)) {
            expect(engine.evaluate("utf8-expansion.ss", "(import (for (rnrs) run expand)) "
                + "(define-syntax m (lambda (s) (syntax-case s () ((_ n) "
                + "(begin (put-u8 (standard-output-port) (syntax->datum #'n)) #'0))))) "
                + "(m 228) (m 184) (m 173) 42").value.toString(), "42");
            expect(captured.toString(), "\u4e2d");
        }
        System.out.println("PASS\texpansion-split-utf8");
        StringBuilder trailing = new StringBuilder();
        try (Engine engine = new Engine(trailing::append)) {
            expect(engine.evaluate("utf8-finalize.ss", "(import (for (rnrs) run expand)) "
                + "(define-syntax m (lambda (s) (put-u8 (standard-output-port) 228) #'0)) "
                + "(m) (display \"runtime;\") 42").value.toString(), "42");
            expect(trailing.toString(), "runtime;\ufffd");
            for (String tail : List.of("(display \"runtime;\") (car 1)", "(if)")) {
                trailing.setLength(0);
                try {
                    engine.evaluate("utf8-finalize-failure.ss", "(import (for (rnrs) run expand)) "
                        + "(define-syntax m (lambda (s) (put-u8 (standard-output-port) 228) #'0)) (m) " + tail);
                    throw new AssertionError("Expected failure");
                } catch (Source.Error failure) {
                    expect(failure.code, tail.equals("(if)") ? "compile" : "type");
                }
                expect(trailing.toString(), tail.equals("(if)") ? "\ufffd" : "runtime;\ufffd");
                expect(engine.evaluate("reuse.ss", "42").value.toString(), "42");
            }
        }
        System.out.println("PASS\texpansion-final-utf8");
    }
}
