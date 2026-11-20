use crate::{Cancellation, Datum, Error, ErrorKind, Limits, Number, Result, Root, Vm};
use alloc::{collections::BTreeMap, format, string::String, sync::Arc, vec::Vec};

type Body = dyn for<'a> Fn(&mut NativeContext<'a>, &[Root]) -> Result<Vec<Root>> + Send + Sync;
#[cfg(feature = "std")]
type AsyncBody =
    dyn for<'a> Fn(&mut NativeContext<'a>, &[Root]) -> Result<crate::HostOutcome> + Send + Sync;

#[derive(Clone)]
pub struct NativeFunction {
    pub(crate) minimum: usize,
    pub(crate) maximum: usize,
    body: Arc<Body>,
    #[cfg(feature = "std")]
    async_body: Option<Arc<AsyncBody>>,
}
impl NativeFunction {
    pub fn new<F>(minimum: usize, maximum: usize, body: F) -> Result<Self>
    where
        F: for<'a> Fn(&mut NativeContext<'a>, &[Root]) -> Result<Vec<Root>> + Send + Sync + 'static,
    {
        if minimum > maximum || maximum > 4096 {
            return Err(Error::new(
                ErrorKind::Range,
                "Native arity must be between 0 and 4096",
            ));
        }
        Ok(Self {
            minimum,
            maximum,
            body: Arc::new(body),
            #[cfg(feature = "std")]
            async_body: None,
        })
    }
    #[cfg(feature = "std")]
    pub fn asynchronous<F>(minimum: usize, maximum: usize, body: F) -> Result<Self>
    where
        F: for<'a> Fn(&mut NativeContext<'a>, &[Root]) -> Result<crate::HostOutcome>
            + Send
            + Sync
            + 'static,
    {
        let mut function = Self::new(minimum, maximum, |_, _| {
            Err(Error::new(
                ErrorKind::State,
                "Missing asynchronous dispatch",
            ))
        })?;
        function.async_body = Some(Arc::new(body));
        Ok(function)
    }
}

#[derive(Clone)]
pub struct NativeLibrary {
    pub(crate) name: String,
    pub(crate) version: Vec<i64>,
    pub(crate) functions: BTreeMap<String, NativeFunction>,
}
impl NativeLibrary {
    pub fn new(
        name: &str,
        version: Vec<i64>,
        functions: BTreeMap<String, NativeFunction>,
    ) -> Result<Self> {
        if name.len() > 256
            || name.split(' ').any(|part| {
                let mut chars = part.chars();
                !chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                    || !chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
            || name == "rnrs"
            || name.starts_with("rnrs ")
        {
            return Err(Error::new(
                ErrorKind::Range,
                "Invalid or reserved native library name",
            ));
        }
        if version.is_empty() || version.len() > 16 || version.iter().any(|v| *v < 0) {
            return Err(Error::new(
                ErrorKind::Range,
                "Native versions require 1 to 16 nonnegative 63-bit components",
            ));
        }
        if functions.is_empty() || functions.len() > 256 {
            return Err(Error::new(
                ErrorKind::Range,
                "Native library requires 1 to 256 functions",
            ));
        }
        for name in functions.keys() {
            if name.len() > 256
                || name.starts_with('%')
                || crate::read(name, &Limits::default())? != [Datum::symbol(name)]
            {
                return Err(Error::new(
                    ErrorKind::Range,
                    "Invalid native export identifier",
                ));
            }
        }
        Ok(Self {
            name: name.into(),
            version,
            functions,
        })
    }
}

/// 受限宿主上下文不暴露 eval 或调度入口。参数列表为不可修改快照。
pub struct NativeContext<'a> {
    pub(crate) vm: &'a mut Vm,
    #[cfg(feature = "std")]
    pending: Option<crate::PendingToken>,
    #[cfg(feature = "std")]
    asynchronous: bool,
}
impl NativeContext<'_> {
    pub fn import(&mut self, datum: &Datum) -> Result<Root> {
        self.vm.import_value(datum, true)
    }
    pub fn export(&self, root: &Root) -> Result<Datum> {
        self.vm.export_value(root)
    }
    pub fn write(&self, root: &Root) -> Result<String> {
        self.vm.write_value(root)
    }
    pub fn cancellation(&self) -> Cancellation {
        self.vm.cancellation.clone()
    }
    pub fn integer(&mut self, value: i64) -> Result<Root> {
        self.import(&Datum::Number(Number::integer(value)))
    }
    #[cfg(feature = "std")]
    pub fn pending(
        &mut self,
        timeout: core::time::Duration,
        cancel: impl FnOnce() -> Result<()> + Send + 'static,
        close: impl FnOnce() -> Result<()> + Send + 'static,
    ) -> Result<crate::PendingToken> {
        if !self.asynchronous || self.pending.is_some() {
            return Err(Error::new(
                ErrorKind::Host,
                "Only one pending registration per asynchronous invocation",
            ));
        }
        self.vm.operation_serial = self
            .vm
            .operation_serial
            .checked_add(1)
            .ok_or_else(|| Error::new(ErrorKind::Resource, "Operation identity exhausted"))?;
        let token = crate::PendingToken::new(
            timeout,
            self.vm.clock.clone(),
            self.vm.operation_serial,
            self.vm.operation_identity.clone(),
            cancel,
            close,
        )?;
        self.pending = Some(token.clone());
        Ok(token)
    }
}

#[derive(Clone)]
pub(crate) struct Registration {
    pub name: String,
    pub function: NativeFunction,
}

#[cfg(feature = "std")]
std::thread_local! { static IN_NATIVE: core::cell::Cell<bool> = const { core::cell::Cell::new(false) }; }
pub(crate) fn check_entry() -> Result<()> {
    #[cfg(feature = "std")]
    if IN_NATIVE.with(|active| active.get()) {
        return Err(Error::new(
            ErrorKind::State,
            "Native callbacks cannot recursively evaluate Scheme",
        ));
    }
    Ok(())
}
pub(crate) struct Boundary;
impl Boundary {
    pub(crate) fn enter() -> Result<Self> {
        check_entry()?;
        #[cfg(feature = "std")]
        IN_NATIVE.with(|active| active.set(true));
        Ok(Self)
    }
}
impl Drop for Boundary {
    fn drop(&mut self) {
        #[cfg(feature = "std")]
        IN_NATIVE.with(|active| active.set(false));
    }
}

pub(crate) fn invoke(
    vm: &mut Vm,
    index: usize,
    arguments: Vec<crate::heap::Value>,
) -> Result<Option<Vec<crate::heap::Value>>> {
    let registration = vm
        .native_functions
        .get(index)
        .cloned()
        .ok_or_else(|| Error::new(ErrorKind::State, "Invalid native function"))?;
    if !(registration.function.minimum..=registration.function.maximum).contains(&arguments.len()) {
        return Err(Error::new(ErrorKind::Arity, "Host argument count mismatch"));
    }
    vm.cancellation.check()?;
    let arguments = arguments
        .into_iter()
        .map(|value| vm.roots.keep(value))
        .collect::<Vec<_>>();
    let boundary = Boundary::enter()?;
    let mut context = NativeContext {
        vm,
        #[cfg(feature = "std")]
        pending: None,
        #[cfg(feature = "std")]
        asynchronous: registration.function.async_body.is_some(),
    };
    #[cfg(feature = "std")]
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(body) = &registration.function.async_body {
            body(&mut context, &arguments)
        } else {
            (registration.function.body)(&mut context, &arguments).map(crate::HostOutcome::Done)
        }
    }))
    .unwrap_or_else(|payload| Err(crate::pending::fatal_panic(payload)));
    #[cfg(not(feature = "std"))]
    let result = (registration.function.body)(&mut context, &arguments);
    #[cfg(feature = "std")]
    let registered = context.pending.take();
    drop(boundary);
    #[cfg(feature = "std")]
    let result = result.map_err(|error| {
        let interrupted = error.kind == ErrorKind::Interrupted
            || error
                .cause
                .as_ref()
                .and_then(|cause| cause.downcast_ref::<std::io::Error>())
                .is_some_and(|cause| cause.kind() == std::io::ErrorKind::Interrupted);
        if interrupted {
            crate::ThreadInterrupt::current().interrupt();
            vm.cancellation.cancel();
            Error::new(ErrorKind::Cancelled, "Native callback interrupted")
        } else {
            error
        }
    });
    #[cfg(feature = "std")]
    let result = match (result, registered) {
        (Ok(crate::HostOutcome::Pending(token)), Some(registered)) if token.same(&registered) => {
            if let Err(error) = vm.cancellation.check() {
                return Err(vm.abandon_operation(
                    registered,
                    crate::PendingState::Cancelled,
                    error,
                ));
            }
            if vm.in_expansion() {
                let error = Error::new(
                    ErrorKind::Unsupported,
                    "Asynchronous suspension during expansion is unsupported",
                );
                return Err(vm.abandon_operation(
                    registered,
                    crate::PendingState::Abandoned,
                    error,
                ));
            }
            vm.host_wait = Some(registered);
            return Ok(None);
        }
        (result, Some(registered)) => {
            let error = result
                .err()
                .unwrap_or_else(|| Error::new(ErrorKind::Host, "Abandoned pending registration"));
            return Err(vm.abandon_operation(registered, crate::PendingState::Abandoned, error));
        }
        (Ok(crate::HostOutcome::Pending(_)), None) => {
            Err(Error::new(ErrorKind::Host, "Foreign pending token"))
        }
        (Ok(crate::HostOutcome::Done(values)), None) => Ok(values),
        (Err(error), None) => Err(error),
    };
    vm.cancellation.check()?;
    let output = result.map_err(|mut error| {
        if error.kind == ErrorKind::State {
            error = Error::host(error);
        }
        if matches!(error.kind, ErrorKind::Host | ErrorKind::State) {
            error.kind = ErrorKind::Host;
            error.message = format!("Native operation failed: {}", registration.name);
        }
        error
    })?;
    if output.len() > 4096 {
        return Err(Error::new(
            ErrorKind::Host,
            format!("Invalid native result count: {}", registration.name),
        ));
    }
    output
        .iter()
        .map(|value| {
            vm.roots
                .get(value)
                .map_err(|_| Error::new(ErrorKind::Host, "Foreign native result"))
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

impl Vm {
    pub fn add_native_library(&mut self, library: NativeLibrary) -> Result<()> {
        if self.is_running() {
            return Err(Error::new(
                ErrorKind::State,
                "Cannot register native library while running",
            ));
        }
        if self.native_libraries.len() >= 256
            || self.native_functions.len() + library.functions.len() > 4096
        {
            return Err(Error::new(
                ErrorKind::Range,
                "Native registration limit exceeded",
            ));
        }
        if self
            .native_libraries
            .iter()
            .any(|item| item.name == library.name)
        {
            return Err(Error::new(ErrorKind::Range, "Duplicate native library"));
        }
        for (name, function) in &library.functions {
            self.native_functions.push(Registration {
                name: format!("{}/{name}", library.name),
                function: function.clone(),
            });
        }
        self.native_libraries.push(library);
        Ok(())
    }
}
