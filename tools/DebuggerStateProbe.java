import parrot.lang.scheme.Debugger;
import parrot.lang.scheme.Engine;
import parrot.lang.scheme.Source;

public final class DebuggerStateProbe {
    public static void main(String[] args) {
        try (Engine engine = new Engine(); Engine.Interaction session = engine.interaction()) {
            session.debugger().pause();
            session.start("entry.ss", "42");
            System.out.println("entry-pause-retained\t" + session.debugger().paused());
            session.pump(1);
            System.out.println("entry-pump-still-paused\t" + session.debugger().paused());
            session.debugger().resume(Debugger.Mode.CONTINUE, session.snapshot().event);
            while (!session.isTerminal()) session.pump(128);
            System.out.println("entry-result\t" + session.result().value);
        }
        try (Engine engine = new Engine(); Engine.Interaction session = engine.interaction()) {
            session.start("trace.ss", "(+ 40 2)");
            session.debugger().trace(Debugger.Trace.INSTRUCTIONS);
            session.debugger().breakAt("trace.ss", 1);
            session.pump(1);
            System.out.println("trace-first-pause\t" + session.debugger().paused());
            System.out.println("trace-first-count\t" + session.debugger().history().size());
            session.debugger().clearHistory();
            session.debugger().resume(Debugger.Mode.CONTINUE, session.snapshot().event);
            session.pump(1);
            System.out.println("trace-cleared-same-event\t" + session.debugger().history().size());
            session.debugger().clearBreakpoints();
            session.debugger().trace(Debugger.Trace.OFF);
            while (!session.isTerminal()) session.pump(128);
            System.out.println("trace-result\t" + session.result().value);
        }
        try (Engine engine = new Engine(); Engine.Interaction session = engine.interaction()) {
            session.debugger().pause();
            session.start("cancel.ss", "42");
            session.cancel();
            session.pump(1);
            String code = "completed";
            try {
                session.result();
            } catch (Source.Error error) {
                code = error.code;
            }
            System.out.println("cancel-failure-code\t" + code);
            System.out.println("cancel-paused\t" + session.debugger().paused());
            System.out.println("cancel-failure-snapshot\t" + (session.debugger().failureSnapshot() != null));
            session.start("recovered.ss", "42");
            System.out.println("cancel-next-paused\t" + session.debugger().paused());
            if (session.debugger().paused()) {
                System.out.println("cancel-result\tblocked");
            } else {
                while (!session.isTerminal()) session.pump(128);
                System.out.println("cancel-result\t" + session.result().value);
            }
        }
    }
}
