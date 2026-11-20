use crate::{Datum as RuntimeDatum, Error, ErrorKind, Limits, Result};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec,
    vec::Vec,
};
mod expansion;
mod syntax_case;
pub(crate) use expansion::Expansion;
pub(crate) mod syntax_rules;
#[cfg(test)]
mod tests;
mod user_libraries;
mod verifier;

#[derive(Clone, Default)]
pub(crate) struct Realm {
    libraries: Vec<user_libraries::Library>,
    macros: Vec<Option<Box<syntax_rules::Transformer>>>,
    records: BTreeMap<String, (String, String)>,
    frozen: BTreeSet<String>,
    interaction: Option<InteractionBindings>,
}

#[derive(Clone, Default)]
struct InteractionBindings {
    imports: crate::libraries::Imports,
    globals: BTreeSet<String>,
    syntax: SyntaxScope,
    records: BTreeMap<String, (String, String)>,
}
impl Realm {
    pub(crate) fn interaction_imports(
        &self,
    ) -> impl Iterator<Item = (&String, &crate::libraries::Binding)> {
        self.interaction.iter().flat_map(|s| s.imports.iter())
    }
    pub(crate) fn syntax_bindings(&self) -> Vec<String> {
        self.interaction
            .as_ref()
            .map(|s| s.syntax.bindings.keys().cloned().collect())
            .unwrap_or_default()
    }
}

// 内部核心绑定有独立类型，源代码中的任何转义标识符都不能伪造它。
#[derive(Clone, Debug)]
pub(crate) enum Datum {
    Unspecified,
    Boolean(bool),
    Symbol(String),
    Identifier(Box<Identifier>),
    Core(&'static str),
    Builtin(&'static str),
    Constant(RuntimeDatum),
    RecordSetup(Box<RecordSetup>),
    List(Vec<Datum>, Option<Box<Datum>>),
    Vector(Vec<Datum>),
    Literal(RuntimeDatum),
    Embedded(crate::heap::Value),
    SyntaxPlan(Box<crate::syntax::Plan>),
    PatternBody(Box<syntax_case::Body>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum IdentifierBinding {
    Runtime(String),
    Standard(String),
    Syntax(String),
    Macro(usize),
    Unbound(String),
}
#[derive(Clone, Debug)]
pub(crate) struct Identifier {
    pub name: String,
    pub key: String,
    pub binding: IdentifierBinding,
}
impl Datum {
    pub(crate) fn from_runtime(d: &RuntimeDatum) -> Self {
        match d {
            RuntimeDatum::Unspecified => Self::Unspecified,
            RuntimeDatum::Boolean(b) => Self::Boolean(*b),
            RuntimeDatum::Symbol(s) => Self::Symbol(s.clone()),
            RuntimeDatum::Vector(xs) => Self::Vector(xs.iter().map(Self::from_runtime).collect()),
            RuntimeDatum::List(xs, tail) => {
                let mut xs = xs.iter().map(Self::from_runtime).collect::<Vec<_>>();
                let mut tail = tail.as_deref().map(Self::from_runtime);
                while let Some(Self::List(more, next)) = tail {
                    xs.extend(more);
                    tail = next.map(|t| *t);
                }
                Self::List(xs, tail.map(Box::new))
            }
            _ => Self::Literal(d.clone()),
        }
    }
    pub(crate) fn runtime(&self) -> Result<RuntimeDatum> {
        Ok(match self {
            Self::Unspecified => RuntimeDatum::Unspecified,
            Self::Boolean(b) => RuntimeDatum::Boolean(*b),
            Self::Symbol(s) => RuntimeDatum::Symbol(s.clone()),
            Self::Identifier(id) => RuntimeDatum::Symbol(id.name.clone()),
            Self::Vector(xs) => {
                RuntimeDatum::Vector(xs.iter().map(Self::runtime).collect::<Result<Vec<_>>>()?)
            }
            Self::Literal(d) | Self::Constant(d) => d.clone(),
            Self::List(xs, tail) => RuntimeDatum::List(
                xs.iter().map(Self::runtime).collect::<Result<Vec<_>>>()?,
                tail.as_deref()
                    .map(Self::runtime)
                    .transpose()?
                    .map(Box::new),
            ),
            Self::Core(_)
            | Self::Builtin(_)
            | Self::RecordSetup(_)
            | Self::Embedded(_)
            | Self::SyntaxPlan(_)
            | Self::PatternBody(_) => {
                return Err(error("Internal syntax cannot be quoted"));
            }
        })
    }
    fn symbol(n: &str) -> Self {
        Self::Symbol(n.into())
    }
    fn list(xs: Vec<Self>) -> Self {
        Self::List(xs, None)
    }
    fn as_symbol(&self) -> Option<&str> {
        if let Self::Symbol(s) = self {
            Some(s)
        } else if let Self::Identifier(id) = self {
            Some(&id.key)
        } else {
            None
        }
    }
    fn proper(&self) -> Result<&[Self]> {
        if let Self::List(xs, None) = self {
            Ok(xs)
        } else {
            Err(error("Expected proper syntax list"))
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct RecordSetup {
    name: String,
    rtd: String,
    rcd: String,
    type_expression: Datum,
    constructor_expression: Datum,
}
#[derive(Clone, Default)]
struct SyntaxScope {
    runtime: Option<usize>,
    bindings: BTreeMap<String, usize>,
}
struct BodyExpansion {
    forms: Vec<(Datum, Vec<SyntaxScope>)>,
    declared: BTreeSet<String>,
    definitions: BTreeSet<String>,
    expression: bool,
    local: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum Op {
    NativeHost(usize),
    Constant(RuntimeDatum),
    SyntaxPlan(Box<crate::syntax::Plan>),
    Builtin(&'static str),
    InvokeLibrary {
        library: usize,
        function: Option<usize>,
    },
    Load(String),
    Standard(String),
    Declare(String),
    Define(String),
    Initialize(String),
    Set(String),
    Pop,
    Dup,
    Swap,
    CaseLambda(usize),
    CaseMatch(Vec<RuntimeDatum>),
    BindValues {
        function: usize,
        groups: Vec<(Vec<String>, Option<String>)>,
        tail: bool,
    },
    Jump(usize),
    JumpFalse(usize),
    Closure(usize),
    Call(usize, bool),
    Return,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Function {
    pub name: String,
    pub params: Vec<String>,
    pub rest: Option<String>,
    pub code: Vec<Op>,
    pub locations: Vec<Option<crate::SourceSpan>>,
    pub locals: BTreeMap<String, String>,
}
pub(crate) struct Program {
    pub functions: Vec<Function>,
    pub instructions: usize,
    pub realm: Realm,
    pub imports: Option<crate::libraries::Imports>,
    pub initializers: BTreeMap<usize, usize>,
    cancellation: crate::Cancellation,
}
impl Program {
    pub(crate) fn verify(&self) -> Result<()> {
        verifier::verify(&self.functions, &self.cancellation)
    }
}
struct Compiler<'a> {
    interactive: bool,
    locations: BTreeMap<String, Vec<crate::SourceSpan>>,
    location: Option<crate::SourceSpan>,
    epoch: usize,
    functions: Vec<Function>,
    scopes: Vec<BTreeMap<String, String>>,
    limits: &'a Limits,
    count: usize,
    recursion: usize,
    identifiers: BTreeSet<String>,
    introductions: BTreeMap<String, (String, String)>,
    fresh: usize,
    expansion_work: usize,
    record_scopes: Vec<BTreeMap<String, (String, String)>>,
    imports: Option<crate::libraries::Imports>,
    globals: BTreeSet<String>,
    global_slots: BTreeMap<String, String>,
    namespace: Option<String>,
    realm: Realm,
    loading: BTreeSet<usize>,
    macro_scopes: Vec<SyntaxScope>,
    macros: Vec<Option<Box<syntax_rules::Transformer>>>,
    pattern_scopes: Vec<BTreeMap<String, (String, usize)>>,
    expansion: &'a mut Expansion,
    transformer_depth: usize,
    initializers: BTreeMap<usize, usize>,
    executor: Option<&'a mut crate::vm::Vm>,
    reentrant: bool,
}

fn error(message: &str) -> Error {
    Error::new(ErrorKind::Compile, message)
}
fn symbol(d: &Datum) -> Result<String> {
    d.as_symbol()
        .map(ToString::to_string)
        .ok_or_else(|| error("Expected identifier"))
}
fn list(xs: Vec<Datum>) -> Datum {
    Datum::list(xs)
}
fn s(name: &str) -> Datum {
    Datum::symbol(name)
}
fn core_form(name: &'static str) -> Datum {
    Datum::Core(name)
}

pub(crate) fn compile_libraries(
    forms: &[RuntimeDatum],
    limits: &Limits,
    sources: &[RuntimeDatum],
    expansion: &mut Expansion,
    native: &[crate::NativeLibrary],
) -> Result<Program> {
    let mut realm = Realm::default();
    realm.add_native_libraries(native);
    realm.add_libraries(sources)?;
    let forms = realm.add_libraries(forms)?;
    compile_with_imports(
        &forms,
        limits,
        None,
        CompileMode::Program,
        realm,
        expansion,
        None,
    )
}
pub(crate) fn compile_interaction(
    forms: &[RuntimeDatum],
    limits: &Limits,
    mut realm: Realm,
    sources: &[RuntimeDatum],
    native: &[crate::NativeLibrary],
    expansion: &mut Expansion,
) -> Result<Program> {
    if realm.interaction.is_none() {
        realm.add_native_libraries(native);
        realm.add_libraries(sources)?;
        let mut bindings = InteractionBindings::default();
        for name in [
            vec!["rnrs"],
            vec!["rnrs", "r5rs"],
            vec!["rnrs", "eval"],
            vec!["rnrs", "mutable-pairs"],
            vec!["rnrs", "mutable-strings"],
        ] {
            let spec = RuntimeDatum::list(name.into_iter().map(RuntimeDatum::symbol).collect());
            bindings
                .imports
                .extend(crate::libraries::import_set(&spec, 0)?);
        }
        realm.interaction = Some(bindings);
    }
    let forms = realm.add_libraries(forms)?;
    compile_with_imports(
        &forms,
        limits,
        None,
        CompileMode::Interaction,
        realm,
        expansion,
        None,
    )
}
pub(crate) fn compile_expression(
    form: &RuntimeDatum,
    limits: &Limits,
    imports: crate::libraries::Imports,
    realm: Realm,
    expansion: &mut Expansion,
    executor: Option<&mut crate::vm::Vm>,
) -> Result<Program> {
    compile_with_imports(
        core::slice::from_ref(form),
        limits,
        Some(imports),
        CompileMode::Expression,
        realm,
        expansion,
        executor,
    )
}
pub(crate) fn compile_environment(
    specs: Vec<RuntimeDatum>,
    limits: &Limits,
    realm: Realm,
    expansion: &mut Expansion,
    executor: Option<&mut crate::vm::Vm>,
) -> Result<Program> {
    let mut import = vec![RuntimeDatum::symbol("import")];
    import.extend(specs);
    compile_with_imports(
        &[RuntimeDatum::list(import)],
        limits,
        None,
        CompileMode::Program,
        realm,
        expansion,
        executor,
    )
}
enum CompileMode {
    Program,
    Expression,
    Interaction,
}
fn compile_with_imports(
    forms: &[RuntimeDatum],
    limits: &Limits,
    imports: Option<crate::libraries::Imports>,
    mode: CompileMode,
    mut realm: Realm,
    expansion: &mut Expansion,
    executor: Option<&mut crate::vm::Vm>,
) -> Result<Program> {
    expansion.cancellation.check()?;
    let expression = matches!(mode, CompileMode::Expression);
    let interactive = matches!(mode, CompileMode::Interaction);
    expansion.epoch = expansion
        .epoch
        .checked_add(1)
        .ok_or_else(|| Error::new(ErrorKind::Resource, "Expansion identity exhausted"))?;
    let macros = core::mem::take(&mut realm.macros);
    let session = if interactive {
        realm.interaction.take()
    } else {
        None
    };
    fn index_locations(
        nodes: &[crate::LocatedDatum],
        out: &mut BTreeMap<String, Vec<crate::SourceSpan>>,
    ) {
        for node in nodes {
            out.entry(node.value.write())
                .or_default()
                .push(node.span.clone());
            index_locations(&node.children, out);
        }
    }
    let mut locations = BTreeMap::new();
    index_locations(&expansion.locations, &mut locations);
    let mut c = Compiler {
        interactive,
        locations,
        location: None,
        epoch: expansion.epoch,
        functions: vec![Function::default()],
        scopes: Vec::new(),
        limits,
        count: 0,
        recursion: 0,
        identifiers: BTreeSet::new(),
        introductions: BTreeMap::new(),
        fresh: 0,
        expansion_work: 0,
        imports,
        globals: BTreeSet::new(),
        global_slots: BTreeMap::new(),
        namespace: None,
        realm,
        loading: BTreeSet::new(),
        macro_scopes: vec![SyntaxScope::default()],
        macros,
        pattern_scopes: Vec::new(),
        expansion,
        transformer_depth: 0,
        initializers: BTreeMap::new(),
        reentrant: executor.is_some(),
        executor,
        record_scopes: vec![
            crate::conditions::DEFINITIONS
                .iter()
                .map(|d| (d.name.into(), (d.name.into(), String::new())))
                .collect(),
        ],
    };
    if let Some(session) = session {
        c.imports = Some(session.imports);
        c.globals = session.globals;
        c.macro_scopes[0] = session.syntax;
        c.record_scopes[0].extend(session.records);
    }
    if !expression {
        let incoming = c.resolve_import_forms(forms, 0)?;
        if interactive {
            for (name, binding) in incoming.unwrap_or_default() {
                crate::libraries::insert(c.imports.as_mut().unwrap(), name, binding)?;
            }
        } else {
            c.imports = incoming;
        }
    }
    if let Some(imports) = &c.imports {
        if !interactive {
            c.record_scopes[0].clear();
        }
        for (name, binding) in imports {
            if binding.syntax && binding.canonical.starts_with('&') {
                c.record_scopes[0].insert(name.clone(), (binding.canonical.clone(), String::new()));
            }
            if let Some(record) = c.realm.records.get(&binding.canonical) {
                c.record_scopes[0].insert(name.clone(), record.clone());
            }
        }
    }
    let syntax = forms.iter().map(Datum::from_runtime).collect::<Vec<_>>();
    fn identifiers(d: &RuntimeDatum, names: &mut BTreeSet<String>) {
        match d {
            RuntimeDatum::Symbol(s) => {
                names.insert(s.clone());
            }
            RuntimeDatum::List(xs, tail) => {
                for x in xs {
                    identifiers(x, names);
                }
                if let Some(t) = tail {
                    identifiers(t, names);
                }
            }
            RuntimeDatum::Vector(xs) => {
                for x in xs {
                    identifiers(x, names);
                }
            }
            _ => {}
        }
    }
    for form in forms {
        identifiers(form, &mut c.identifiers);
    }
    if expression {
        c.expr(0, &syntax[0], true, 0)?;
    } else {
        c.body(0, &syntax, false)?;
    }
    c.emit(0, Op::Return)?;
    c.validate_frozen()?;
    if interactive {
        c.realm.interaction = Some(InteractionBindings {
            imports: c.imports.clone().unwrap_or_default(),
            globals: c.globals.clone(),
            syntax: c.macro_scopes[0].clone(),
            records: c.record_scopes[0].clone(),
        });
    }
    c.realm.macros = c.macros;
    let program = Program {
        functions: c.functions,
        instructions: c.count,
        realm: c.realm,
        imports: c.imports,
        initializers: c.initializers,
        cancellation: c.expansion.cancellation.clone(),
    };
    program.verify()?;
    Ok(program)
}
impl Compiler<'_> {
    fn syntax_context_for(&self, datum: &Datum) -> crate::syntax::Context {
        fn group<'a>(c: &'a Compiler<'_>, d: &Datum) -> Option<&'a str> {
            match d {
                Datum::Identifier(id) => c
                    .introductions
                    .get(&id.key)
                    .map(|(_, group)| group.as_str()),
                Datum::List(items, tail) => items
                    .iter()
                    .find_map(|d| group(c, d))
                    .or_else(|| tail.as_deref().and_then(|d| group(c, d))),
                Datum::Vector(items) => items.iter().find_map(|d| group(c, d)),
                _ => None,
            }
        }
        let mut context = self.syntax_context();
        if let Some(group) = group(self, datum) {
            for (key, (name, origin)) in &self.introductions {
                if origin == group {
                    let binding = self.identifier_binding(&Datum::Symbol(key.clone()));
                    if !matches!(binding, IdentifierBinding::Unbound(_)) {
                        context.bindings.insert(name.clone(), binding);
                    }
                }
            }
        }
        context
    }
    fn syntax_context(&self) -> crate::syntax::Context {
        let mut names = self.identifiers.clone();
        names.extend(self.globals.iter().cloned());
        if let Some(imports) = &self.imports {
            names.extend(imports.keys().cloned());
        }
        let mut local_slots = BTreeSet::new();
        for scope in &self.scopes {
            names.extend(scope.keys().cloned());
            local_slots.extend(scope.values().cloned());
        }
        for scope in &self.macro_scopes {
            names.extend(scope.bindings.keys().cloned());
        }
        crate::syntax::Context {
            bindings: names
                .into_iter()
                .map(|name| {
                    let binding = self.identifier_binding(&Datum::Symbol(name.clone()));
                    (name, binding)
                })
                .collect(),
            local_slots,
            epoch: self.epoch,
            input: false,
        }
    }
    fn syntax_datum(&mut self, datum: &Datum, depth: usize) -> Result<Datum> {
        self.expansion_tick()?;
        if depth > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Syntax literal depth exceeded",
            ));
        }
        Ok(match datum {
            Datum::Symbol(name) => Datum::Identifier(Box::new(Identifier {
                name: name.clone(),
                key: name.clone(),
                binding: self.identifier_binding(datum),
            })),
            Datum::Identifier(id) => {
                let mut id = id.clone();
                id.binding = self.identifier_binding(datum);
                Datum::Identifier(id)
            }
            Datum::List(items, tail) => Datum::List(
                items
                    .iter()
                    .map(|item| self.syntax_datum(item, depth + 1))
                    .collect::<Result<_>>()?,
                tail.as_deref()
                    .map(|tail| self.syntax_datum(tail, depth + 1))
                    .transpose()?
                    .map(Box::new),
            ),
            Datum::Vector(items) => Datum::Vector(
                items
                    .iter()
                    .map(|item| self.syntax_datum(item, depth + 1))
                    .collect::<Result<_>>()?,
            ),
            _ => datum.clone(),
        })
    }
    fn push_scope(&mut self, scope: BTreeSet<String>) {
        let bindings = scope
            .into_iter()
            .map(|name| {
                let slot = self.fresh();
                (name, slot)
            })
            .collect();
        self.scopes.push(bindings);
        self.record_scopes.push(BTreeMap::new());
        self.macro_scopes.push(SyntaxScope {
            runtime: Some(self.scopes.len() - 1),
            bindings: BTreeMap::new(),
        });
    }
    fn pop_scope(&mut self) {
        self.scopes.pop();
        self.record_scopes.pop();
        self.macro_scopes.pop();
    }
    fn record_binding(&self, name: &str) -> Result<(String, String)> {
        for i in (0..self.record_scopes.len()).rev() {
            if i > 0 && self.scopes[i - 1].contains_key(name) {
                return Err(error("Record name is shadowed by a variable"));
            }
            if let Some(binding) = self.record_scopes[i].get(name) {
                return Ok(binding.clone());
            }
        }
        Err(error("Unknown syntactic record name"))
    }
    fn record_form(&mut self, xs: &[Datum], condition: bool) -> Result<Vec<Datum>> {
        let bad = |message: &str| Error::new(ErrorKind::Syntax, message);
        let args = &xs[1..];
        if args.is_empty() {
            return Err(bad("Missing record name"));
        }
        let (name, constructor, predicate) = if condition {
            if args.len() < 4 {
                return Err(bad("Invalid condition type definition"));
            }
            (symbol(&args[0])?, symbol(&args[2])?, symbol(&args[3])?)
        } else if args[0].as_symbol().is_some() {
            let name = symbol(&args[0])?;
            (
                name.clone(),
                alloc::format!("make-{name}"),
                alloc::format!("{name}?"),
            )
        } else {
            let names = args[0].proper()?;
            if names.len() != 3 {
                return Err(bad("Invalid record naming specification"));
            }
            (symbol(&names[0])?, symbol(&names[1])?, symbol(&names[2])?)
        };
        let rtd = self.fresh();
        let rcd = self.fresh();
        let mut parent = Datum::Boolean(false);
        let mut parent_cd = Datum::Boolean(false);
        let mut protocol = Datum::Boolean(false);
        let mut uid = RuntimeDatum::Boolean(false);
        let mut sealed = Datum::Boolean(false);
        let mut opaque = Datum::Boolean(false);
        let mut fields = Vec::new();
        let mut accessors = Vec::new();
        let mut seen = BTreeSet::new();
        if condition {
            parent = list(vec![core_form("record-type-descriptor"), args[1].clone()]);
            for field in &args[4..] {
                let parts = field.proper()?;
                if parts.len() != 2 {
                    return Err(bad("Invalid condition field"));
                }
                fields.push(RuntimeDatum::list(vec![
                    RuntimeDatum::symbol("immutable"),
                    RuntimeDatum::symbol(symbol(&parts[0])?),
                ]));
                accessors.push((symbol(&parts[1])?, None));
            }
        } else {
            for clause in &args[1..] {
                let parts = clause.proper()?;
                let Some(key) = parts.first().and_then(|d| self.keyword(d)) else {
                    return Err(bad("Invalid record clause"));
                };
                if !seen.insert(key.to_string()) {
                    return Err(bad("Duplicate record clause"));
                }
                match key.as_str() {
                    "fields" => {
                        for field in &parts[1..] {
                            let (field, mutable, accessor, mutator) =
                                if let Some(field) = field.as_symbol() {
                                    (
                                        field.to_string(),
                                        false,
                                        alloc::format!("{name}-{field}"),
                                        None,
                                    )
                                } else {
                                    let spec = field.proper()?;
                                    if spec.len() < 2 {
                                        return Err(bad("Invalid record field"));
                                    }
                                    let mutable = match self.keyword(&spec[0]).as_deref() {
                                        Some("mutable") => true,
                                        Some("immutable") => false,
                                        _ => return Err(bad("Unknown record field mutability")),
                                    };
                                    if !((mutable && (spec.len() == 2 || spec.len() == 4))
                                        || (!mutable && (spec.len() == 2 || spec.len() == 3)))
                                    {
                                        return Err(bad("Invalid record field accessor names"));
                                    }
                                    let field = symbol(&spec[1])?;
                                    let accessor = if spec.len() > 2 {
                                        symbol(&spec[2])?
                                    } else {
                                        alloc::format!("{name}-{field}")
                                    };
                                    let mutator = if mutable {
                                        Some(if spec.len() == 4 {
                                            symbol(&spec[3])?
                                        } else {
                                            alloc::format!("{name}-{field}-set!")
                                        })
                                    } else {
                                        None
                                    };
                                    (field, mutable, accessor, mutator)
                                };
                            fields.push(RuntimeDatum::list(vec![
                                RuntimeDatum::symbol(if mutable { "mutable" } else { "immutable" }),
                                RuntimeDatum::symbol(field),
                            ]));
                            accessors.push((accessor, mutator));
                        }
                    }
                    "parent" => {
                        if parts.len() != 2 || seen.contains("parent-rtd") {
                            return Err(bad("Invalid record parent clause"));
                        }
                        if parts[1].as_symbol() == Some(name.as_str())
                            && self.record_binding(&name).is_err()
                        {
                            return Err(bad("Record cannot be its own parent"));
                        }
                        parent = list(vec![core_form("record-type-descriptor"), parts[1].clone()]);
                        parent_cd = list(vec![
                            core_form("record-constructor-descriptor"),
                            parts[1].clone(),
                        ]);
                    }
                    "parent-rtd" => {
                        if parts.len() != 3 || seen.contains("parent") {
                            return Err(bad("Invalid parent-rtd clause"));
                        }
                        parent = parts[1].clone();
                        parent_cd = parts[2].clone();
                    }
                    "protocol" => {
                        if parts.len() != 2 {
                            return Err(bad("Invalid protocol clause"));
                        }
                        protocol = parts[1].clone();
                    }
                    "sealed" | "opaque" => {
                        if parts.len() != 2 || !matches!(parts[1], Datum::Boolean(_)) {
                            return Err(bad("Expected literal boolean"));
                        }
                        if key == "sealed" {
                            sealed = parts[1].clone();
                        } else {
                            opaque = parts[1].clone();
                        }
                    }
                    "nongenerative" => {
                        if parts.len() > 2 {
                            return Err(bad("Invalid nongenerative clause"));
                        }
                        uid = RuntimeDatum::symbol(if parts.len() == 2 {
                            symbol(&parts[1])?
                        } else {
                            self.fresh()
                        });
                    }
                    _ => return Err(bad("Unknown record clause")),
                }
            }
        }
        let type_expression = Self::intrinsic(
            "make-record-type-descriptor",
            vec![
                Datum::Constant(RuntimeDatum::symbol(&name)),
                parent,
                Datum::Constant(uid),
                sealed,
                opaque,
                Datum::Constant(RuntimeDatum::Vector(fields)),
            ],
        );
        let constructor_expression = Self::intrinsic(
            "make-record-constructor-descriptor",
            vec![s(&rtd), parent_cd, protocol],
        );
        let setup = RecordSetup {
            name,
            rtd: rtd.clone(),
            rcd: rcd.clone(),
            type_expression,
            constructor_expression,
        };
        let mut out = vec![
            Datum::RecordSetup(Box::new(setup)),
            list(vec![
                core_form("define"),
                s(&constructor),
                Self::intrinsic("record-constructor", vec![s(&rcd)]),
            ]),
            list(vec![
                core_form("define"),
                s(&predicate),
                Self::intrinsic(
                    if condition {
                        "condition-predicate"
                    } else {
                        "record-predicate"
                    },
                    vec![s(&rtd)],
                ),
            ]),
        ];
        for (index, (accessor, mutator)) in accessors.into_iter().enumerate() {
            let index = Datum::Constant(RuntimeDatum::Number(crate::Number::integer(index as i64)));
            let getter = Self::intrinsic("record-accessor", vec![s(&rtd), index.clone()]);
            let getter = if condition {
                Self::intrinsic("condition-accessor", vec![s(&rtd), getter])
            } else {
                getter
            };
            out.push(list(vec![core_form("define"), s(&accessor), getter]));
            if let Some(mutator) = mutator {
                out.push(list(vec![
                    core_form("define"),
                    s(&mutator),
                    Self::intrinsic("record-mutator", vec![s(&rtd), index]),
                ]));
            }
        }
        Ok(out)
    }
    fn fresh(&mut self) -> String {
        loop {
            let name = alloc::format!("\0generated/{}", self.fresh);
            self.fresh += 1;
            if self.identifiers.insert(name.clone()) {
                return name;
            }
        }
    }
    fn intrinsic(name: &'static str, args: Vec<Datum>) -> Datum {
        let mut call = vec![Datum::Builtin(name)];
        call.extend(args);
        list(call)
    }
    fn marker(&self, datum: &Datum) -> Option<String> {
        self.keyword(datum)
            .filter(|name| matches!(name.as_str(), "quasiquote" | "unquote" | "unquote-splicing"))
    }
    fn qq_cons(&mut self, car: Datum, cdr: Datum) -> Result<Datum> {
        if let (Datum::Constant(a), Datum::Constant(b)) = (&car, &cdr) {
            let cost = match b {
                RuntimeDatum::List(xs, _) => xs.len() + 1,
                _ => 1,
            };
            self.expansion_work = self.expansion_work.saturating_add(cost);
            if self.expansion_work > self.limits.syntax_nodes {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Quasiquote folding work limit exceeded",
                ));
            }
            let mut xs = vec![a.clone()];
            let tail = if let RuntimeDatum::List(more, tail) = b {
                xs.extend_from_slice(more);
                tail.clone()
            } else {
                Some(Box::new(b.clone()))
            };
            Ok(Datum::Constant(RuntimeDatum::List(xs, tail)))
        } else {
            Ok(Self::intrinsic("cons", vec![car, cdr]))
        }
    }
    fn qq(&mut self, datum: &Datum, level: usize, nesting: usize) -> Result<Datum> {
        if nesting > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Quasiquote nesting limit exceeded",
            ));
        }
        if let Datum::Vector(xs) = datum {
            let result = self.qq_sequence(xs, None, level, false, nesting + 1)?;
            return Ok(
                if let Datum::Constant(RuntimeDatum::List(xs, None)) = result {
                    Datum::Constant(RuntimeDatum::Vector(xs))
                } else {
                    Self::intrinsic("list->vector", vec![result])
                },
            );
        }
        let Datum::List(xs, tail) = datum else {
            if self.marker(datum).is_some() {
                return Err(error("Quasiquote marker requires parentheses"));
            }
            return Ok(Datum::Constant(datum.runtime()?));
        };
        if let Some(marker) = xs.first().and_then(|x| self.marker(x)) {
            if tail.is_some() || xs.len() != 2 {
                return Err(error("Malformed quasiquote marker"));
            }
            if marker != "quasiquote" && level == 1 {
                if marker == "unquote-splicing" {
                    return Err(error("Splicing requires sequence context"));
                }
                return Ok(xs[1].clone());
            }
            let retained = Datum::Constant(xs[0].runtime()?);
            let operands = if marker == "quasiquote" {
                let nested = self.qq(&xs[1], level + 1, nesting + 1)?;
                self.qq_cons(nested, Datum::Constant(RuntimeDatum::list(Vec::new())))?
            } else {
                self.qq_sequence(&xs[1..], None, level - 1, true, nesting + 1)?
            };
            return self.qq_cons(retained, operands);
        }
        self.qq_sequence(xs, tail.as_deref(), level, true, nesting + 1)
    }
    fn qq_sequence(
        &mut self,
        xs: &[Datum],
        tail: Option<&Datum>,
        level: usize,
        is_list: bool,
        nesting: usize,
    ) -> Result<Datum> {
        if nesting > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Quasiquote nesting limit exceeded",
            ));
        }
        let mut result = if let Some(t) = tail {
            self.qq(t, level, nesting + 1)?
        } else {
            Datum::Constant(RuntimeDatum::list(Vec::new()))
        };
        let mut count = xs.len();
        if is_list {
            for i in 1..xs.len() {
                if self.marker(&xs[i]).is_some() {
                    result = self.qq(
                        &Datum::List(xs[i..].to_vec(), tail.cloned().map(Box::new)),
                        level,
                        nesting + 1,
                    )?;
                    count = i;
                    break;
                }
            }
        }
        for item in xs[..count].iter().rev() {
            if let Datum::List(parts, dotted) = item {
                if let Some(marker) = parts
                    .first()
                    .and_then(|x| self.marker(x))
                    .filter(|m| m != "quasiquote")
                {
                    if dotted.is_some() {
                        return Err(error("Malformed quasiquote marker"));
                    }
                    if level == 1 {
                        for part in parts[1..].iter().rev() {
                            result = Self::intrinsic(
                                if marker == "unquote" {
                                    "cons"
                                } else {
                                    "append"
                                },
                                vec![part.clone(), result],
                            );
                        }
                    } else {
                        let operands =
                            self.qq_sequence(&parts[1..], None, level - 1, true, nesting + 1)?;
                        let nested =
                            self.qq_cons(Datum::Constant(parts[0].runtime()?), operands)?;
                        result = self.qq_cons(nested, result)?;
                    }
                    continue;
                }
            }
            let item = self.qq(item, level, nesting + 1)?;
            result = self.qq_cons(item, result)?;
        }
        Ok(result)
    }
    fn emit(&mut self, f: usize, op: Op) -> Result<usize> {
        self.count += 1;
        if self.count > self.limits.code_instructions {
            return Err(Error::new(
                ErrorKind::Resource,
                "Bytecode instruction limit exceeded",
            ));
        }
        let at = self.functions[f].code.len();
        self.functions[f].code.push(op);
        self.functions[f].locations.push(self.location.clone());
        for scope in &self.scopes {
            for (name, slot) in scope {
                self.functions[f].locals.insert(slot.clone(), name.clone());
            }
        }
        Ok(at)
    }
    fn patch(&mut self, f: usize, at: usize, target: usize) {
        match &mut self.functions[f].code[at] {
            Op::Jump(n) | Op::JumpFalse(n) => *n = target,
            _ => unreachable!(),
        }
    }
    fn keyword(&self, d: &Datum) -> Option<String> {
        if let Datum::Core(core) = d {
            return Some((*core).into());
        }
        let name = d.as_symbol()?;
        if self
            .scopes
            .iter()
            .rev()
            .any(|scope| scope.contains_key(name))
        {
            None
        } else {
            if let Datum::Identifier(id) = d {
                return if let IdentifierBinding::Syntax(name) = &id.binding {
                    Some(name.clone())
                } else {
                    None
                };
            }
            if self.globals.contains(name) {
                return None;
            }
            if name == "import" {
                return Some(name.into());
            }
            match &self.imports {
                None => Some(name.into()),
                Some(imports) => imports
                    .get(name)
                    .filter(|binding| binding.syntax)
                    .map(|binding| binding.canonical.clone()),
            }
        }
    }
    fn identifier_binding(&self, d: &Datum) -> IdentifierBinding {
        if let Datum::Core(name) = d {
            return IdentifierBinding::Syntax((*name).into());
        }
        let Some(name) = d.as_symbol() else {
            return IdentifierBinding::Unbound(String::new());
        };
        for scope in self.macro_scopes.iter().rev() {
            if let Some(index) = scope.runtime {
                if let Some(slot) = self.scopes[index].get(name) {
                    return IdentifierBinding::Runtime(slot.clone());
                }
            }
            if let Some(id) = scope.bindings.get(name) {
                return IdentifierBinding::Macro(*id);
            }
        }
        if let Datum::Identifier(id) = d {
            return id.binding.clone();
        }
        if self.globals.contains(name) {
            return IdentifierBinding::Runtime(self.slot(name));
        }
        if let Some(imports) = &self.imports {
            return match imports.get(name) {
                Some(binding) if binding.canonical.starts_with("\0macro:") => {
                    IdentifierBinding::Macro(
                        binding.canonical[7..]
                            .parse()
                            .expect("internal macro index"),
                    )
                }
                Some(binding) if binding.canonical.starts_with('\0') && !binding.syntax => {
                    IdentifierBinding::Runtime(binding.canonical.clone())
                }
                Some(binding) if binding.syntax => {
                    IdentifierBinding::Syntax(binding.canonical.clone())
                }
                Some(binding) => IdentifierBinding::Standard(binding.canonical.clone()),
                None => IdentifierBinding::Unbound(name.into()),
            };
        }
        if crate::standard_libraries::STANDARD
            .iter()
            .any(|(_, _, names)| names.contains(&name))
        {
            return IdentifierBinding::Syntax(name.into());
        }
        if crate::primitives::NAMES.contains(&name)
            || crate::stdlib::EXPORTS.contains(&name)
            || crate::records::NAMES.contains(&name)
            || crate::bytevectors::NAMES.contains(&name)
            || crate::conditions::names().any(|n| n == name)
        {
            IdentifierBinding::Runtime(name.into())
        } else {
            IdentifierBinding::Unbound(name.into())
        }
    }
    fn macro_id(&self, d: &Datum) -> Option<usize> {
        if let IdentifierBinding::Macro(id) = self.identifier_binding(d) {
            Some(id)
        } else {
            None
        }
    }
    fn define_macro(&mut self, name: String, source: &Datum) -> Result<()> {
        if self.scopes.is_empty()
            && self
                .imports
                .as_ref()
                .is_some_and(|imports| imports.contains_key(&name))
        {
            return Err(error("Cannot redefine imported binding"));
        }
        let id = self.reserve_macro(name);
        let transformer = syntax_rules::Transformer::parse(self, source)?;
        self.macros[id] = Some(Box::new(transformer));
        Ok(())
    }
    fn reserve_macro(&mut self, name: String) -> usize {
        if let Some(id) = self.macro_scopes.last().unwrap().bindings.get(&name) {
            if self.macros[*id].is_none() {
                return *id;
            }
        }
        let id = self.macros.len();
        self.macros.push(None);
        self.macro_scopes
            .last_mut()
            .unwrap()
            .bindings
            .insert(name, id);
        id
    }
    fn expand_head(&mut self, datum: &Datum) -> Result<Option<Datum>> {
        let mut result = datum.clone();
        let mut changed = false;
        loop {
            let id = match &result {
                Datum::List(xs, _)
                    if xs.first().and_then(|d| self.keyword(d)).as_deref() == Some("set!") =>
                {
                    if xs.len() != 3 {
                        return Err(error("set! requires identifier and value"));
                    }
                    xs.get(1).and_then(|d| self.macro_id(d))
                }
                Datum::List(xs, _) => xs.first().and_then(|d| self.macro_id(d)),
                _ => self.macro_id(&result),
            };
            let Some(id) = id else {
                break;
            };
            self.expansion_tick()?;
            let transformer = self.macros[id].clone().ok_or_else(|| {
                Error::new(ErrorKind::Syntax, "Transformer used before initialization")
            })?;
            result = transformer.expand(self, &result)?;
            changed = true;
        }
        Ok(if changed { Some(result) } else { None })
    }
    fn reference(&self, name: &str) -> Result<Op> {
        if let Some(slot) = self.scopes.iter().rev().find_map(|scope| scope.get(name)) {
            return Ok(Op::Load(slot.clone()));
        }
        if self.globals.contains(name) {
            return Ok(Op::Load(self.slot(name)));
        }
        match &self.imports {
            None => Ok(Op::Load(name.into())),
            Some(imports) => {
                let binding = imports
                    .get(name)
                    .ok_or_else(|| error("Unbound identifier in explicit library program"))?;
                if binding.syntax && !binding.canonical.starts_with('&') {
                    return Err(error("Identifier is unavailable as a runtime value"));
                }
                Ok(
                    if let Some(index) = binding
                        .canonical
                        .strip_prefix("\0native:")
                        .and_then(|n| n.parse().ok())
                    {
                        Op::NativeHost(index)
                    } else if binding.canonical.starts_with('\0') {
                        Op::Load(binding.canonical.clone())
                    } else {
                        Op::Standard(binding.canonical.clone())
                    },
                )
            }
        }
    }
    fn install_local_syntax(
        &mut self,
        args: &[Datum],
        recursive: bool,
    ) -> Result<BTreeSet<String>> {
        if args.is_empty() {
            return Err(error("Local syntax requires bindings"));
        }
        let bindings = args[0].proper()?;
        let mut names = BTreeSet::new();
        let mut parsed = Vec::new();
        for binding in bindings {
            let pair = binding.proper()?;
            if pair.len() != 2 {
                return Err(error("Invalid local syntax binding"));
            }
            let name = symbol(&pair[0])?;
            if !names.insert(name.clone()) {
                return Err(error("Duplicate local syntax name"));
            }
            if recursive {
                let id = self.macros.len();
                self.macros.push(None);
                self.macro_scopes
                    .last_mut()
                    .unwrap()
                    .bindings
                    .insert(name.clone(), id);
            }
            parsed.push((name, pair[1].clone()));
        }
        let mut transformers = Vec::new();
        for (name, source) in parsed {
            let transformer = Box::new(syntax_rules::Transformer::parse(self, &source)?);
            if recursive {
                let id = self.macro_scopes.last().unwrap().bindings[&name];
                self.macros[id] = Some(transformer);
            } else {
                transformers.push((name, transformer));
            }
        }
        if !recursive {
            for (name, transformer) in transformers {
                let id = self.macros.len();
                self.macros.push(Some(transformer));
                self.macro_scopes
                    .last_mut()
                    .unwrap()
                    .bindings
                    .insert(name, id);
            }
        }
        Ok(names)
    }
    fn local_syntax(
        &mut self,
        f: usize,
        args: &[Datum],
        recursive: bool,
        tail: bool,
        depth: usize,
    ) -> Result<()> {
        if args.len() < 2 {
            return Err(error("Local syntax expression requires a body"));
        }
        self.macro_scopes.push(SyntaxScope::default());
        let result = (|| {
            self.install_local_syntax(args, recursive)?;
            self.compile_begin(f, &args[1..], tail, depth)
        })();
        self.macro_scopes.pop();
        result
    }
    fn slot(&self, name: &str) -> String {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .cloned()
            .or_else(|| self.global_slots.get(name).cloned())
            .unwrap_or_else(|| name.into())
    }
    fn body(&mut self, f: usize, forms: &[Datum], local: bool) -> Result<()> {
        if local {
            self.push_scope(BTreeSet::new());
        }
        let result = self.body_region(f, forms, local);
        if local {
            self.pop_scope();
        }
        result
    }
    fn body_region(&mut self, f: usize, forms: &[Datum], local: bool) -> Result<()> {
        let mut body = BodyExpansion {
            forms: Vec::new(),
            declared: BTreeSet::new(),
            definitions: BTreeSet::new(),
            expression: false,
            local,
        };
        self.reserve_body(forms, &mut body, 0)?;
        self.expand_body(forms, &mut body, 0)?;
        if local && !body.expression {
            return Err(error("Body requires final expression"));
        }
        if body.forms.is_empty() {
            self.emit(f, Op::Constant(RuntimeDatum::Unspecified))?;
            return Ok(());
        }
        if local {
            for name in &body.definitions {
                self.emit(f, Op::Declare(self.slot(name)))?;
            }
        }
        let saved = self.macro_scopes.clone();
        let n = body.forms.len();
        for (i, (form, scope)) in body.forms.iter().enumerate() {
            self.macro_scopes = scope.clone();
            self.expr_with_definition(f, form, i + 1 == n, 0, true)?;
            if i + 1 < n {
                self.emit(f, Op::Pop)?;
            }
        }
        self.macro_scopes = saved;
        Ok(())
    }
    fn reserve_name(&mut self, name: String, body: &mut BodyExpansion) -> Result<()> {
        if !body.declared.insert(name.clone()) {
            return Ok(());
        }
        if body.local {
            if self.scopes.last().unwrap().contains_key(&name) {
                return Err(error("Duplicate internal binding"));
            }
            let slot = self.fresh();
            self.scopes.last_mut().unwrap().insert(name, slot);
        } else {
            if self
                .imports
                .as_ref()
                .is_some_and(|imports| imports.contains_key(&name))
            {
                return Err(error("Cannot redefine imported binding"));
            }
            if let Some(namespace) = &self.namespace {
                self.global_slots
                    .insert(name.clone(), alloc::format!("{namespace}{name}"));
            }
            self.globals.insert(name);
        }
        Ok(())
    }
    fn reserve_body(
        &mut self,
        forms: &[Datum],
        body: &mut BodyExpansion,
        nesting: usize,
    ) -> Result<()> {
        self.reserve_body_region(forms, body, nesting, true)
    }
    fn reserve_body_region(
        &mut self,
        forms: &[Datum],
        body: &mut BodyExpansion,
        nesting: usize,
        syntax: bool,
    ) -> Result<()> {
        if nesting > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Body nesting limit exceeded",
            ));
        }
        for form in forms {
            if let Datum::List(xs, None) = form {
                match xs.first().and_then(|x| self.keyword(x)).as_deref() {
                    Some("define") => self.reserve_name(self.definition(&xs[1..])?.0, body)?,
                    Some("define-syntax") if syntax && xs.len() == 3 => {
                        self.reserve_macro(symbol(&xs[1])?);
                    }
                    Some("begin") => {
                        self.reserve_body_region(&xs[1..], body, nesting + 1, syntax)?
                    }
                    Some("let-syntax" | "letrec-syntax") if xs.len() >= 2 => {
                        self.reserve_body_region(&xs[2..], body, nesting + 1, false)?;
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
    fn expand_body(
        &mut self,
        forms: &[Datum],
        body: &mut BodyExpansion,
        nesting: usize,
    ) -> Result<()> {
        if nesting > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Body expansion nesting limit exceeded",
            ));
        }
        for form in forms {
            self.expansion_tick()?;
            if let Some(expanded) = self.expand_head(form)? {
                self.expand_body(&[expanded], body, nesting + 1)?;
                continue;
            }
            let kind = if let Datum::List(xs, None) = form {
                xs.first().and_then(|x| self.keyword(x))
            } else {
                None
            };
            match kind.as_deref() {
                Some("begin") => {
                    let xs = form.proper()?;
                    if xs.len() == 1 && body.expression && body.local {
                        return Err(error("Empty begin in expression context"));
                    }
                    self.expand_body(&xs[1..], body, nesting + 1)?;
                    continue;
                }
                Some("let-syntax" | "letrec-syntax") => {
                    let xs = form.proper()?;
                    if xs.len() < 2 {
                        return Err(error("Missing local syntax bindings"));
                    }
                    if xs.len() == 2 && body.expression && body.local {
                        return Err(error("Empty local syntax expression"));
                    }
                    self.macro_scopes.push(SyntaxScope::default());
                    let names = self
                        .install_local_syntax(&xs[1..], kind.as_deref() == Some("letrec-syntax"))?;
                    if body.local && names.iter().any(|name| body.declared.contains(name)) {
                        return Err(error("Duplicate syntax and runtime binding"));
                    }
                    self.reserve_body(&xs[2..], body, nesting + 1)?;
                    self.expand_body(&xs[2..], body, nesting + 1)?;
                    let inner = self.macro_scopes.pop().unwrap();
                    for (name, id) in inner.bindings {
                        if !names.contains(&name) {
                            self.macro_scopes
                                .last_mut()
                                .unwrap()
                                .bindings
                                .insert(name, id);
                        }
                    }
                    continue;
                }
                Some("define-record-type" | "define-condition-type") => {
                    let expanded = self.record_form(
                        form.proper()?,
                        kind.as_deref() == Some("define-condition-type"),
                    )?;
                    self.expand_body(&expanded, body, nesting + 1)?;
                    continue;
                }
                Some("define-enumeration") => {
                    let xs = form.proper()?;
                    if xs.len() != 4 {
                        return Err(error(
                            "define-enumeration requires name, members and constructor",
                        ));
                    }
                    let name = symbol(&xs[1])?;
                    let constructor = symbol(&xs[3])?;
                    if name == constructor {
                        return Err(error("Duplicate enumeration syntax name"));
                    }
                    let names = xs[2]
                        .proper()?
                        .iter()
                        .map(symbol)
                        .collect::<Result<Vec<_>>>()?;
                    if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
                        return Err(error("Duplicate enumeration member"));
                    }
                    let runtime = self.fresh();
                    self.reserve_name(runtime.clone(), body)?;
                    for (name, slot) in [(name, None), (constructor, Some(self.slot(&runtime)))] {
                        if self
                            .imports
                            .as_ref()
                            .is_some_and(|imports| imports.contains_key(&name))
                        {
                            return Err(error("Cannot redefine imported binding"));
                        }
                        let id = self.macros.len();
                        self.macros
                            .push(Some(Box::new(syntax_rules::Transformer::enumeration(
                                names.clone(),
                                slot,
                            ))));
                        self.macro_scopes
                            .last_mut()
                            .unwrap()
                            .bindings
                            .insert(name, id);
                    }
                    let define = list(vec![
                        core_form("define"),
                        s(&runtime),
                        Self::intrinsic(
                            "make-enumeration",
                            vec![Datum::Constant(RuntimeDatum::list(
                                names.iter().map(RuntimeDatum::symbol).collect(),
                            ))],
                        ),
                    ]);
                    self.expand_body(&[define], body, nesting + 1)?;
                    continue;
                }
                Some("define-syntax") => {
                    if body.expression
                        && (body.local || self.namespace.is_some())
                    {
                        return Err(error("Syntax definition after expression"));
                    }
                    let xs = form.proper()?;
                    if xs.len() != 3 {
                        return Err(error("Syntax definition requires name and transformer"));
                    }
                    let name = symbol(&xs[1])?;
                    if body.local && body.declared.contains(&name) {
                        return Err(error("Duplicate syntax and runtime binding"));
                    }
                    self.define_macro(name, &xs[2])?;
                    continue;
                }
                _ => {}
            }
            let names = if let Datum::RecordSetup(setup) = form {
                vec![setup.rtd.clone(), setup.rcd.clone()]
            } else if kind.as_deref() == Some("define") {
                vec![self.definition(&form.proper()?[1..])?.0]
            } else {
                vec![]
            };
            if names.is_empty() {
                if kind.as_deref() != Some("import") {
                    body.expression = true;
                }
            } else {
                if body.expression && (body.local || self.namespace.is_some())
                {
                    return Err(error("Definition after expression"));
                }
                for name in names {
                    if !body.definitions.insert(name.clone()) && body.local {
                        return Err(error("Duplicate internal definition"));
                    }
                    self.reserve_name(name, body)?;
                }
            }
            body.forms.push((form.clone(), self.macro_scopes.clone()));
        }
        Ok(())
    }
    fn definition(&self, args: &[Datum]) -> Result<(String, Datum)> {
        if args.is_empty() {
            return Err(error("Invalid define"));
        }
        match &args[0] {
            d if d.as_symbol().is_some() && args.len() <= 2 => Ok((
                symbol(d)?,
                args.get(1).cloned().unwrap_or(Datum::Unspecified),
            )),
            Datum::List(xs, tail) if !xs.is_empty() && args.len() >= 2 => {
                let name = symbol(&xs[0])?;
                let params = Datum::List(xs[1..].to_vec(), tail.clone());
                let mut body = vec![core_form("lambda"), params];
                body.extend_from_slice(&args[1..]);
                Ok((name, list(body)))
            }
            _ => Err(error("Invalid definition binding")),
        }
    }
    fn expr(&mut self, f: usize, d: &Datum, tail: bool, depth: usize) -> Result<()> {
        self.expr_with_definition(f, d, tail, depth, false)
    }
    fn expr_with_definition(
        &mut self,
        f: usize,
        d: &Datum,
        tail: bool,
        depth: usize,
        definition: bool,
    ) -> Result<()> {
        if self.recursion >= self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Compiler recursion limit exceeded",
            ));
        }
        self.recursion += 1;
        let previous = self.location.clone();
        if let Ok(datum) = d.runtime() {
            if let Some(candidates) = self.locations.get(&datum.write()) {
                self.location = candidates
                    .iter()
                    .find(|span| {
                        previous.as_ref().is_none_or(|parent| {
                            span.name == parent.name
                                && span.start_byte >= parent.start_byte
                                && span.end_byte <= parent.end_byte
                        })
                    })
                    .or_else(|| candidates.first())
                    .cloned();
            }
        }
        let result = self.expr_inner(f, d, tail, depth, definition);
        let result = result.map_err(|error| {
            if error.span.is_none() {
                self.location
                    .clone()
                    .map_or(error.clone(), |span| error.with_span(span))
            } else {
                error
            }
        });
        self.location = previous;
        self.recursion -= 1;
        result
    }
    fn compile_do(&mut self, f: usize, args: &[Datum], tail: bool, depth: usize) -> Result<()> {
        if args.len() < 2 {
            return Err(error("do requires bindings and termination clause"));
        }
        let bindings = args[0].proper()?;
        let test = args[1].proper()?;
        if test.is_empty() {
            return Err(error("do termination clause is empty"));
        }
        let name = self.fresh();
        let mut initial = Vec::new();
        let mut steps = vec![s(&name)];
        let mut names = BTreeSet::new();
        for binding in bindings {
            let binding = binding.proper()?;
            if !(2..=3).contains(&binding.len()) {
                return Err(error("Invalid do binding"));
            }
            let n = symbol(&binding[0])?;
            if !names.insert(n) {
                return Err(error("Duplicate do binding"));
            }
            initial.push(list(binding[..2].to_vec()));
            steps.push(binding.get(2).unwrap_or(&binding[0]).clone());
        }
        let mut success = vec![core_form("begin")];
        success.extend_from_slice(&test[1..]);
        let mut repeat = vec![core_form("begin")];
        repeat.extend_from_slice(&args[2..]);
        repeat.push(list(steps));
        let body = list(vec![
            core_form("if"),
            test[0].clone(),
            if test.len() == 1 {
                Datum::Unspecified
            } else {
                list(success)
            },
            list(repeat),
        ]);
        let expanded = list(vec![core_form("let"), s(&name), list(initial), body]);
        self.expr(f, &expanded, tail, depth + 1)?;
        Ok(())
    }
    fn compile_lambda(
        &mut self,
        f: usize,
        args: &[Datum],
        _tail: bool,
        _depth: usize,
    ) -> Result<()> {
        if args.len() < 2 {
            return Err(error("lambda requires formals and body"));
        }
        let mut params = Vec::new();
        let rest = match &args[0] {
            d if d.as_symbol().is_some() => Some(symbol(d)?),
            Datum::List(xs, rest) => {
                for x in xs {
                    params.push(symbol(x)?);
                }
                rest.as_deref().map(symbol).transpose()?
            }
            _ => return Err(error("Invalid lambda formals")),
        };
        let mut scope = BTreeSet::new();
        for name in params.iter().chain(rest.iter()) {
            if !scope.insert(name.clone()) {
                return Err(error("Duplicate lambda formal"));
            }
        }
        let id = self.functions.len();
        self.functions.push(Function {
            params,
            rest,
            ..Function::default()
        });
        self.push_scope(scope);
        self.functions[id].params = self.functions[id]
            .params
            .iter()
            .map(|name| self.slot(name))
            .collect();
        self.functions[id].rest = self.functions[id].rest.as_ref().map(|name| self.slot(name));
        let result = self.body(id, &args[1..], true);
        self.pop_scope();
        result?;
        self.emit(id, Op::Return)?;
        self.emit(f, Op::Closure(id))?;
        Ok(())
    }
    fn compile_values(
        &mut self,
        f: usize,
        args: &[Datum],
        tail: bool,
        depth: usize,
        keyword: Option<String>,
    ) -> Result<()> {
        if args.len() < 2 {
            return Err(error("Values binding requires bindings and body"));
        }
        let bindings = args[0].proper()?;
        if bindings.len().saturating_add(depth) > self.limits.syntax_depth
            && keyword.as_deref() == Some("let*-values")
        {
            return Err(Error::new(
                ErrorKind::Resource,
                "Sequential values binding depth exceeded",
            ));
        }
        if keyword.as_deref() == Some("let*-values") && !bindings.is_empty() {
            let mut inner = vec![core_form("let*-values"), list(bindings[1..].to_vec())];
            inner.extend_from_slice(&args[1..]);
            let outer = list(vec![
                core_form("let-values"),
                list(vec![bindings[0].clone()]),
                list(inner),
            ]);
            self.expr(f, &outer, tail, depth + 1)?;
        } else {
            let mut scope = BTreeSet::new();
            let mut groups = Vec::new();
            for binding in bindings {
                let binding = binding.proper()?;
                if binding.len() != 2 {
                    return Err(error("Invalid values binding"));
                }
                let mut names = Vec::new();
                let rest = match &binding[0] {
                    d if d.as_symbol().is_some() => Some(symbol(d)?),
                    Datum::List(xs, rest) => {
                        for x in xs {
                            names.push(symbol(x)?);
                        }
                        rest.as_deref().map(symbol).transpose()?
                    }
                    _ => return Err(error("Invalid values formals")),
                };
                for name in names.iter().chain(rest.iter()) {
                    if !scope.insert(name.clone()) {
                        return Err(error("Duplicate values binding"));
                    }
                }
                self.expr(f, &binding[1], false, depth + 1)?;
                groups.push((names, rest));
            }
            let id = self.functions.len();
            self.functions.push(Function::default());
            self.push_scope(scope);
            for (names, rest) in &mut groups {
                for name in names {
                    *name = self.slot(name);
                }
                if let Some(name) = rest {
                    *name = self.slot(name);
                }
            }
            let result = self.body(id, &args[1..], true);
            self.pop_scope();
            result?;
            self.emit(id, Op::Return)?;
            self.emit(
                f,
                Op::BindValues {
                    function: id,
                    groups,
                    tail,
                },
            )?;
        }
        Ok(())
    }
    fn compile_cond(
        &mut self,
        f: usize,
        args: &[Datum],
        tail: bool,
        depth: usize,
        _keyword: Option<String>,
    ) -> Result<()> {
        let mut ends = Vec::new();
        let mut has_else = false;
        for (i, clause) in args.iter().enumerate() {
            let clause = clause.proper()?;
            if clause.is_empty() {
                return Err(error("Empty cond clause"));
            }
            let is_else = self.keyword(&clause[0]).as_deref() == Some("else");
            if clause.get(1).and_then(|x| self.keyword(x)).as_deref() == Some("=>")
                && (is_else || clause.len() != 3)
            {
                return Err(error("Invalid cond recipient clause"));
            }
            if is_else {
                if i + 1 != args.len() || clause.len() < 2 {
                    return Err(error("Invalid cond else clause"));
                }
                has_else = true;
            } else {
                self.expr(f, &clause[0], false, depth + 1)?;
                self.emit(f, Op::Dup)?;
            }
            let failed = if is_else {
                None
            } else {
                Some(self.emit(f, Op::JumpFalse(0))?)
            };
            if !is_else && clause.len() == 3 && self.keyword(&clause[1]).as_deref() == Some("=>") {
                self.expr(f, &clause[2], false, depth + 1)?;
                self.emit(f, Op::Swap)?;
                self.emit(f, Op::Call(1, tail))?;
            } else if clause.len() > 1 {
                if !is_else {
                    self.emit(f, Op::Pop)?;
                }
                let mut body = vec![core_form("begin")];
                body.extend_from_slice(&clause[1..]);
                self.expr(f, &list(body), tail, depth + 1)?;
            }
            ends.push(self.emit(f, Op::Jump(0))?);
            if let Some(at) = failed {
                self.patch(f, at, self.functions[f].code.len());
                self.emit(f, Op::Pop)?;
            }
        }
        if !has_else {
            self.emit(f, Op::Constant(RuntimeDatum::Unspecified))?;
        }
        for at in ends {
            self.patch(f, at, self.functions[f].code.len());
        }
        Ok(())
    }
    fn compile_case(
        &mut self,
        f: usize,
        args: &[Datum],
        tail: bool,
        depth: usize,
        _keyword: Option<String>,
    ) -> Result<()> {
        if args.is_empty() {
            return Err(error("case requires key"));
        }
        self.expr(f, &args[0], false, depth + 1)?;
        let mut ends = Vec::new();
        let mut has_else = false;
        for (i, clause) in args[1..].iter().enumerate() {
            let clause = clause.proper()?;
            if clause.len() < 2 {
                return Err(error("case clause requires body"));
            }
            let is_else = self.keyword(&clause[0]).as_deref() == Some("else");
            let failed = if is_else {
                if i + 2 != args.len() {
                    return Err(error("case else must be last"));
                }
                has_else = true;
                None
            } else {
                let datums = clause[0]
                    .proper()?
                    .iter()
                    .map(Datum::runtime)
                    .collect::<Result<Vec<_>>>()?;
                self.emit(f, Op::Dup)?;
                self.emit(f, Op::CaseMatch(datums))?;
                Some(self.emit(f, Op::JumpFalse(0))?)
            };
            self.emit(f, Op::Pop)?;
            let mut body = vec![core_form("begin")];
            body.extend_from_slice(&clause[1..]);
            self.expr(f, &list(body), tail, depth + 1)?;
            ends.push(self.emit(f, Op::Jump(0))?);
            if let Some(at) = failed {
                self.patch(f, at, self.functions[f].code.len());
            }
        }
        if !has_else {
            self.emit(f, Op::Pop)?;
            self.emit(f, Op::Constant(RuntimeDatum::Unspecified))?;
        }
        for at in ends {
            self.patch(f, at, self.functions[f].code.len());
        }
        Ok(())
    }
    fn compile_bindings(
        &mut self,
        f: usize,
        args: &[Datum],
        tail: bool,
        depth: usize,
        keyword: Option<String>,
    ) -> Result<()> {
        let kind = keyword.unwrap();
        if args.len() < 2 {
            return Err(error("Binding form requires bindings and body"));
        }
        if kind == "let" && args[0].as_symbol().is_some() {
            if args.len() < 3 {
                return Err(error("Named let requires body"));
            }
            let name = symbol(&args[0])?;
            let bindings = args[1].proper()?;
            let (mut names, mut vals) = (Vec::new(), Vec::new());
            for b in bindings {
                let b = b.proper()?;
                if b.len() != 2 {
                    return Err(error("Invalid let binding"));
                }
                names.push(b[0].clone());
                vals.push(b[1].clone());
            }
            let mut lambda = vec![core_form("lambda"), list(names)];
            lambda.extend_from_slice(&args[2..]);
            let mut call = vec![s(&name)];
            call.extend(vals);
            // Initializers run outside the recursive name's scope.
            let thunk = list(vec![
                core_form("letrec"),
                list(vec![list(vec![s(&name), list(lambda)])]),
                s(&name),
            ]);
            call[0] = thunk;
            self.expr(f, &list(call), tail, depth + 1)?;
        } else {
            let bindings = args[0].proper()?;
            let (mut names, mut vals) = (Vec::new(), Vec::new());
            let mut unique = BTreeSet::new();
            for b in bindings {
                let b = b.proper()?;
                if b.len() != 2 {
                    return Err(error("Invalid let binding"));
                }
                let name = symbol(&b[0])?;
                if kind != "let*" && !unique.insert(name.clone()) {
                    return Err(error("Duplicate binding"));
                }
                names.push(name);
                vals.push(b[1].clone());
            }
            if kind == "let" {
                let mut lambda = vec![
                    core_form("lambda"),
                    list(names.iter().map(|n| s(n)).collect()),
                ];
                lambda.extend_from_slice(&args[1..]);
                let mut call = vec![list(lambda)];
                call.extend(vals);
                self.expr(f, &list(call), tail, depth + 1)?;
            } else if kind == "let*" {
                if names.len().saturating_add(depth) > self.limits.syntax_depth {
                    return Err(Error::new(
                        ErrorKind::Resource,
                        "Sequential binding expansion depth exceeded",
                    ));
                }
                let mut body = list({
                    let mut b = vec![core_form("let"), list(Vec::new())];
                    b.extend_from_slice(&args[1..]);
                    b
                });
                for (n, v) in names.into_iter().zip(vals).rev() {
                    body = list(vec![
                        core_form("let"),
                        list(vec![list(vec![s(&n), v])]),
                        body,
                    ]);
                }
                self.expr(f, &body, tail, depth + 1)?;
            } else {
                let id = self.functions.len();
                self.functions.push(Function::default());
                self.push_scope(names.iter().cloned().collect());
                for name in &names {
                    self.emit(id, Op::Declare(self.slot(name)))?;
                }
                if kind == "letrec*" {
                    for (name, val) in names.iter().zip(&vals) {
                        self.expr(id, val, false, depth + 1)?;
                        self.emit(id, Op::Initialize(self.slot(name)))?;
                        self.emit(id, Op::Pop)?;
                    }
                } else {
                    for val in &vals {
                        self.expr(id, val, false, depth + 1)?;
                    }
                    for name in names.iter().rev() {
                        self.emit(id, Op::Initialize(self.slot(name)))?;
                        self.emit(id, Op::Pop)?;
                    }
                }
                self.body(id, &args[1..], true)?;
                self.emit(id, Op::Return)?;
                self.pop_scope();
                self.emit(f, Op::Closure(id))?;
                self.emit(f, Op::Call(0, tail))?;
            }
        }
        Ok(())
    }
    fn compile_guard(
        &mut self,
        f: usize,
        args: &[Datum],
        tail: bool,
        depth: usize,
        _keyword: Option<String>,
    ) -> Result<()> {
        if args.len() < 2 {
            return Err(error("guard requires a condition binding and body"));
        }
        let spec = args[0].proper()?;
        if spec.is_empty() {
            return Err(error("guard requires a condition variable"));
        }
        symbol(&spec[0])?;
        let escape = s(&self.fresh());
        let resume = s(&self.fresh());
        let condition = s(&self.fresh());
        let results = s(&self.fresh());
        let lambda = |formals: Datum, body: Vec<Datum>| {
            let mut xs = vec![core_form("lambda"), formals];
            xs.extend(body);
            list(xs)
        };
        let thunk = |body: Datum| lambda(list(vec![]), vec![body]);
        let reraise = Self::intrinsic("raise-continuable", vec![condition.clone()]);
        let fallback = list(vec![resume.clone(), thunk(reraise)]);
        let mut clauses = spec[1..].to_vec();
        let has_else = clauses
            .last()
            .map(|clause| {
                clause
                    .proper()
                    .map(|p| p.first().and_then(|h| self.keyword(h)).as_deref() == Some("else"))
            })
            .transpose()?
            .unwrap_or(false);
        if !has_else {
            clauses.push(list(vec![core_form("else"), fallback]));
        }
        let mut dispatch = vec![core_form("cond")];
        dispatch.extend(clauses);
        let dispatch = list(vec![
            lambda(list(vec![spec[0].clone()]), vec![list(dispatch)]),
            condition.clone(),
        ]);
        let jump = list(vec![escape.clone(), thunk(dispatch)]);
        let handler_result =
            Self::intrinsic("call/cc", vec![lambda(list(vec![resume]), vec![jump])]);
        let handler = lambda(list(vec![condition]), vec![list(vec![handler_result])]);
        let apply_values =
            Self::intrinsic("apply", vec![Datum::Builtin("values"), results.clone()]);
        let success = lambda(
            results,
            vec![list(vec![escape.clone(), thunk(apply_values)])],
        );
        let body = Self::intrinsic(
            "call-with-values",
            vec![lambda(list(vec![]), args[1..].to_vec()), success],
        );
        let handle = Self::intrinsic("with-exception-handler", vec![handler, thunk(body)]);
        let protect = Self::intrinsic("call/cc", vec![lambda(list(vec![escape]), vec![handle])]);
        self.expr(f, &list(vec![protect]), tail, depth + 1)?;
        Ok(())
    }
    fn expr_inner(
        &mut self,
        f: usize,
        d: &Datum,
        tail: bool,
        depth: usize,
        definition: bool,
    ) -> Result<()> {
        if depth > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Expansion depth limit exceeded",
            ));
        }
        if let Some(expanded) = self.expand_head(d)? {
            return self.expr_with_definition(f, &expanded, tail, depth + 1, definition);
        }
        match d {
            Datum::PatternBody(body) => {
                let bindings = body
                    .variables
                    .iter()
                    .map(|(name, dimension)| (name.clone(), (self.slot(name), *dimension)))
                    .collect();
                self.pattern_scopes.push(bindings);
                let result = self.expr(f, &body.expression, tail, depth + 1);
                self.pattern_scopes.pop();
                result
            }
            Datum::RecordSetup(setup) => self.compile_record_setup(f, setup, depth, definition),
            Datum::List(xs, dotted) => {
                if dotted.is_some() || xs.is_empty() {
                    return Err(error("Invalid application"));
                }
                let keyword = self.keyword(&xs[0]);
                let args = &xs[1..];
                match keyword.as_deref() {
                    Some("if") => self.compile_if(f, args, tail, depth),
                    Some("begin") => self.compile_begin(f, args, tail, depth),
                    Some("lambda") => self.compile_lambda(f, args, tail, depth),
                    Some("do") => self.compile_do(f, args, tail, depth),
                    Some("cond") => self.compile_cond(f, args, tail, depth, keyword),
                    Some("case") => self.compile_case(f, args, tail, depth, keyword),
                    Some("guard") => self.compile_guard(f, args, tail, depth, keyword),
                    Some("let" | "let*" | "letrec" | "letrec*") => {
                        self.compile_bindings(f, args, tail, depth, keyword)
                    }
                    Some("let-values" | "let*-values") => {
                        self.compile_values(f, args, tail, depth, keyword)
                    }
                    Some("let-syntax" | "letrec-syntax") => self.local_syntax(
                        f,
                        args,
                        keyword.as_deref() == Some("letrec-syntax"),
                        tail,
                        depth,
                    ),
                    _ => self.compile_other(f, xs, tail, depth, definition, keyword),
                }
            }
            _ => self.compile_atom(f, d),
        }
    }
    fn compile_record_setup(
        &mut self,
        f: usize,
        setup: &RecordSetup,
        depth: usize,
        definition: bool,
    ) -> Result<()> {
        if !definition {
            return Err(error("Record definition outside body"));
        }
        self.expr(f, &setup.type_expression, false, depth + 1)?;
        self.emit(
            f,
            if self.scopes.is_empty() {
                Op::Define(self.slot(&setup.rtd))
            } else {
                Op::Initialize(self.slot(&setup.rtd))
            },
        )?;
        self.emit(f, Op::Pop)?;
        self.expr(f, &setup.constructor_expression, false, depth + 1)?;
        self.emit(
            f,
            if self.scopes.is_empty() {
                Op::Define(self.slot(&setup.rcd))
            } else {
                Op::Initialize(self.slot(&setup.rcd))
            },
        )?;
        let rtd = self.slot(&setup.rtd);
        let rcd = self.slot(&setup.rcd);
        self.record_scopes
            .last_mut()
            .unwrap()
            .insert(setup.name.clone(), (rtd, rcd));
        Ok(())
    }
    fn compile_atom(&mut self, f: usize, d: &Datum) -> Result<()> {
        if d.as_symbol()
            .is_some_and(|name| self.pattern_binding(name).is_some())
        {
            return Err(error("Pattern variable used outside syntax template"));
        }
        if matches!(d, Datum::Vector(_)) {
            return Err(error("Vector datum requires quote in expression context"));
        }
        self.emit(
            f,
            match d {
                Datum::Builtin(name) => Op::Builtin(name),
                Datum::SyntaxPlan(plan) => Op::SyntaxPlan(plan.clone()),
                Datum::Symbol(n) => self.reference(n)?,
                Datum::Identifier(id) => {
                    if self
                        .scopes
                        .iter()
                        .rev()
                        .any(|scope| scope.contains_key(&id.key))
                    {
                        Op::Load(self.slot(&id.key))
                    } else {
                        match &id.binding {
                            IdentifierBinding::Runtime(slot) if slot.starts_with("\0native:") => {
                                Op::NativeHost(
                                    slot[8..]
                                        .parse()
                                        .map_err(|_| error("Invalid native binding"))?,
                                )
                            }
                            IdentifierBinding::Runtime(slot) => Op::Load(slot.clone()),
                            IdentifierBinding::Standard(name) => Op::Standard(name.clone()),
                            IdentifierBinding::Unbound(name) if self.imports.is_none() => {
                                Op::Load(name.clone())
                            }
                            _ => return Err(error("Identifier is not a runtime binding")),
                        }
                    }
                }
                _ => Op::Constant(d.runtime()?),
            },
        )?;
        Ok(())
    }
    fn compile_if(&mut self, f: usize, args: &[Datum], tail: bool, depth: usize) -> Result<()> {
        if !(2..=3).contains(&args.len()) {
            return Err(error("if needs two or three operands"));
        }
        self.expr(f, &args[0], false, depth + 1)?;
        let jf = self.emit(f, Op::JumpFalse(0))?;
        self.expr(f, &args[1], tail, depth + 1)?;
        let end = self.emit(f, Op::Jump(0))?;
        self.patch(f, jf, self.functions[f].code.len());
        self.expr(
            f,
            args.get(2).unwrap_or(&Datum::Unspecified),
            tail,
            depth + 1,
        )?;
        self.patch(f, end, self.functions[f].code.len());
        Ok(())
    }
    fn compile_begin(&mut self, f: usize, args: &[Datum], tail: bool, depth: usize) -> Result<()> {
        if args.is_empty() {
            return Err(error("Empty begin in expression context"));
        }
        for (i, x) in args.iter().enumerate() {
            self.expr(f, x, tail && i + 1 == args.len(), depth + 1)?;
            if i + 1 < args.len() {
                self.emit(f, Op::Pop)?;
            }
        }
        Ok(())
    }
    fn compile_other(
        &mut self,
        f: usize,
        xs: &[Datum],
        tail: bool,
        depth: usize,
        definition: bool,
        keyword: Option<String>,
    ) -> Result<()> {
        let args = &xs[1..];
        match keyword.as_deref() {
            Some("delay") => {
                if args.len() != 1 {
                    return Err(error("delay requires one expression"));
                }
                let thunk = list(vec![core_form("lambda"), list(vec![]), args[0].clone()]);
                let expanded = Self::intrinsic("%make-promise", vec![thunk]);
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("buffer-mode" | "eol-style" | "error-handling-mode") => {
                let valid: &[&str] = match keyword.as_deref().unwrap() {
                    "buffer-mode" => &["none", "line", "block"],
                    "eol-style" => &["none", "lf", "cr", "crlf", "nel", "crnel", "ls"],
                    _ => &["ignore", "raise", "replace"],
                };
                if args.len() != 1 || !args[0].as_symbol().is_some_and(|s| valid.contains(&s)) {
                    return Err(error("Invalid port option syntax"));
                }
                self.emit(
                    f,
                    Op::Constant(RuntimeDatum::symbol(args[0].as_symbol().unwrap())),
                )?;
            }
            Some("file-options") => {
                if args.iter().any(|x| {
                    !matches!(x.as_symbol(), Some("no-create" | "no-fail" | "no-truncate"))
                }) {
                    return Err(Error::new(ErrorKind::Syntax, "Invalid file option"));
                }
                let quoted = list(vec![core_form("quote"), list(args.to_vec())]);
                self.expr(
                    f,
                    &Self::intrinsic("%file-options", vec![quoted]),
                    tail,
                    depth + 1,
                )?;
            }
            Some("endianness") => {
                if args.len() != 1 || !matches!(args[0].as_symbol(), Some("little" | "big")) {
                    return Err(error("Invalid endianness syntax"));
                }
                self.emit(
                    f,
                    Op::Constant(RuntimeDatum::symbol(args[0].as_symbol().unwrap())),
                )?;
            }
            Some("record-type-descriptor" | "record-constructor-descriptor") => {
                if args.len() != 1 {
                    return Err(error("Expected syntactic record name"));
                }
                let (rtd, rcd) = self.record_binding(&symbol(&args[0])?)?;
                if keyword.as_deref() == Some("record-type-descriptor") {
                    self.emit(f, Op::Load(rtd))?;
                } else if !rcd.is_empty() {
                    self.emit(f, Op::Load(rcd))?;
                } else {
                    self.expr(
                        f,
                        &Self::intrinsic(
                            "make-record-constructor-descriptor",
                            vec![s(&rtd), Datum::Boolean(false), Datum::Boolean(false)],
                        ),
                        tail,
                        depth + 1,
                    )?;
                }
            }
            Some("quote") => {
                if args.len() != 1 {
                    return Err(error("quote needs one datum"));
                }
                self.emit(f, Op::Constant(args[0].runtime()?))?;
            }
            Some("syntax") => {
                if args.len() != 1 {
                    return Err(error("syntax requires one template"));
                }
                let expanded = self.syntax_template(&args[0])?;
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("syntax-case") => {
                let expanded = self.syntax_case(args)?;
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("with-syntax") => {
                let expanded = self.with_syntax(args)?;
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("quasisyntax") => {
                if args.len() != 1 {
                    return Err(error("quasisyntax requires one template"));
                }
                let expanded = self.quasisyntax(&args[0], 1, 0)?;
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("unsyntax" | "unsyntax-splicing") => {
                return Err(error("Unsyntax outside quasisyntax"));
            }
            Some("quasiquote") => {
                if args.len() != 1 {
                    return Err(error("quasiquote requires one operand"));
                }
                let expanded = self.qq(&args[0], 1, 0)?;
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("unquote" | "unquote-splicing") => {
                return Err(error("Unquote outside quasiquote"));
            }
            Some("assert") => {
                if args.len() != 1 {
                    return Err(error("assert requires one operand"));
                }
                let failure = Self::intrinsic(
                    "assertion-violation",
                    vec![
                        Datum::Constant(RuntimeDatum::symbol("assert")),
                        Datum::Literal(RuntimeDatum::String("Assertion failed".into())),
                    ],
                );
                let expanded = list(vec![
                    core_form("if"),
                    args[0].clone(),
                    Datum::Unspecified,
                    failure,
                ]);
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("define") => {
                if !definition {
                    return Err(error("Definition is not allowed in expression context"));
                }
                let (name, rhs) = self.definition(args)?;
                self.expr(f, &rhs, false, depth + 1)?;
                self.emit(
                    f,
                    if self.scopes.is_empty() {
                        Op::Define(self.slot(&name))
                    } else {
                        Op::Initialize(self.slot(&name))
                    },
                )?;
            }
            Some("set!") => {
                if args.len() != 2 {
                    return Err(error("set! requires identifier and value"));
                }
                let name = symbol(&args[0])?;
                if self.pattern_binding(&name).is_some() {
                    return Err(error("Cannot assign a pattern variable"));
                }
                if !self
                    .scopes
                    .iter()
                    .rev()
                    .any(|scope| scope.contains_key(&name))
                    && self
                        .imports
                        .as_ref()
                        .is_some_and(|imports| imports.contains_key(&name))
                {
                    return Err(error("Cannot assign imported binding"));
                }
                self.expr(f, &args[1], false, depth + 1)?;
                let slot = if let Datum::Identifier(id) = &args[0] {
                    if self.scopes.iter().any(|scope| scope.contains_key(&id.key)) {
                        self.slot(&name)
                    } else if let IdentifierBinding::Runtime(slot) = &id.binding {
                        slot.clone()
                    } else {
                        self.slot(&name)
                    }
                } else {
                    self.slot(&name)
                };
                self.emit(f, Op::Set(slot))?;
            }
            Some("case-lambda") => {
                for clause in args {
                    let clause = clause.proper()?;
                    let mut lambda = vec![core_form("lambda")];
                    lambda.extend_from_slice(clause);
                    self.expr(f, &list(lambda), false, depth + 1)?;
                }
                self.emit(f, Op::CaseLambda(args.len()))?;
            }
            Some("and" | "or") => {
                let and = keyword.as_deref() == Some("and");
                if args.is_empty() {
                    self.emit(f, Op::Constant(RuntimeDatum::Boolean(and)))?;
                } else {
                    let mut ends = Vec::new();
                    for (i, x) in args.iter().enumerate() {
                        self.expr(f, x, tail && i + 1 == args.len(), depth + 1)?;
                        if i + 1 < args.len() {
                            // Keep the tested value for the short-circuit result.
                            self.emit(f, Op::Dup)?;
                            let jf = self.emit(f, Op::JumpFalse(0))?;
                            if and {
                                self.emit(f, Op::Pop)?;
                                ends.push(jf);
                            } else {
                                let done = self.emit(f, Op::Jump(0))?;
                                ends.push(done);
                                self.patch(f, jf, self.functions[f].code.len());
                                self.emit(f, Op::Pop)?;
                            }
                        }
                    }
                    for at in ends {
                        self.patch(f, at, self.functions[f].code.len());
                    }
                }
            }
            Some("when" | "unless") => {
                if args.is_empty() {
                    return Err(error("Conditional body missing"));
                }
                let mut body = vec![core_form("begin")];
                body.extend_from_slice(&args[1..]);
                let body = if args.len() == 1 {
                    Datum::Unspecified
                } else {
                    list(body)
                };
                let expanded = if keyword.as_deref() == Some("when") {
                    list(vec![
                        core_form("if"),
                        args[0].clone(),
                        body,
                        Datum::Unspecified,
                    ])
                } else {
                    list(vec![
                        core_form("if"),
                        args[0].clone(),
                        Datum::Unspecified,
                        body,
                    ])
                };
                self.expr(f, &expanded, tail, depth + 1)?;
            }
            Some("import") => {
                if f != 0 || !definition {
                    return Err(error("Import declaration outside program body"));
                }
                self.emit(f, Op::Constant(RuntimeDatum::Unspecified))?;
            }
            Some("syntax-rules" | "identifier-syntax") if self.transformer_depth > 0 => {
                let transformer = syntax_rules::Transformer::parse(self, &list(xs.to_vec()))?;
                self.emit(
                    f,
                    Op::SyntaxPlan(Box::new(crate::syntax::Plan::Derived(Box::new(
                        transformer,
                    )))),
                )?;
            }
            Some("define-syntax" | "syntax-rules" | "library") => {
                return Err(Error::new(
                    ErrorKind::Unsupported,
                    "Syntax is tracked but not implemented yet",
                ));
            }
            _ => {
                for x in xs {
                    self.expr(f, x, false, depth + 1)?;
                }
                self.emit(f, Op::Call(args.len(), tail))?;
            }
        }
        Ok(())
    }
}
