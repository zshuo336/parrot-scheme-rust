package parrot.lang.scheme;

import java.math.BigInteger;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;

/** 对照Unicode导出名边界，以及取消后的pending注册副作用。 */
public final class NativeBoundaryProbe {
    private static void require(boolean value) {
        if (!value) throw new AssertionError("Native boundary mismatch");
    }
    public static void main(String[] args) {
        String supplementary = new String(Character.toChars(0x1d400));
        String[] names = {"x".repeat(256), "x".repeat(257), "中".repeat(256),
            "中".repeat(257), supplementary.repeat(128), supplementary.repeat(129)};
        for (int i = 0; i < names.length; i++) {
            boolean accepted = true;
            try {
                new NativeLibrary("host names", List.of(BigInteger.ONE), Map.of(names[i],
                    new NativeLibrary.Function(0, 0, (values, source) -> List.of())));
            } catch (IllegalArgumentException expected) { accepted = false; }
            require(accepted == (i % 2 == 0));
        }
        System.out.println("PASS\tutf16-export-boundary");
        AtomicBoolean cancelled = new AtomicBoolean(true);
        AtomicInteger callbacks = new AtomicInteger();
        HostCallContext context = new HostCallContext("engine", "fiber", 1, 1,
            new Source.Span("native.ss", 0, 0, 1, 1), () -> 0,
            ignored -> callbacks.incrementAndGet(), cancelled);
        boolean rejected = false;
        try {
            context.pending(Duration.ofSeconds(1), callbacks::incrementAndGet,
                callbacks::incrementAndGet);
        } catch (Source.Error expected) { rejected = expected.code.equals("cancelled"); }
        require(rejected && context.token == null && callbacks.get() == 0);
        cancelled.set(false);
        PendingToken token = context.pending(Duration.ofSeconds(1), () -> {}, () -> {});
        require(context.token == token);
        token.retire(PendingToken.State.ABANDONED);
        System.out.println("PASS\tcancel-before-registration");
    }
}
