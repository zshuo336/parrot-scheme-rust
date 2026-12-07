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
use parrot_scheme_rust::Vm;
use std::time::Duration;

#[derive(Debug)]
struct Reading(i64);
impl Message for Reading {
    type Result = i64;
}

#[derive(Debug, ParrotActor)]
#[ParrotActor(engine = "thread")]
struct Sensor {
    offset: i64,
}
impl Sensor {
    async fn handle_message(
        &mut self,
        message: BoxedMessage,
        _: &mut <Self as Actor>::Context,
    ) -> ActorResult<BoxedMessage> {
        let reading = message
            .downcast_ref::<Reading>()
            .ok_or_else(|| ActorError::MessageHandlingError("expected a sensor reading".into()))?;
        Ok(Box::new(reading.0 + self.offset))
    }
}

#[tokio::test(flavor = "current_thread")]
async fn scheme_host_exchanges_values_with_a_framework_service() {
    let system = ThreadActorSystem::shared(Default::default());
    let sensor = system
        .spawn_root_typed_thread(Sensor { offset: 2 }, EmptyConfig)
        .await
        .unwrap();
    let mut vm = Vm::default();
    let initial = vm.eval("(define (adjust x) (* x 2)) (adjust 20)").unwrap();
    assert_eq!(initial.values, ["40"]);
    let value = initial.values[0].parse().unwrap();
    let calibrated = tokio::time::timeout(
        Duration::from_secs(5),
        ActorRefExt::ask(&sensor, Reading(value)),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(calibrated, 42);
    let result = vm.eval(&format!("(adjust {calibrated})")).unwrap();
    assert_eq!(result.values, ["84"]);
    tokio::time::timeout(Duration::from_secs(5), system.shutdown_internal())
        .await
        .unwrap()
        .unwrap();
}
