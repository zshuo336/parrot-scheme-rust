use parrot::thread as __parrot_engine;
use parrot::thread::ThreadActorSystem;
use parrot_api::{
    Message,
    actor::{Actor, EmptyConfig},
    address::ActorRefExt,
    errors::ActorError,
    types::{ActorResult, BoxedMessage},
};
use parrot_api_derive::ParrotActor;
use parrot_scheme_rust::{
    Clock, Datum, ErrorKind, HostOutcome, NativeFunction, NativeLibrary, Number, PendingState,
    PendingToken, RunState, Vm,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Debug)]
struct Complete(PendingToken, i64);
impl Message for Complete {
    type Result = bool;
}

#[derive(Debug, ParrotActor)]
#[ParrotActor(engine = "thread")]
struct CompletionService {}
impl CompletionService {
    async fn handle_message(
        &mut self,
        msg: BoxedMessage,
        _: &mut <Self as Actor>::Context,
    ) -> ActorResult<BoxedMessage> {
        let completion = msg
            .downcast_ref::<Complete>()
            .ok_or_else(|| ActorError::MessageHandlingError("expected completion".into()))?;
        let accepted = completion
            .0
            .succeed(vec![Datum::Number(Number::integer(completion.1))])
            .map_err(|err| ActorError::MessageHandlingError(err.to_string()))?;
        Ok(Box::new(accepted))
    }
}

#[derive(Default)]
struct ManualClock(AtomicU64);
impl Clock for ManualClock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

fn drive(vm: &mut Vm) -> parrot_scheme_rust::Result<RunState> {
    for _ in 0..256 {
        match vm.run_slice(128)? {
            RunState::Yielded => {}
            state => return Ok(state),
        }
    }
    panic!("program exceeded test slice budget");
}

#[tokio::test(flavor = "current_thread")]
async fn framework_delivers_async_results_to_the_host_owned_vm() {
    let clock = Arc::new(ManualClock::default());
    let closed = Arc::new(AtomicUsize::new(0));
    let cleanup = closed.clone();
    let (send, receive) = mpsc::channel();
    let read = NativeFunction::asynchronous(0, 0, move |ctx, _| {
        let counter = cleanup.clone();
        let resource = Arc::new(());
        let observer = Arc::downgrade(&resource);
        let token = ctx.pending(
            Duration::from_nanos(100),
            || Ok(()),
            move || {
                drop(resource);
                counter.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        send.send((token.clone(), observer)).unwrap();
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let mut vm = Vm::default();
    vm.set_clock(clock.clone()).unwrap();
    vm.add_native_library(
        NativeLibrary::new(
            "parrot sensor",
            vec![1],
            BTreeMap::from([("reading".into(), read)]),
        )
        .unwrap(),
    )
    .unwrap();
    let system = ThreadActorSystem::shared(Default::default());
    let service = system
        .spawn_root_typed_thread(CompletionService {}, EmptyConfig)
        .await
        .unwrap();
    let deliver = |token: PendingToken, value: i64| {
        let service = service.clone();
        async move {
            tokio::time::timeout(
                Duration::from_secs(5),
                ActorRefExt::ask(&service, Complete(token, value)),
            )
            .await
            .unwrap()
            .unwrap()
        }
    };
    let begin = |vm: &mut Vm| {
        vm.start("(import (rnrs) (parrot sensor)) (+ 1 (reading))")
            .unwrap();
        assert!(matches!(drive(vm).unwrap(), RunState::Waiting { .. }));
        receive.try_recv().unwrap()
    };
    let (expired, expired_resource) = begin(&mut vm);
    assert!(expired_resource.upgrade().is_some());
    clock.0.store(100, Ordering::SeqCst);
    assert_eq!(drive(&mut vm).unwrap_err().kind, ErrorKind::HostTimeout);
    assert_eq!(expired.state(), PendingState::TimedOut);
    assert_eq!(closed.load(Ordering::SeqCst), 1);
    assert!(expired_resource.upgrade().is_none());
    let (cancelled, cancelled_resource) = begin(&mut vm);
    assert!(cancelled_resource.upgrade().is_some());
    vm.cancel();
    assert_eq!(drive(&mut vm).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(cancelled.state(), PendingState::Cancelled);
    assert_eq!(closed.load(Ordering::SeqCst), 2);
    assert!(cancelled_resource.upgrade().is_none());
    let (current, current_resource) = begin(&mut vm);
    assert!(current_resource.upgrade().is_some());
    assert!(!deliver(cancelled, -2).await);
    assert!(!deliver(expired, -1).await);
    assert!(matches!(drive(&mut vm).unwrap(), RunState::Waiting { .. }));
    assert!(deliver(current.clone(), 41).await);
    assert!(!deliver(current, 0).await);
    let RunState::Complete(result) = drive(&mut vm).unwrap() else {
        panic!("completion did not resume Scheme")
    };
    assert_eq!(result.values, ["42"]);
    assert_eq!(closed.load(Ordering::SeqCst), 3);
    assert!(current_resource.upgrade().is_none());
    let (last, last_resource) = begin(&mut vm);
    assert!(last_resource.upgrade().is_some());
    vm.close_interaction().unwrap();
    assert!(!deliver(last, 43).await);
    assert_eq!(closed.load(Ordering::SeqCst), 4);
    assert!(last_resource.upgrade().is_none());
    tokio::time::timeout(Duration::from_secs(5), system.shutdown_internal())
        .await
        .unwrap()
        .unwrap();
}
