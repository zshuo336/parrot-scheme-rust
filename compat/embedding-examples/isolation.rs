use parrot_scheme_rust::{
    Engine, EngineConfig, ErrorKind, ExecutionIdentity, FiberState, HostIo, HostIoResult,
    HostStream, NativeFunction, NativeLibrary,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

const WORKERS: usize = 8;
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Output {
    stdout: Mutex<Vec<u8>>,
    stderr: Mutex<Vec<u8>>,
}

impl HostIo for Output {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }

    fn write(&self, stream: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        let target = match stream {
            HostStream::Output => &self.stdout,
            HostStream::Error => &self.stderr,
        };
        target.lock().unwrap().extend_from_slice(bytes);
        Ok(())
    }

    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
}

fn same_thread() {
    let mut left = Engine::default();
    let mut right = Engine::default();
    let a = left.interaction().unwrap();
    let b = right.interaction().unwrap();
    a.evaluate("a.ss", "(define state (vector 4))").unwrap();
    b.evaluate("b.ss", "(define state (vector 7))").unwrap();
    a.evaluate("a.ss", "(vector-set! state 0 41)").unwrap();
    assert_eq!(
        b.evaluate("b.ss", "(vector-ref state 0)").unwrap().values,
        ["7"]
    );

    let fiber = left
        .start_named("forever.ss", "(let loop () (loop))")
        .unwrap();
    assert_eq!(fiber.run_slice(64).unwrap(), FiberState::Ready);
    let token = fiber.cancellation();
    thread::spawn(move || token.cancel()).join().unwrap();
    assert_eq!(fiber.run_slice(64).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(fiber.state(), FiberState::Cancelled);
    assert_eq!(fiber.result().unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(
        a.evaluate("a.ss", "(vector-ref state 0)").unwrap().values,
        ["41"]
    );
    a.close().unwrap();
    left.close().unwrap();
    assert_eq!(
        b.evaluate("b.ss", "(* 6 (vector-ref state 0))")
            .unwrap()
            .values,
        ["42"]
    );
    right.close().unwrap();
}

fn worker(
    id: usize,
    directory: PathBuf,
    arrived: mpsc::Sender<usize>,
    resume: mpsc::Receiver<()>,
) -> ExecutionIdentity {
    let owner = thread::current().id();
    let resume = Mutex::new(resume);
    let callback = NativeFunction::new(0, 0, move |cx, _| {
        assert_eq!(thread::current().id(), owner);
        arrived.send(id).unwrap();
        resume.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
        Ok(vec![cx.integer(id as i64)?])
    })
    .unwrap();
    let library = NativeLibrary::new(
        "business",
        vec![1],
        BTreeMap::from([("my-id".into(), callback)]),
    )
    .unwrap();
    let settings =
        format!("(library (settings) (export config) (import (rnrs base)) (define config {id}))");
    let output = Arc::new(Output::default());
    let config = EngineConfig {
        named_library_sources: vec![("settings.sls".into(), settings)],
        native_libraries: vec![library],
        host_io: Some(output.clone()),
        ..Default::default()
    }
    .with_working_directory(&directory)
    .unwrap();
    let mut engine = Engine::new(config);
    let program = format!(
        r#"(import (rnrs) (settings) (business))
        (define shape (make-record-type-descriptor 'r #f 'shared-uid #f #f
                        '#((immutable field{id}))))
        (define name (my-id))
        (display (+ name config))
        (call-with-output-file "result.txt" (lambda (out) (display name out)))
        (list (record-type-field-names shape) name config)"#
    );
    let fiber = engine.start_named("tenant.ss", &program).unwrap();
    let identity = fiber.execution_identity().unwrap();
    assert!(engine.owns_execution(&identity));
    loop {
        match fiber.run_slice(256).unwrap() {
            FiberState::Ready => continue,
            FiberState::Succeeded => break,
            state => panic!("worker {id}: {state:?}, {:?}", fiber.result()),
        }
    }
    assert_eq!(
        fiber.result().unwrap().values,
        [format!("(#(field{id}) {id} {id})")]
    );
    assert_eq!(
        *output.stdout.lock().unwrap(),
        (2 * id).to_string().as_bytes()
    );
    assert!(output.stderr.lock().unwrap().is_empty());
    assert_eq!(
        std::fs::read_to_string(directory.join("result.txt")).unwrap(),
        id.to_string()
    );
    engine.close().unwrap();
    identity
}

fn parallel(root: &Path) {
    let (arrived, arrivals) = mpsc::channel();
    let mut workers = Vec::new();
    let mut releases = Vec::new();
    for id in 0..WORKERS {
        let directory = root.join(format!("engine-{id}"));
        std::fs::create_dir(&directory).unwrap();
        let (send, receive) = mpsc::channel();
        releases.push(send);
        let notify = arrived.clone();
        workers.push(thread::spawn(move || {
            worker(id, directory, notify, receive)
        }));
    }
    drop(arrived);
    let mut ids = Vec::new();
    for _ in 0..WORKERS {
        ids.push(arrivals.recv_timeout(TIMEOUT).unwrap());
    }
    ids.sort_unstable();
    assert_eq!(ids, (0..WORKERS).collect::<Vec<_>>());
    for release in releases {
        release.send(()).unwrap();
    }
    let engines: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    for (index, id) in engines.iter().enumerate() {
        assert!(engines[..index].iter().all(|other| !id.same_engine(other)));
    }
}

fn main() {
    let root = std::env::args_os().nth(1).expect("需要临时目录");
    same_thread();
    parallel(Path::new(&root));
    println!("同线程双实例、跨线程取消、错误线程拒绝及继续求值通过");
    println!("8 个工作线程分别通过同名库、同名记录 UID、相对文件、独立输出和宿主回调检查");
}
