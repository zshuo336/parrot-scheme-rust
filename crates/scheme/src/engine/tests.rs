use super::*;
use crate::{FileHandle, FileOptions, FileResult, HostOutcome, NativeFunction, Root};
use alloc::{boxed::Box, collections::BTreeMap, vec};
use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

struct Files(Arc<AtomicUsize>);
struct Handle(Arc<AtomicUsize>);
impl Drop for Handle {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}
impl FileHandle for Handle {
    fn read(&mut self, _: &mut [u8]) -> FileResult<usize> {
        Ok(0)
    }
    fn write(&mut self, bytes: &[u8]) -> FileResult<usize> {
        Ok(bytes.len())
    }
    fn position(&mut self) -> FileResult<u64> {
        Ok(0)
    }
    fn seek(&mut self, _: u64) -> FileResult<()> {
        Ok(())
    }
}
impl FileSystem for Files {
    fn open(&self, _: &str, _: FileOptions) -> FileResult<Box<dyn FileHandle>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Handle(self.0.clone())))
    }
    fn exists(&self, _: &str) -> FileResult<bool> {
        Ok(false)
    }
    fn delete(&self, _: &str) -> FileResult<()> {
        Ok(())
    }
}
#[test]
fn engine_close_and_fatal_cleanup_retire_owned_files_and_operations() {
    for fatal in [false, true] {
        let live = Arc::<AtomicUsize>::default();
        let cancels = Arc::<AtomicUsize>::default();
        let closes = Arc::<AtomicUsize>::default();
        let captured: Arc<Mutex<Option<Root>>> = Arc::default();
        let pending: Arc<Mutex<Option<PendingToken>>> = Arc::default();
        let payload = Arc::new(String::from("fatal cleanup"));
        let (c, d, port, operation, original) = (
            cancels.clone(),
            closes.clone(),
            captured.clone(),
            pending.clone(),
            payload.clone(),
        );
        let function = NativeFunction::asynchronous(1, 1, move |context, arguments| {
            *port.lock().unwrap() = Some(arguments[0].clone());
            let (c, d, original) = (c.clone(), d.clone(), original.clone());
            let token = context.pending(
                Duration::from_secs(5),
                move || {
                    c.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
                move || {
                    d.fetch_add(1, Ordering::SeqCst);
                    if fatal {
                        std::panic::panic_any(original);
                    }
                    Ok(())
                },
            )?;
            *operation.lock().unwrap() = Some(token.clone());
            Ok(HostOutcome::Pending(token))
        })
        .unwrap();
        let library = NativeLibrary::new(
            "parrot async",
            vec![1],
            BTreeMap::from([("wait-value".into(), function)]),
        )
        .unwrap();
        let mut engine = Engine::new(EngineConfig {
            filesystem: Some(Arc::new(Files(live.clone()))),
            native_libraries: vec![library],
            ..Default::default()
        });
        let fiber = engine.start("(import (rnrs) (parrot async)) (define p (open-file-output-port \"owned.bin\")) (put-u8 p 7) (guard (e (else 'caught)) (wait-value p))").unwrap();
        while fiber.run_slice(128).unwrap() != FiberState::Waiting {}
        assert_eq!(live.load(Ordering::SeqCst), 1);
        let token = pending.lock().unwrap().clone().unwrap();
        if fatal {
            assert!(token.succeed(vec![crate::Datum::Boolean(true)]).unwrap());
            let failure = fiber.run_slice(10000).unwrap_err();
            assert_eq!(failure.kind, ErrorKind::Fatal);
            assert_eq!(fiber.state(), FiberState::Failed);
            assert!(Arc::ptr_eq(
                failure.cause.as_ref().unwrap(),
                fiber.result().unwrap_err().cause.as_ref().unwrap()
            ));
            assert_eq!(fiber.cleanup_failures().len(), 1);
            failure
                .cause
                .as_ref()
                .unwrap()
                .downcast_ref::<crate::FatalPanic>()
                .unwrap()
                .with_payload::<Arc<String>, _>(|found| {
                    assert!(Arc::ptr_eq(found.unwrap(), &payload))
                });
            assert_eq!(cancels.load(Ordering::SeqCst), 0);
        } else {
            engine.close().unwrap();
            engine.close().unwrap();
            assert_eq!(fiber.state(), FiberState::Cancelled);
            assert_eq!(cancels.load(Ordering::SeqCst), 1);
            assert_eq!(engine.start("42").err().unwrap().kind, ErrorKind::State);
        }
        assert_eq!(closes.load(Ordering::SeqCst), 1);
        assert_eq!(live.load(Ordering::SeqCst), 0);
        let mut state = fiber.execution.borrow_mut();
        state.vm.cancellation = Cancellation::default();
        let root = captured.lock().unwrap().clone().unwrap();
        let procedure = state.vm.standard_procedure("put-u8").unwrap();
        let procedure = state.vm.roots.keep(procedure);
        let byte = state
            .vm
            .import_value(&crate::Datum::Number(crate::Number::integer(8)), false)
            .unwrap();
        let error = state.vm.call_value(&procedure, &[root, byte]).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Io);
    }
}
