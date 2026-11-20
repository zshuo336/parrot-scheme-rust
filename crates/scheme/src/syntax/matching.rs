use super::*;
use alloc::rc::Rc;

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    #[test]
    fn pattern_matching_and_template_rendering_poll_evaluation_cancellation() {
        let mut vm = Vm::default();
        let pattern = Pattern::Variable("x".into());
        let template = Template::Constant(Box::new(Wrapped {
            datum: Datum::Symbol("x".into()),
            context: Context::default(),
        }));
        let token = vm.cancellation.clone();
        token.cancel();
        assert_eq!(
            matches(
                &mut vm,
                &pattern,
                &Value::Symbol("x".into()),
                &mut Captures::new(),
                0
            )
            .unwrap_err()
            .kind,
            ErrorKind::Cancelled
        );
        assert_eq!(
            render(&mut vm, &template, &[], &mut Vec::new(), 0)
                .unwrap_err()
                .kind,
            ErrorKind::Cancelled
        );
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Pattern {
    Any,
    Variable(String),
    Literal(Box<Wrapped>),
    Constant(crate::Datum),
    List(Vec<(Pattern, bool)>, Option<Box<Pattern>>),
    Vector(Vec<(Pattern, bool)>),
}
#[derive(Clone, Debug)]
pub(crate) enum Template {
    Constant(Box<Wrapped>),
    Variable { index: usize, dimension: usize },
    List(Vec<(Template, usize)>, Option<Box<Template>>),
    Vector(Vec<(Template, usize)>),
}
#[derive(Clone, Debug)]
pub(crate) enum Plan {
    Pattern {
        pattern: Pattern,
        variables: Vec<String>,
    },
    Template(Template),
    Derived(Box<crate::compiler::syntax_rules::Transformer>),
}
impl Template {
    pub fn dynamic(&self) -> bool {
        !matches!(self, Self::Constant(_))
    }
    pub fn drives(&self, depth: usize) -> bool {
        match self {
            Self::Variable { dimension, .. } => *dimension > depth,
            Self::List(items, tail) => {
                items.iter().any(|(t, _)| t.drives(depth))
                    || tail.as_ref().is_some_and(|t| t.drives(depth))
            }
            Self::Vector(items) => items.iter().any(|(t, _)| t.drives(depth)),
            _ => false,
        }
    }
    pub fn constant_datum(&self) -> Datum {
        if let Self::Constant(s) = self {
            s.datum.clone()
        } else {
            unreachable!("static template invariant")
        }
    }
    fn visit(&mut self, f: &mut impl FnMut(&mut Wrapped)) {
        match self {
            Self::Constant(s) => f(s),
            Self::List(items, tail) => {
                for (t, _) in items {
                    t.visit(f);
                }
                if let Some(t) = tail {
                    t.visit(f);
                }
            }
            Self::Vector(items) => {
                for (t, _) in items {
                    t.visit(f);
                }
            }
            _ => {}
        }
    }
    fn roots(&self, out: &mut Vec<Value>) {
        match self {
            Self::Constant(s) => s.roots(out),
            Self::List(items, tail) => {
                for (t, _) in items {
                    t.roots(out);
                }
                if let Some(t) = tail {
                    t.roots(out);
                }
            }
            Self::Vector(items) => {
                for (t, _) in items {
                    t.roots(out);
                }
            }
            _ => {}
        }
    }
}
impl Pattern {
    fn visit(&mut self, f: &mut impl FnMut(&mut Wrapped)) {
        match self {
            Self::Literal(s) => f(s),
            Self::List(items, tail) => {
                for (p, _) in items {
                    p.visit(f);
                }
                if let Some(p) = tail {
                    p.visit(f);
                }
            }
            Self::Vector(items) => {
                for (p, _) in items {
                    p.visit(f);
                }
            }
            _ => {}
        }
    }
    fn variables(&self, out: &mut Vec<String>) {
        match self {
            Self::Variable(name) => out.push(name.clone()),
            Self::List(items, tail) => {
                for (p, _) in items {
                    p.variables(out);
                }
                if let Some(p) = tail {
                    p.variables(out);
                }
            }
            Self::Vector(items) => {
                for (p, _) in items {
                    p.variables(out);
                }
            }
            _ => {}
        }
    }
    fn roots(&self, out: &mut Vec<Value>) {
        match self {
            Self::Literal(s) => s.roots(out),
            Self::List(items, tail) => {
                for (p, _) in items {
                    p.roots(out);
                }
                if let Some(p) = tail {
                    p.roots(out);
                }
            }
            Self::Vector(items) => {
                for (p, _) in items {
                    p.roots(out);
                }
            }
            _ => {}
        }
    }
}
impl Plan {
    pub fn stamp(&mut self, epoch: usize) {
        let mut stamp = |s: &mut Wrapped| {
            if s.context.epoch == 0 {
                s.context.epoch = epoch + 1;
            }
        };
        match self {
            Self::Pattern { pattern, .. } => pattern.visit(&mut stamp),
            Self::Template(t) => t.visit(&mut stamp),
            Self::Derived(_) => {}
        }
    }
    pub fn bytes(&self) -> usize {
        // 编译计划的结构也纳入受管堆估算，不能按一个句柄计费。
        format!("{self:?}").len() + core::mem::size_of::<Self>()
    }
    pub fn roots(&self, out: &mut Vec<Value>) {
        match self {
            Self::Pattern { pattern, .. } => pattern.roots(out),
            Self::Template(t) => t.roots(out),
            Self::Derived(t) => t.roots(out),
        }
    }
}
#[derive(Clone)]
enum Capture {
    One(Value),
    Many(Vec<Capture>),
}
type Captures = BTreeMap<String, Capture>;
#[derive(Clone)]
enum Cursor {
    Value(Value),
    Wrapped(Rc<Wrapped>, usize),
    Items(Rc<Vec<Value>>, usize),
}
impl Cursor {
    fn materialize(&self, vm: &mut Vm) -> Result<Value> {
        match self {
            Self::Value(v) => Ok(v.clone()),
            Self::Wrapped(parent, index) => {
                let Datum::List(items, tail) = &parent.datum else {
                    return Err(Error::new(ErrorKind::State, "Invalid wrapped list cursor"));
                };
                if *index < items.len() {
                    vm.heap.alloc(Object::Syntax(Box::new(Wrapped {
                        datum: Datum::List(items[*index..].to_vec(), tail.clone()),
                        context: parent.context.clone(),
                    })))
                } else if let Some(tail) = tail {
                    child(vm, tail, parent)
                } else {
                    vm.heap.alloc(Object::Syntax(Box::new(Wrapped {
                        datum: Datum::List(Vec::new(), None),
                        context: parent.context.clone(),
                    })))
                }
            }
            Self::Items(items, index) => vm.list(&items[*index..], Value::Nil, true),
        }
    }
    fn uncons(&self, vm: &mut Vm, depth: usize) -> Result<Option<(Value, Self)>> {
        tick(vm, depth)?;
        match self {
            Self::Value(v) => match vm.heap.get(v).cloned() {
                Ok(Object::Pair(car, cdr, _)) => Ok(Some((car, Self::Value(cdr)))),
                Ok(Object::Syntax(s)) => match &s.datum {
                    Datum::List(..) => Self::Wrapped(Rc::new(*s), 0).uncons(vm, depth + 1),
                    Datum::Embedded(v) => Self::Value(v.clone()).uncons(vm, depth + 1),
                    _ => Ok(None),
                },
                _ => Ok(None),
            },
            Self::Wrapped(parent, index) => {
                let Datum::List(items, tail) = &parent.datum else {
                    return Err(Error::new(ErrorKind::State, "Invalid list syntax cursor"));
                };
                if let Some(d) = items.get(*index) {
                    Ok(Some((
                        child(vm, d, parent)?,
                        Self::Wrapped(parent.clone(), index + 1),
                    )))
                } else if let Some(tail) = tail {
                    Self::Value(child(vm, tail, parent)?).uncons(vm, depth + 1)
                } else {
                    Ok(None)
                }
            }
            Self::Items(items, index) => Ok(items
                .get(*index)
                .map(|v| (v.clone(), Self::Items(items.clone(), index + 1)))),
        }
    }
    fn empty(&self, vm: &mut Vm, depth: usize) -> Result<bool> {
        tick(vm, depth)?;
        match self {
            Self::Items(items, index) => Ok(*index == items.len()),
            Self::Wrapped(parent, index) => {
                let Datum::List(items, tail) = &parent.datum else {
                    return Ok(false);
                };
                if *index != items.len() {
                    return Ok(false);
                }
                match tail {
                    Some(d) => Self::Value(child(vm, d, parent)?).empty(vm, depth + 1),
                    None => Ok(true),
                }
            }
            Self::Value(v) if *v == Value::Nil => Ok(true),
            Self::Value(v) => match vm.heap.get(v).cloned() {
                Ok(Object::Syntax(s)) => match &s.datum {
                    Datum::List(..) => Self::Wrapped(Rc::new(*s), 0).empty(vm, depth + 1),
                    Datum::Embedded(v) => Self::Value(v.clone()).empty(vm, depth + 1),
                    _ => Ok(false),
                },
                _ => Ok(false),
            },
        }
    }
}
fn free(left: &Wrapped, right: &Wrapped) -> bool {
    let (Datum::Identifier(x), Datum::Identifier(y)) = (&left.datum, &right.datum) else {
        return false;
    };
    let local = |s: &Wrapped, id: &Identifier| matches!(&id.binding,IdentifierBinding::Runtime(slot) if s.context.local_slots.contains(slot));
    x.binding == y.binding
        && (!local(left, x) && !local(right, y) || left.context.epoch == right.context.epoch)
}
fn matches(
    vm: &mut Vm,
    p: &Pattern,
    v: &Value,
    captures: &mut Captures,
    depth: usize,
) -> Result<bool> {
    tick(vm, depth)?;
    match p {
        Pattern::Any => Ok(true),
        Pattern::Variable(name) => {
            captures.insert(name.clone(), Capture::One(v.clone()));
            Ok(true)
        }
        Pattern::Literal(literal) => Ok(identifier(vm, v).is_ok_and(|s| free(literal, &s))),
        Pattern::Constant(expected) => {
            let value = strip(vm, v, 0, &mut BTreeSet::new())?;
            match vm.export(&value, 0, &mut BTreeSet::new()) {
                Ok(actual) => Ok(actual == *expected),
                Err(e) if matches!(e.kind, ErrorKind::Resource | ErrorKind::Cancelled) => Err(e),
                Err(_) => Ok(false),
            }
        }
        Pattern::List(pattern, tail) => {
            let cursor = Cursor::Value(v.clone());
            if cursor.uncons(vm, depth + 1)?.is_none() && !cursor.empty(vm, depth + 1)? {
                return Ok(false);
            }
            sequence(vm, pattern, tail.as_deref(), cursor, captures, depth + 1)
        }
        Pattern::Vector(pattern) => {
            let items = match vm.heap.get(v).cloned() {
                Ok(Object::Vector(items, _)) => items,
                Ok(Object::Syntax(s)) => {
                    if let Datum::Vector(items) = &s.datum {
                        items
                            .iter()
                            .map(|d| child(vm, d, &s))
                            .collect::<Result<_>>()?
                    } else {
                        return Ok(false);
                    }
                }
                _ => return Ok(false),
            };
            sequence(
                vm,
                pattern,
                None,
                Cursor::Items(Rc::new(items), 0),
                captures,
                depth + 1,
            )
        }
    }
}
fn sequence(
    vm: &mut Vm,
    mut patterns: &[(Pattern, bool)],
    tail: Option<&Pattern>,
    mut cursor: Cursor,
    captures: &mut Captures,
    depth: usize,
) -> Result<bool> {
    tick(vm, depth)?;
    while let Some((p, repeat)) = patterns.first() {
        if !repeat {
            let Some((head, rest)) = cursor.uncons(vm, depth + 1)? else {
                return Ok(false);
            };
            if !matches(vm, p, &head, captures, depth + 1)? {
                return Ok(false);
            }
            cursor = rest;
            patterns = &patterns[1..];
            continue;
        }
        let mut values = Vec::new();
        let mut positions = vec![cursor.clone()];
        let mut seen = BTreeSet::new();
        loop {
            if let Cursor::Value(Value::Object(id)) = &cursor {
                if !seen.insert(*id) {
                    return Err(assertion("Cyclic syntax-case input"));
                }
            }
            let Some((head, rest)) = cursor.uncons(vm, depth + 1)? else {
                break;
            };
            values.push(head);
            positions.push(rest.clone());
            cursor = rest;
        }
        let mut names = Vec::new();
        p.variables(&mut names);
        for count in (0..=values.len()).rev() {
            let mut many: BTreeMap<String, Vec<Capture>> =
                names.iter().map(|n| (n.clone(), Vec::new())).collect();
            let mut matched = true;
            for value in &values[..count] {
                let mut one = Captures::new();
                if !matches(vm, p, value, &mut one, depth + 1)? {
                    matched = false;
                    break;
                }
                for name in &names {
                    many.get_mut(name).expect("pattern variable").push(
                        one.remove(name).ok_or_else(|| {
                            Error::new(ErrorKind::State, "Missing syntax capture")
                        })?,
                    );
                }
            }
            if !matched {
                continue;
            }
            let mut candidate = captures.clone();
            for (name, items) in many {
                candidate.insert(name, Capture::Many(items));
            }
            if sequence(
                vm,
                &patterns[1..],
                tail,
                positions[count].clone(),
                &mut candidate,
                depth + 1,
            )? {
                *captures = candidate;
                return Ok(true);
            }
        }
        return Ok(false);
    }
    if let Some(p) = tail {
        let value = cursor.materialize(vm)?;
        matches(vm, p, &value, captures, depth + 1)
    } else {
        cursor.empty(vm, depth + 1)
    }
}
fn capture(vm: &mut Vm, c: &Capture, depth: usize) -> Result<Value> {
    tick(vm, depth)?;
    match c {
        Capture::One(v) => Ok(v.clone()),
        Capture::Many(items) => {
            let items = items
                .iter()
                .map(|c| capture(vm, c, depth + 1))
                .collect::<Result<Vec<_>>>()?;
            vm.list(&items, Value::Nil, true)
        }
    }
}
fn navigate(
    vm: &Vm,
    args: &[Value],
    index: usize,
    dimension: usize,
    path: &[usize],
) -> Result<Value> {
    let mut value = args
        .get(index)
        .cloned()
        .ok_or_else(|| Error::new(ErrorKind::State, "Missing template capture"))?;
    for &offset in path.iter().take(dimension) {
        value = vm.elements(&value)?.get(offset).cloned().ok_or_else(|| {
            Error::new(ErrorKind::Syntax, "Template repetition index out of bounds")
        })?;
    }
    Ok(value)
}
fn repeat_count(
    vm: &Vm,
    t: &Template,
    args: &[Value],
    path: &[usize],
    count: &mut Option<usize>,
) -> Result<()> {
    match t {
        Template::Variable { index, dimension } if *dimension > path.len() => {
            let value = navigate(vm, args, *index, *dimension, path)?;
            let size = vm.elements(&value)?.len();
            if count.is_some_and(|n| n != size) {
                return Err(Error::new(
                    ErrorKind::Syntax,
                    "Template repetition lengths differ",
                ));
            }
            *count = Some(size);
        }
        Template::List(items, tail) => {
            for (t, _) in items {
                repeat_count(vm, t, args, path, count)?;
            }
            if let Some(t) = tail {
                repeat_count(vm, t, args, path, count)?;
            }
        }
        Template::Vector(items) => {
            for (t, _) in items {
                repeat_count(vm, t, args, path, count)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn repeat(
    vm: &mut Vm,
    t: &Template,
    n: usize,
    args: &[Value],
    path: &mut Vec<usize>,
    out: &mut Vec<Value>,
    depth: usize,
) -> Result<()> {
    tick(vm, depth)?;
    if n == 0 {
        out.push(render(vm, t, args, path, depth + 1)?);
        return Ok(());
    }
    let mut count = None;
    repeat_count(vm, t, args, path, &mut count)?;
    let count = count.ok_or_else(|| {
        Error::new(
            ErrorKind::Syntax,
            "No repeated capture drives template ellipsis",
        )
    })?;
    for index in 0..count {
        path.push(index);
        repeat(vm, t, n - 1, args, path, out, depth + 1)?;
        path.pop();
        if out.len() > vm.limits.syntax_nodes {
            return Err(Error::new(
                ErrorKind::Resource,
                "Syntax template size exceeded",
            ));
        }
    }
    Ok(())
}
fn render(
    vm: &mut Vm,
    t: &Template,
    args: &[Value],
    path: &mut Vec<usize>,
    depth: usize,
) -> Result<Value> {
    tick(vm, depth)?;
    match t {
        Template::Variable { index, dimension } => navigate(vm, args, *index, *dimension, path),
        Template::Constant(s) => vm.heap.alloc(Object::Syntax(s.clone())),
        Template::List(items, tail) => {
            let mut out = Vec::new();
            for (t, n) in items {
                repeat(vm, t, *n, args, path, &mut out, depth + 1)?;
            }
            let tail = tail
                .as_deref()
                .map(|t| render(vm, t, args, path, depth + 1))
                .transpose()?
                .unwrap_or(Value::Nil);
            vm.list(&out, tail, true)
        }
        Template::Vector(items) => {
            let mut out = Vec::new();
            for (t, n) in items {
                repeat(vm, t, *n, args, path, &mut out, depth + 1)?;
            }
            vm.heap.alloc(Object::Vector(out, true))
        }
    }
}
pub(super) fn call(vm: &mut Vm, name: &str, a: Vec<Value>) -> Result<Action> {
    if a.is_empty() || name == "%syntax-match" && a.len() != 2 {
        return Err(Error::new(
            ErrorKind::Arity,
            "Syntax plan arguments mismatch",
        ));
    }
    let plan = match vm.heap.get(&a[0])? {
        Object::SyntaxPlan(plan) => plan.clone(),
        _ => return Err(assertion("Expected syntax plan")),
    };
    let value = match (name, *plan) {
        ("%syntax-match", Plan::Pattern { pattern, variables }) => {
            let mut captures = Captures::new();
            if !matches(vm, &pattern, &a[1], &mut captures, 0)? {
                Value::Boolean(false)
            } else {
                let out = variables
                    .iter()
                    .map(|name| {
                        capture(
                            vm,
                            captures.get(name).ok_or_else(|| {
                                Error::new(ErrorKind::State, "Missing pattern capture")
                            })?,
                            0,
                        )
                    })
                    .collect::<Result<Vec<_>>>()?;
                vm.list(&out, Value::Nil, true)?
            }
        }
        ("%syntax-render", Plan::Template(t)) => render(vm, &t, &a[1..], &mut Vec::new(), 0)?,
        _ => return Err(assertion("Invalid syntax plan operation")),
    };
    Ok(Action::Return(vec![value]))
}
