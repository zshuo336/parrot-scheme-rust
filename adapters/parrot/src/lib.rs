//! 固定Parrot快照的Thread Actor适配；语言核心不依赖此crate。
use parrot::thread as __parrot_engine;
use parrot_api::{
    actor::Actor,
    errors::ActorError,
    types::{ActorResult, BoxedMessage},
};
use parrot_api_derive::ParrotActor;
use parrot_scheme_rust::{CallTrace, Datum, Error, ErrorKind, RunState, SourceSpan, Vm};
use std::sync::Mutex;

#[derive(Clone, Debug)]
pub enum Command {
    Execute {
        generation: u64,
        name: String,
        source: String,
    },
    Resume {
        generation: u64,
    },
    Cancel {
        generation: u64,
    },
    Stop {
        generation: u64,
    },
}
impl parrot_api::Message for Command {
    type Result = Reply;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Idle,
    Ready,
    Waiting,
    Succeeded,
    Cancelled,
    Failed,
    Busy,
    Stale,
    Stopped,
}

#[derive(Clone, Debug)]
pub struct Failure {
    pub kind: ErrorKind,
    pub message: String,
    pub offset: Option<usize>,
    pub span: Option<SourceSpan>,
    pub incomplete: bool,
    pub raised: Option<Datum>,
    pub call_trace: CallTrace,
    pub has_host_cause: bool,
    pub suppressed: Vec<Failure>,
}
impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let call_trace = error.call_trace().clone();
        Self {
            kind: error.kind,
            message: error.message,
            offset: error.offset,
            span: error.span.map(|span| *span),
            incomplete: error.incomplete,
            raised: error.raised.map(|datum| *datum),
            call_trace,
            has_host_cause: error.cause.is_some(),
            suppressed: error.suppressed.into_iter().map(Self::from).collect(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub generation: u64,
    pub status: Status,
    pub values: Vec<String>,
    pub output: String,
    pub error_output: String,
    pub error: Option<Failure>,
}
impl Reply {
    fn state(generation: u64, status: Status) -> Self {
        Self {
            generation,
            status,
            values: Vec::new(),
            output: String::new(),
            error_output: String::new(),
            error: None,
        }
    }
    fn failure(generation: u64, error: Error) -> Self {
        let status = if error.kind == ErrorKind::Cancelled && error.suppressed.is_empty() {
            Status::Cancelled
        } else {
            Status::Failed
        };
        Self {
            error: Some(error.into()),
            ..Self::state(generation, status)
        }
    }
}

/// VM独占于Actor。消息只携带不可变源码、generation和结果文本，不暴露堆句柄。
#[derive(Debug, ParrotActor)]
#[ParrotActor(engine = "thread")]
pub struct SchemeActor {
    state: Mutex<Machine>,
}
struct Machine {
    vm: Option<Vm>,
    generation: u64,
    slice: u64,
    last: Reply,
}
impl core::fmt::Debug for Machine {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SchemeActor")
            .field("generation", &self.generation)
            .field("slice", &self.slice)
            .field("status", &self.last.status)
            .finish()
    }
}
impl SchemeActor {
    /// 宿主可先在Vm注入库、异步能力和资源上限，再转移给Actor。
    pub fn from_vm(vm: Vm, slice: u64) -> parrot_scheme_rust::Result<Self> {
        if vm.is_running() || slice == 0 || slice > 1_000_000 {
            return Err(Error::new(
                ErrorKind::Range,
                "Actor requires an idle VM and bounded slice",
            ));
        }
        Ok(Self {
            state: Mutex::new(Machine {
                vm: Some(vm),
                generation: 0,
                slice,
                last: Reply::state(0, Status::Idle),
            }),
        })
    }
    async fn handle_message(
        &mut self,
        message: BoxedMessage,
        _ctx: &mut <Self as Actor>::Context,
    ) -> ActorResult<BoxedMessage> {
        if let Some(command) = message.downcast_ref::<Command>() {
            let state = self
                .state
                .get_mut()
                .unwrap_or_else(|poison| poison.into_inner());
            Ok(Box::new(state.execute(command.clone())))
        } else {
            Err(ActorError::MessageHandlingError(
                "Expected Scheme command".into(),
            ))
        }
    }
}
impl Machine {
    fn advance(&mut self) -> Reply {
        let vm = self.vm.as_mut().expect("active actor VM");
        self.last = match vm.run_slice(self.slice) {
            Ok(RunState::Yielded) => Reply::state(self.generation, Status::Ready),
            Ok(RunState::Waiting { .. }) => Reply::state(self.generation, Status::Waiting),
            Ok(RunState::Complete(result)) => Reply {
                generation: self.generation,
                status: Status::Succeeded,
                values: result.values,
                output: result.output,
                error_output: result.error_output,
                error: None,
            },
            Err(error) => Reply::failure(self.generation, error),
        };
        self.last.clone()
    }
    fn execute(&mut self, command: Command) -> Reply {
        match command {
            Command::Execute {
                generation,
                name,
                source,
            } => {
                if self.vm.is_none() {
                    return Reply::state(self.generation, Status::Stopped);
                }
                if generation <= self.generation {
                    return Reply::state(self.generation, Status::Stale);
                }
                if self.vm.as_ref().unwrap().is_running() {
                    return Reply::state(self.generation, Status::Busy);
                }
                self.generation = generation;
                let vm = self.vm.as_mut().unwrap();
                if let Err(error) = vm
                    .set_command_line(vec![name.clone()])
                    .and_then(|()| vm.start_named(&name, &source))
                {
                    self.last = Reply::failure(generation, error);
                    return self.last.clone();
                }
                self.advance()
            }
            Command::Resume { generation }
            | Command::Cancel { generation }
            | Command::Stop { generation } => {
                if generation != self.generation {
                    return Reply::state(self.generation, Status::Stale);
                }
                if self.vm.is_none() {
                    return self.last.clone();
                }
                match command {
                    Command::Resume { .. } => {
                        if self.vm.as_ref().unwrap().is_running() {
                            self.advance()
                        } else {
                            self.last.clone()
                        }
                    }
                    Command::Cancel { .. } => {
                        if self.vm.as_ref().unwrap().is_running() {
                            self.vm.as_mut().unwrap().cancel();
                            self.advance()
                        } else {
                            self.last.clone()
                        }
                    }
                    Command::Stop { .. } => {
                        let mut vm = self.vm.take().unwrap();
                        self.last = match vm.close_interaction() {
                            Ok(()) => Reply::state(self.generation, Status::Stopped),
                            Err(error) => Reply::failure(self.generation, error),
                        };
                        self.last.clone()
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
}
