package parrot.lang.scheme;

import java.math.BigInteger;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicReference;

/** 仅核对公开观测合同；身份文本和虚拟机指令形态不跨实现比较。 */
public final class DebuggerBoundaryProbe {
    private static void require(boolean condition) {
        if (!condition) throw new AssertionError("Debugger boundary mismatch");
    }
    private static void advance(Engine.Interaction session) {
        for(int i=0;i<10000&&!session.isTerminal()&&!session.debugger().paused();i++)session.pump(128);
        require(session.isTerminal()||session.debugger().paused());
    }
    public static void main(String[] args) {
        try(Engine engine=new Engine(); Engine other=new Engine();
                Engine.Interaction first=engine.interaction(); Engine.Interaction second=engine.interaction();
                Engine.Interaction third=other.interaction()) {
            Debugger.Snapshot initial=first.snapshot();
            require(!initial.engine.isEmpty()&&!initial.fiber.isEmpty());
            require(initial.engine.equals(second.snapshot().engine)&&!initial.fiber.equals(second.snapshot().fiber));
            require(!initial.engine.equals(third.snapshot().engine));
            require(initial.state.equals("SUCCEEDED")&&initial.units==1&&initial.operations==0&&initial.cleanupFailures==0);
            first.start("state.ss","(define (f x) (+ x 1)) 42");
            require(first.snapshot().state.equals("READY")&&first.snapshot().units==2);
            advance(first); require(first.snapshot().state.equals("SUCCEEDED"));
            require(first.snapshot().engine.equals(initial.engine)&&first.snapshot().fiber.equals(initial.fiber));
            first.evaluate("next.ss","43"); require(first.snapshot().units==3);
        }
        System.out.println("PASS\tidentity-state-units");
        String library="(library (counter) (export next) (import (rnrs)) (define (next) 42))";
        try(Engine engine=new Engine(text->{},Map.of("counter.sls",library)); Engine.Interaction session=engine.interaction()) {
            session.evaluate("one.ss","(import (counter)) (next)"); require(session.snapshot().units==3);
            session.evaluate("two.ss","(import (counter)) (next)"); require(session.snapshot().units==4);
            session.evaluate("eval.ss","(import (rnrs eval)) (eval '(+ 1 2) (environment '(rnrs)))");
            require(session.snapshot().units==6);
        }
        System.out.println("PASS\tdependency-units");
        AtomicReference<PendingToken> pending=new AtomicReference<>();
        NativeLibrary nativeLibrary=new NativeLibrary("debug host",List.of(BigInteger.ONE),Map.of(
            "done",NativeLibrary.Function.asynchronous(0,0,(context,values)->HostOutcome.done(List.of(new Value.Int(42)))),
            "wait",NativeLibrary.Function.asynchronous(0,0,(context,values)-> {
                PendingToken token=context.pending(Duration.ofSeconds(10),()->{},()->{throw new IllegalStateException("cleanup");});
                pending.set(token); return HostOutcome.pending(token);
            })));
        try(Engine engine=new Engine(text->{},Map.of(),List.of(nativeLibrary)); Engine.Interaction session=engine.interaction()) {
            session.evaluate("done.ss","(import (debug host)) (done)"); require(session.snapshot().operations==1);
            session.start("wait.ss","(wait)");
            for(int i=0;i<100&&session.state()!=Engine.FiberState.WAITING;i++)session.pump(128);
            Debugger.Snapshot waiting=session.snapshot();
            require(waiting.state.equals("WAITING")&&waiting.operations==2&&waiting.cleanupFailures==0);
            require(waiting.pending.startsWith("remaining-nanos="));
            require(pending.get().succeed(List.of(new Value.Int(9)))); advance(session);
            require(session.snapshot().cleanupFailures==1&&session.snapshot().event.operation.equals("ERROR"));
            try { session.start("reuse.ss","42"); throw new AssertionError("Unsafe reuse"); }
            catch(IllegalStateException expected) {}
        }
        System.out.println("PASS\toperation-cleanup");
        try(Engine engine=new Engine(); Engine.Interaction session=engine.interaction()) {
            session.evaluate("initial.ss","(define x 42)");
            try { session.inspect("x",1); throw new AssertionError("Invalid frame accepted"); }
            catch(IllegalArgumentException expected) {}
            for(String name:List.of("missing","x","+")) {
                try { session.disassemble(name); throw new AssertionError("Nonclosure accepted"); }
                catch(IllegalArgumentException expected) {}
            }
            require(session.evaluate("reuse.ss","x").value.toString().equals("42"));
        }
        System.out.println("PASS\tquery-rejection");
        try(Engine engine=new Engine(); Engine.Interaction session=engine.interaction()) {
            try {session.evaluate("deep.ss","(let loop ((n 135)) (if (= n 0) (car 1) (+ 1 (loop (- n 1)))))");}
            catch(Source.Error expected) {}
            Debugger.Snapshot deep=session.snapshot(); require(deep.frames.size()==128&&deep.truncated);
            require(deep.event.operation.equals("ERROR"));
            require(deep.frames.get(0).source.text().orElseThrow().equals("(car 1)"));
            StringBuilder source=new StringBuilder("((lambda (");
            for(int i=0;i<130;i++)source.append("x").append(i).append(' ');
            source.append(") (car 1))");
            for(int i=0;i<130;i++)source.append(' ').append(i);
            source.append(')');
            try { session.evaluate("locals.ss",source.toString()); } catch(Source.Error expected) {
                require(expected.code.equals("type")&&expected.span.name.equals("locals.ss"));
            }
            Debugger.Snapshot locals=session.snapshot(); require(locals.truncated);
            if(!locals.frames.get(0).environments.stream().anyMatch(scope->scope.size()==128))
                throw new AssertionError("locals failure="+locals.failure+" source="+locals.event.source+" environments="+
                    locals.frames.get(0).environments.stream().map(Map::size).collect(java.util.stream.Collectors.toList()));
            require(locals.frames.stream().flatMap(frame->frame.environments.stream()).allMatch(scope->scope.size()<=128));
        }
        System.out.println("PASS\tsnapshot-bounds");
        try(Engine engine=new Engine(); Engine.Interaction session=engine.interaction()) {
            for(String form:List.of("let","let*","letrec","letrec*")) {
                StringBuilder bindings=new StringBuilder();
                for(int i=0;i<128;i++)bindings.append("(x").append(i).append(" ").append(i).append(")");
                // let* expands into nested lambdas and may hit the separate compilation-depth limit.
                if(!form.equals("let*"))
                    require(session.evaluate("allowed.ss","("+form+" ("+bindings+") x127)").value.toString().equals("127"));
                else require(session.evaluate("allowed.ss","(let* ((x 1) (y (+ x 1))) y)").value.toString().equals("2"));
                bindings.append("(extra 128)");
                try { session.evaluate("rejected.ss","("+form+" ("+bindings+") extra)"); throw new AssertionError("Binding count accepted"); }
                catch(Source.Error expected) { require(expected.code.equals("restriction")); }
                require(session.evaluate("reuse.ss","42").value.toString().equals("42"));
            }
        }
        System.out.println("PASS\tbinding-count-boundary");
    }
}
