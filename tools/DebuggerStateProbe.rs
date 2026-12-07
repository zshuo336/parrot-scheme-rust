use parrot_scheme_rust::{DebugMode, DebugTrace, Engine};

fn main() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.with_debugger(|debugger| debugger.pause()).unwrap();
    session.start("entry.ss", "42").unwrap();
    println!("entry-pause-retained\t{}", session.paused().unwrap());
    session.pump(1).unwrap();
    println!("entry-pump-still-paused\t{}", session.paused().unwrap());
    session.resume(DebugMode::Continue).unwrap();
    while !session.state().unwrap().is_terminal() {
        session.pump(128).unwrap();
    }
    println!("entry-result\t{}", session.result().unwrap().values[0]);
    drop(session);
    let session = engine.interaction().unwrap();
    session.start("trace.ss", "(+ 40 2)").unwrap();
    session
        .with_debugger(|debugger| {
            debugger.trace(DebugTrace::Instructions);
            debugger.break_at("trace.ss", 1).unwrap();
        })
        .unwrap();
    session.pump(1).unwrap();
    println!("trace-first-pause\t{}", session.paused().unwrap());
    println!(
        "trace-first-count\t{}",
        session.with_debugger(|d| d.history().len()).unwrap()
    );
    session.with_debugger(|d| d.clear_history()).unwrap();
    session.resume(DebugMode::Continue).unwrap();
    session.pump(1).unwrap();
    println!(
        "trace-cleared-same-event\t{}",
        session.with_debugger(|d| d.history().len()).unwrap()
    );
    session
        .with_debugger(|debugger| {
            debugger.clear_breakpoints();
            debugger.trace(DebugTrace::Off);
        })
        .unwrap();
    while !session.state().unwrap().is_terminal() {
        session.pump(128).unwrap();
    }
    println!("trace-result\t{}", session.result().unwrap().values[0]);
    drop(session);
    let session = engine.interaction().unwrap();
    session.with_debugger(|debugger| debugger.pause()).unwrap();
    session.start("cancel.ss", "42").unwrap();
    session.cancel().unwrap();
    let error = session.pump(1).unwrap_err();
    println!("cancel-failure-code\t{}", error.kind.code());
    println!("cancel-paused\t{}", session.paused().unwrap());
    println!(
        "cancel-failure-snapshot\t{}",
        session
            .with_debugger(|d| d.failure_snapshot().is_some())
            .unwrap()
    );
    session.start("recovered.ss", "42").unwrap();
    println!("cancel-next-paused\t{}", session.paused().unwrap());
    if session.paused().unwrap() {
        println!("cancel-result\tblocked");
    } else {
        while !session.state().unwrap().is_terminal() {
            session.pump(128).unwrap();
        }
        println!("cancel-result\t{}", session.result().unwrap().values[0]);
    }
}
