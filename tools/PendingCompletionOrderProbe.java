package parrot.lang.scheme;

import java.util.Collections;
import java.util.List;
import java.util.concurrent.atomic.AtomicLong;

/** 独立核验终结后先拒绝迟到结果，活动操作仍校验结果数量。 */
public final class PendingCompletionOrderProbe {
    private static void require(boolean value) {
        if (!value) throw new AssertionError("Pending completion ordering mismatch");
    }
    public static void main(String[] args) {
        AtomicLong clock = new AtomicLong();
        Source.Span source = new Source.Span("pending.ss", 0, 0, 1, 1);
        for (PendingToken.State terminal : List.of(PendingToken.State.SUCCEEDED,
                PendingToken.State.FAILED, PendingToken.State.TIMED_OUT,
                PendingToken.State.CANCELLED, PendingToken.State.ABANDONED)) {
            clock.set(0);
            PendingToken token = new PendingToken("engine", "fiber", 1, 1, 100, source,
                Thread.currentThread(), clock::get, ignored -> {}, () -> {}, () -> {});
            switch (terminal) {
                case SUCCEEDED: require(token.succeed(List.of())); break;
                case FAILED: require(token.fail(new Source.Error("host", "failed", source))); break;
                case TIMED_OUT: clock.set(100); break;
                default: token.retire(terminal);
            }
            require(!token.succeed(Collections.nCopies(4097, Value.TRUE)));
            require(token.rejectedCompletions() == 1 && token.state() == terminal);
        }
        PendingToken active = new PendingToken("engine", "fiber", 1, 1, 100, source,
            Thread.currentThread(), clock::get, ignored -> {}, () -> {}, () -> {});
        boolean rejected = false;
        try { active.succeed(Collections.nCopies(4097, Value.TRUE)); }
        catch (IllegalArgumentException expected) { rejected = true; }
        require(rejected && active.state() == PendingToken.State.PENDING);
        require(active.succeed(List.of()));
        System.out.println("PASS\tlate-before-shape");
        System.out.println("PASS\tactive-shape-recoverable");
    }
}
