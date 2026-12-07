import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import parrot.lang.scheme.SchemeExecutor;

/** 独立验证执行器边界与排队取消的所有者发布顺序。 */
public final class ExecutorAdmissionProbe {
    private static void require(boolean value) {
        if (!value) throw new AssertionError("Executor admission mismatch");
    }
    public static void main(String[] args) throws Exception {
        for (long[] p : new long[][] {{0,1,1}, {257,1,1}, {256,0,1},
                {256,5,1}, {1,2,1}, {1,1,0}, {1,1,1_000_001}}) {
            boolean rejected = false;
            try (SchemeExecutor executor = new SchemeExecutor(ignored -> {}, Map.of(), List.of(),
                    (int)p[0], (int)p[1], p[2])) {
                executor.close();
                executor.awaitTermination(Duration.ofSeconds(5));
            } catch (IllegalArgumentException expected) { rejected = true; }
            require(rejected);
        }
        try (SchemeExecutor executor = new SchemeExecutor(ignored -> {}, Map.of(), List.of(),
                256, 4, 1_000_000)) {
            executor.close();
            require(executor.awaitTermination(Duration.ofSeconds(5)));
        }
        System.out.println("PASS\tadmission-bounds");
        CountDownLatch entered = new CountDownLatch(1), release = new CountDownLatch(1);
        try (SchemeExecutor executor = new SchemeExecutor(ignored -> {}, Map.of(), List.of(), 2, 1, 128)) {
            SchemeExecutor.Execution active = executor.submit("active.ss", "42", fiber -> {
                entered.countDown();
                require(release.await(5, TimeUnit.SECONDS));
                return () -> {};
            });
            require(entered.await(5, TimeUnit.SECONDS));
            SchemeExecutor.Execution queued = executor.submit("queued.ss", "(");
            require(queued.cancel() && !queued.cancel() && !queued.isFinished());
            boolean timeout = false, full = false;
            try { queued.await(Duration.ZERO); } catch (TimeoutException expected) { timeout = true; }
            try { executor.submit("third.ss", "0"); } catch (RejectedExecutionException expected) { full = true; }
            require(timeout && full);
            release.countDown();
            active.await(Duration.ofSeconds(5));
            boolean cancelled = false;
            try { queued.await(Duration.ofSeconds(5)); }
            catch (ExecutionException expected) {
                cancelled = expected.getCause() instanceof java.util.concurrent.CancellationException;
            } catch (java.util.concurrent.CancellationException expected) { cancelled = true; }
            require(cancelled);
            executor.submit("after.ss", "7").await(Duration.ofSeconds(5));
            executor.close();
            require(executor.awaitTermination(Duration.ofSeconds(5)));
        } finally { release.countDown(); }
        System.out.println("PASS\towner-before-publication");
        CountDownLatch cleaning = new CountDownLatch(1), finishCleanup = new CountDownLatch(1);
        try (SchemeExecutor executor = new SchemeExecutor(ignored -> {}, Map.of(), List.of())) {
            SchemeExecutor.Execution execution = executor.submit("cleanup.ss", "42", fiber -> () -> {
                cleaning.countDown();
                require(finishCleanup.await(5, TimeUnit.SECONDS));
            });
            require(cleaning.await(5, TimeUnit.SECONDS));
            executor.close();
            require(!execution.isFinished() && execution.isCancellationRequested());
            require(!execution.cancel() && !executor.awaitTermination(Duration.ZERO));
            finishCleanup.countDown();
            require(executor.awaitTermination(Duration.ofSeconds(5)) && execution.isFinished());
        } finally { finishCleanup.countDown(); }
        System.out.println("PASS\tshutdown-cancel-window");
        AtomicReference<SchemeExecutor> owner = new AtomicReference<>();
        AtomicInteger ownerChecks = new AtomicInteger();
        try (SchemeExecutor executor = new SchemeExecutor(ignored -> {
            SchemeExecutor current = owner.get();
            for (Duration duration : new Duration[] {Duration.ZERO, Duration.ofSeconds(Long.MAX_VALUE)}) {
                try {
                    current.awaitTermination(duration);
                    throw new AssertionError("Owner termination wait accepted");
                } catch (IllegalStateException expected) {
                    // The owner check must precede duration conversion, including overflow.
                } catch (InterruptedException failure) { throw new AssertionError(failure); }
            }
            SchemeExecutor.Execution child = current.submit("child.ss", "42");
            for (Duration duration : new Duration[] {Duration.ZERO, Duration.ofSeconds(Long.MAX_VALUE)}) {
                try {
                    child.await(duration);
                    throw new AssertionError("Owner execution wait accepted");
                } catch (IllegalStateException expected) {
                } catch (InterruptedException | ExecutionException | TimeoutException failure) {
                    throw new AssertionError(failure);
                }
            }
            ownerChecks.incrementAndGet();
        }, Map.of(), List.of())) {
            owner.set(executor);
            executor.submit("owner.ss", "(display 1)").await(Duration.ofSeconds(5));
            require(ownerChecks.get() > 0);
            executor.close();
            require(executor.awaitTermination(Duration.ofSeconds(5)));
        }
        System.out.println("PASS\towner-before-duration");
    }
}
