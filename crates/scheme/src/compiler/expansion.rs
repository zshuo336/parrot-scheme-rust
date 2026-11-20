use super::*;
use crate::{
    heap::{Object, Value},
    syntax::{Context, Wrapped},
    vm::Vm,
};

#[derive(Default)]
pub(crate) struct Expansion {
    pub locations: Vec<crate::LocatedDatum>,
    vm: Option<Box<Vm>>,
    pub epoch: usize,
    pub used: u64,
    pub output: String,
    pub error_output: String,
    pub filesystem: Option<alloc::sync::Arc<dyn crate::files::FileSystem>>,
    pub cancellation: crate::Cancellation,
    pub native_functions: Vec<crate::native::Registration>,
    pub host_io: Option<alloc::sync::Arc<dyn crate::HostIo>>,
}
impl Expansion {
    pub fn close_files(&mut self) {
        if let Some(vm) = &mut self.vm {
            vm.expansion_retired = true;
            vm.files.close();
            vm.expansion.close_files();
        }
    }
}
#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use crate::{FileHandle, FileOptions, FileResult, FileSystem};
    use alloc::sync::Arc;
    use core::sync::atomic::{AtomicUsize, Ordering};

    struct Files(Arc<AtomicUsize>, &'static [u8]);
    struct Handle(Arc<AtomicUsize>, usize, &'static [u8]);
    impl Drop for Handle {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    impl FileHandle for Handle {
        fn read(&mut self, buffer: &mut [u8]) -> FileResult<usize> {
            let remaining = &self.2[self.1..];
            let count = remaining.len().min(buffer.len());
            buffer[..count].copy_from_slice(&remaining[..count]);
            self.1 += count;
            Ok(count)
        }
        fn write(&mut self, bytes: &[u8]) -> FileResult<usize> {
            Ok(bytes.len())
        }
        fn position(&mut self) -> FileResult<u64> {
            Ok(self.1 as u64)
        }
        fn seek(&mut self, position: u64) -> FileResult<()> {
            self.1 = (position as usize).min(self.2.len());
            Ok(())
        }
    }
    impl FileSystem for Files {
        fn open(&self, _: &str, _: FileOptions) -> FileResult<Box<dyn FileHandle>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(Handle(self.0.clone(), 0, self.1)))
        }
        fn exists(&self, _: &str) -> FileResult<bool> {
            Ok(true)
        }
        fn delete(&self, _: &str) -> FileResult<()> {
            Ok(())
        }
    }
    fn owner(source: &str, bytes: &'static [u8]) -> (Expansion, Arc<Files>, Value) {
        let fs = Arc::new(Files(Arc::default(), bytes));
        let mut vm = Vm::default();
        vm.set_filesystem(Some(fs.clone())).unwrap();
        let mut expansion = Expansion::default();
        let program = compile_libraries(
            &crate::read(source, &Limits::default()).unwrap(),
            &Limits::default(),
            &[],
            &mut expansion,
            &[],
        )
        .unwrap();
        let function = vm.retain_program(program).unwrap();
        let closure = vm
            .heap
            .alloc(Object::Closure {
                function,
                env: vm.global.clone(),
            })
            .unwrap();
        let values = vm.call_expansion(closure, vec![], 100000).unwrap();
        let result = values[0].clone();
        (
            Expansion {
                vm: Some(Box::new(vm)),
                ..Default::default()
            },
            fs,
            result,
        )
    }
    fn octet(vm: &mut Vm, port: Value) -> Result<i64> {
        let procedure = vm.standard_procedure("get-u8")?;
        if !vm.expansion_retired {
            let values = vm.call_expansion(procedure, vec![port], 100000)?;
            return Ok(vm.number(&values[0])?.as_integer()?.try_into().unwrap());
        }
        let procedure = vm.roots.keep(procedure);
        let port = vm.roots.keep(port);
        let result = vm.call_value(&procedure, &[port])?;
        Ok(result.values[0].parse().unwrap())
    }
    #[test]
    fn expansion_port_identity_persists_and_owner_close_retires_handle() {
        let (mut expansion, files, procedure) = owner(
            "(let ((p (open-file-input-port \"input\"))) (lambda (input) p))",
            b"abc",
        );
        let vm = expansion.vm.as_mut().unwrap();
        let _procedure_root = vm.roots.keep(procedure.clone());
        let port = vm
            .call_expansion(procedure.clone(), vec![Value::Boolean(false)], 100000)
            .unwrap()[0]
            .clone();
        assert_eq!(octet(vm, port.clone()).unwrap(), 97);
        assert_eq!(
            port,
            vm.call_expansion(procedure.clone(), vec![Value::Boolean(false)], 100000)
                .unwrap()[0]
        );
        assert_eq!(files.0.load(Ordering::SeqCst), 1);
        expansion.close_files();
        assert_eq!(files.0.load(Ordering::SeqCst), 0);
        assert_eq!(
            octet(expansion.vm.as_mut().unwrap(), port)
                .unwrap_err()
                .kind,
            ErrorKind::Io
        );
        assert_eq!(
            expansion
                .vm
                .as_mut()
                .unwrap()
                .call_expansion(procedure, vec![Value::Boolean(false)], 100000)
                .unwrap_err()
                .kind,
            ErrorKind::State
        );
        expansion.close_files();
        assert_eq!(files.0.load(Ordering::SeqCst), 0);
    }
    #[test]
    fn compiled_owner_closes_registered_expansion_resources() {
        let (mut expansion, files, port) = owner("(open-file-input-port \"input\")", b"data");
        assert_eq!(
            octet(expansion.vm.as_mut().unwrap(), port.clone()).unwrap(),
            100
        );
        expansion.close_files();
        assert_eq!(files.0.load(Ordering::SeqCst), 0);
        assert_eq!(
            octet(expansion.vm.as_mut().unwrap(), port)
                .unwrap_err()
                .kind,
            ErrorKind::Io
        );
        expansion.close_files();
    }
    fn monitored(
        bytes: &'static [u8],
    ) -> (Vm, Arc<Files>, Arc<std::sync::Mutex<Option<crate::Root>>>) {
        let captured = Arc::new(std::sync::Mutex::new(None));
        let observed = captured.clone();
        let function = crate::NativeFunction::new(1, 1, move |context, arguments| {
            *observed.lock().unwrap() = Some(arguments[0].clone());
            context
                .import(&crate::Datum::Boolean(true))
                .map(|value| vec![value])
        })
        .unwrap();
        let library = crate::NativeLibrary::new(
            "parrot capture",
            vec![1],
            BTreeMap::from([("remember".into(), function)]),
        )
        .unwrap();
        let files = Arc::new(Files(Arc::default(), bytes));
        let mut vm = Vm::default();
        vm.set_filesystem(Some(files.clone())).unwrap();
        vm.add_native_library(library).unwrap();
        (vm, files, captured)
    }
    fn captured_port_is_retired(vm: &mut Vm, root: &crate::Root) {
        let expansion = vm.expansion.vm.as_mut().unwrap();
        let port = expansion.roots.get(root).unwrap();
        assert!(matches!(
            expansion.heap.get(&port).unwrap(),
            Object::Port(_)
        ));
        expansion.cancellation = crate::Cancellation::default();
        assert_eq!(octet(expansion, port).unwrap_err().kind, ErrorKind::Io);
    }
    #[test]
    fn cancelled_transformer_retires_captured_port_before_start_returns() {
        struct Cancel(crate::Cancellation);
        impl crate::HostIo for Cancel {
            fn read(&self, _: &mut [u8]) -> crate::HostIoResult<usize> {
                Ok(0)
            }
            fn write(&self, _: crate::HostStream, _: &[u8]) -> crate::HostIoResult<()> {
                self.0.cancel();
                Ok(())
            }
            fn flush(&self, _: crate::HostStream) -> crate::HostIoResult<()> {
                Ok(())
            }
        }
        let (mut vm, files, captured) = monitored(b"data");
        let token = crate::Cancellation::default();
        vm.set_cancellation(token.clone()).unwrap();
        vm.set_host_io(Some(Arc::new(Cancel(token)))).unwrap();
        let source = "(import (rnrs) (parrot capture)) (define-syntax m (let ((p (open-file-input-port \"input\"))) (remember p) (display \"cancel\") (let loop () (loop)))) (m)";
        assert_eq!(
            vm.start_named("port.ss", source).unwrap_err().kind,
            ErrorKind::Cancelled
        );
        assert_eq!(files.0.load(Ordering::SeqCst), 0);
        let port = captured.lock().unwrap().clone().unwrap();
        captured_port_is_retired(&mut vm, &port);
    }
    #[test]
    fn helper_ports_are_closed_on_success_and_compilation_failure() {
        let helper = "(library (helper) (export read-next) (import (rnrs) (parrot capture)) (define p (open-file-input-port \"input\")) (define (read-next) (get-u8 p)) (remember p)) ";
        let source = format!(
            "{helper}(import (rnrs) (for (helper) expand)) (define-syntax a (lambda (stx) (datum->syntax #'a (read-next)))) (define-syntax b (lambda (stx) (datum->syntax #'b (read-next)))) "
        );
        for fails in [false, true] {
            let (mut vm, files, captured) = monitored(b"AB");
            let tail = if fails {
                "(define-syntax bad (begin (a) 1)) 0"
            } else {
                "(list (a) (b))"
            };
            let result = vm.eval_named(
                if fails { "bad.ss" } else { "ports.ss" },
                &format!("{source}{tail}"),
            );
            if fails {
                assert!(result.is_err());
            } else {
                assert_eq!(result.unwrap().values, ["(65 66)"]);
            }
            assert_eq!(files.0.load(Ordering::SeqCst), 0);
            let port = captured.lock().unwrap().clone().unwrap();
            captured_port_is_retired(&mut vm, &port);
        }
    }
}
impl Compiler<'_> {
    fn with_expansion_vm<T>(
        &mut self,
        slot: Option<&str>,
        call: impl FnOnce(&mut Self, &mut Vm) -> Result<T>,
    ) -> Result<T> {
        if let Some(vm) = self.executor.take() {
            if slot.is_none_or(|slot| vm.lookup(&vm.global, slot).is_ok()) {
                let result = call(self, vm);
                self.executor = Some(vm);
                return result;
            }
            self.executor = Some(vm);
        }
        {
            let mut vm = match self.expansion.vm.take() {
                Some(vm) if !vm.expansion_retired => vm,
                _ => {
                    let mut vm = Vm::new(self.limits.clone())?;
                    vm.set_filesystem(self.expansion.filesystem.clone())?;
                    Box::new(vm)
                }
            };
            vm.cancellation = self.expansion.cancellation.clone();
            vm.native_functions = self.expansion.native_functions.clone();
            vm.host_io = self.expansion.host_io.clone();
            fn owner<'a>(vm: &'a mut Vm, slot: &str) -> Option<&'a mut Vm> {
                if vm.lookup(&vm.global, slot).is_ok() {
                    return Some(vm);
                }
                vm.expansion
                    .vm
                    .as_deref_mut()
                    .and_then(|vm| owner(vm, slot))
            }
            let result = if let Some(slot) = slot {
                match owner(&mut vm, slot) {
                    Some(vm) => call(self, vm),
                    None => Err(Error::new(
                        ErrorKind::State,
                        "Procedural transformer owner is unavailable",
                    )),
                }
            } else {
                call(self, &mut vm)
            };
            self.expansion.vm = Some(vm);
            result
        }
    }
    fn phase_call(
        &mut self,
        vm: &mut Vm,
        procedure: Value,
        args: Vec<Value>,
    ) -> Result<Vec<Value>> {
        vm.realm = self.realm.clone();
        vm.realm.macros = self.macros.clone();
        vm.expansion.epoch = vm.expansion.epoch.max(self.expansion.epoch);
        let remaining = self.limits.instructions.saturating_sub(self.expansion.used);
        let result = vm.call_expansion(procedure, args, remaining);
        self.expansion.used = self.expansion.used.saturating_add(vm.last_expansion_cost);
        self.realm = vm.realm.clone();
        self.macros = vm.realm.macros.clone();
        self.expansion.epoch = self.expansion.epoch.max(vm.expansion.epoch);
        if !self.reentrant {
            self.expansion.output.push_str(vm.captured_output());
            self.expansion.error_output.push_str(&vm.error_output);
        }
        if self
            .expansion
            .output
            .len()
            .saturating_add(self.expansion.error_output.len())
            > self.limits.output_bytes
        {
            return Err(Error::new(
                ErrorKind::Resource,
                "Expansion output limit exceeded",
            ));
        }
        result
    }
    pub(super) fn procedural_transformer(
        &mut self,
        source: &Datum,
    ) -> Result<syntax_rules::Transformer> {
        let function = self.functions.len();
        self.functions.push(Function::default());
        self.transformer_depth += 1;
        let compiled = self.expr(function, source, true, 0);
        self.transformer_depth -= 1;
        compiled?;
        self.emit(function, Op::Return)?;
        self.with_expansion_vm(None, |c, vm| {
            let base = vm.install_compiler_code(&c.functions)?;
            vm.install_library_initializers(&c.initializers, base)?;
            let closure = vm.heap.alloc(Object::Closure {
                function: base + function,
                env: vm.global.clone(),
            })?;
            let values = c.phase_call(vm, closure, Vec::new())?;
            if values.len() != 1 {
                return Err(Error::new(
                    ErrorKind::Syntax,
                    "Transformer initializer must return one value",
                ));
            }
            if let Ok(Object::SyntaxPlan(plan)) = vm.heap.get(&values[0]) {
                if let crate::syntax::Plan::Derived(transformer) = &**plan {
                    return Ok((**transformer).clone());
                }
            }
            let (mut procedure, mut variable) = (values[0].clone(), false);
            if let Ok(Object::VariableTransformer(p)) = vm.heap.get(&procedure) {
                procedure = p.clone();
                variable = true;
            }
            crate::primitives::check_procedure(vm, &procedure).map_err(|_| {
                Error::new(
                    ErrorKind::Syntax,
                    "Transformer initializer must return a procedure",
                )
            })?;
            vm.syntax_temporary = vm
                .syntax_temporary
                .checked_add(1)
                .ok_or_else(|| Error::new(ErrorKind::Resource, "Transformer identity exhausted"))?;
            let slot = alloc::format!(
                "\0transformer/{}/{}",
                vm.roots.identity(),
                vm.syntax_temporary
            );
            vm.bind(&vm.global.clone(), slot.clone(), Some(procedure), false)?;
            Ok(syntax_rules::Transformer::procedural(
                c, source, slot, variable,
            ))
        })
    }
    pub(super) fn apply_transformer(
        &mut self,
        slot: &str,
        variable: bool,
        datum: &Datum,
    ) -> Result<Datum> {
        if !variable {
            if let Datum::List(items, _) = datum {
                if items.first().and_then(|d| self.keyword(d)).as_deref() == Some("set!") {
                    return Err(error("Cannot assign an ordinary transformer"));
                }
            }
        }
        let mut context = self.syntax_context();
        context.input = true;
        let input = Wrapped {
            datum: self.syntax_datum(datum, 0)?,
            context,
        };
        self.with_expansion_vm(Some(slot), |c, vm| {
            let argument = vm.heap.alloc(Object::Syntax(Box::new(input)))?;
            let procedure = vm.lookup(&vm.global, slot)?;
            let values = c.phase_call(vm, procedure, vec![argument])?;
            if values.len() != 1 {
                return Err(Error::new(
                    ErrorKind::Syntax,
                    "Transformer must return exactly one syntax value",
                ));
            }
            let mut marks = BTreeMap::new();
            c.transformer_output(vm, &values[0], &mut marks, &mut BTreeSet::new(), 0)
        })
    }
    fn transformer_output(
        &mut self,
        vm: &Vm,
        v: &Value,
        marks: &mut BTreeMap<(usize, String), String>,
        active: &mut BTreeSet<usize>,
        depth: usize,
    ) -> Result<Datum> {
        self.expansion_tick()?;
        if depth > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Transformer output depth exceeded",
            ));
        }
        Ok(match vm.heap.get(v).cloned() {
            Ok(Object::Syntax(s)) => {
                self.output_datum(vm, &s.datum, &s.context, marks, active, depth + 1)?
            }
            Ok(Object::Pair(..)) => {
                let mut items = Vec::new();
                let mut spine = Vec::new();
                let mut tail = v.clone();
                while let Ok(Object::Pair(car, cdr, _)) = vm.heap.get(&tail).cloned() {
                    self.expansion_tick()?;
                    let Value::Object(id) = tail else {
                        unreachable!()
                    };
                    if !active.insert(id) {
                        return Err(Error::new(ErrorKind::Syntax, "Cyclic transformer output"));
                    }
                    spine.push(id);
                    items.push(self.transformer_output(vm, &car, marks, active, depth + 1)?);
                    tail = cdr;
                }
                let end = if tail == Value::Nil {
                    None
                } else {
                    Some(Box::new(self.transformer_output(
                        vm,
                        &tail,
                        marks,
                        active,
                        depth + 1,
                    )?))
                };
                for id in spine {
                    active.remove(&id);
                }
                Datum::List(items, end)
            }
            Ok(Object::Vector(items, _)) => {
                let Value::Object(id) = v else { unreachable!() };
                if !active.insert(*id) {
                    return Err(Error::new(ErrorKind::Syntax, "Cyclic transformer vector"));
                }
                let items = items
                    .iter()
                    .map(|v| self.transformer_output(vm, v, marks, active, depth + 1))
                    .collect::<Result<_>>()?;
                active.remove(id);
                Datum::Vector(items)
            }
            _ if matches!(v, Value::Symbol(_)) => {
                return Err(Error::new(
                    ErrorKind::Syntax,
                    "Transformer output contains an unwrapped symbol",
                ));
            }
            _ => Datum::from_runtime(
                &vm.export(v, 0, &mut BTreeSet::new())
                    .map_err(|_| Error::new(ErrorKind::Syntax, "Invalid transformer output"))?,
            ),
        })
    }
    fn output_datum(
        &mut self,
        vm: &Vm,
        d: &Datum,
        context: &Context,
        marks: &mut BTreeMap<(usize, String), String>,
        active: &mut BTreeSet<usize>,
        depth: usize,
    ) -> Result<Datum> {
        self.expansion_tick()?;
        if depth > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Wrapped transformer output depth exceeded",
            ));
        }
        Ok(match d {
            Datum::Embedded(v) => self.transformer_output(vm, v, marks, active, depth + 1)?,
            Datum::Identifier(id) => {
                let mut id = id.clone();
                if !context.input {
                    id.key = marks
                        .entry((context.epoch, id.key.clone()))
                        .or_insert_with(|| self.fresh())
                        .clone();
                    let group = marks
                        .values()
                        .find_map(|key| self.introductions.get(key).map(|(_, group)| group.clone()))
                        .unwrap_or_else(|| id.key.clone());
                    self.introductions
                        .insert(id.key.clone(), (id.name.clone(), group));
                }
                Datum::Identifier(id)
            }
            Datum::List(items, tail) => Datum::List(
                items
                    .iter()
                    .map(|d| self.output_datum(vm, d, context, marks, active, depth + 1))
                    .collect::<Result<_>>()?,
                tail.as_deref()
                    .map(|d| self.output_datum(vm, d, context, marks, active, depth + 1))
                    .transpose()?
                    .map(Box::new),
            ),
            Datum::Vector(items) => Datum::Vector(
                items
                    .iter()
                    .map(|d| self.output_datum(vm, d, context, marks, active, depth + 1))
                    .collect::<Result<_>>()?,
            ),
            _ => d.clone(),
        })
    }
}
