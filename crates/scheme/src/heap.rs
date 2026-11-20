use crate::vm::Continuation;
use crate::{Error, ErrorKind, Number, Result};
use alloc::{collections::BTreeMap, string::String, vec::Vec};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Unspecified,
    Nil,
    Boolean(bool),
    Character(char),
    Symbol(String),
    Object(usize),
    Primitive(&'static str),
    Host(usize),
    NativeHost(usize),
}
impl Value {
    pub fn truth(&self) -> bool {
        *self != Self::Boolean(false)
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Object {
    HostReference(crate::HostReference),
    Number(Number),
    String(Vec<char>, bool),
    Pair(Value, Value, bool),
    Vector(Vec<Value>, bool),
    Bytevector(Vec<u8>, bool),
    Closure {
        function: usize,
        env: Value,
    },
    CaseClosure(Vec<Value>),
    Env {
        parent: Option<Value>,
        bindings: BTreeMap<String, Option<Value>>,
    },
    Continuation(Continuation),
    RecordType(crate::records::RecordType),
    Record(Value, Vec<Value>),
    ConstructorDescriptor {
        rtd: Value,
        parent: Option<Value>,
        protocol: Option<Value>,
    },
    Native(crate::records::Native),
    Condition(Vec<Value>),
    Hashtable(crate::hashtables::Table),
    EvaluationEnvironment(crate::libraries::Imports),
    Port(crate::ports::Port),
    Eof,
    Codec(crate::codecs::Codec),
    Transcoder(crate::codecs::Transcoder),
    Syntax(alloc::boxed::Box<crate::syntax::Wrapped>),
    SyntaxPlan(alloc::boxed::Box<crate::syntax::Plan>),
    VariableTransformer(Value),
    PortPosition {
        owner: Value,
        cookie: Value,
        ahead: Vec<u32>,
    },
    Promise {
        thunk: Value,
        value: Option<Value>,
    },
    Enumeration {
        universe: Value,
        members: Vec<bool>,
    },
}
impl Object {
    fn bytes(&self) -> usize {
        core::mem::size_of::<Self>()
            + match self {
                Self::Number(n) => n.bytes(),
                Self::String(s, _) => s.capacity() * 4,
                Self::Pair(_, _, _) | Self::Closure { .. } => 0,
                Self::Vector(v, _) | Self::CaseClosure(v) => {
                    v.capacity() * core::mem::size_of::<Value>()
                }
                Self::Bytevector(v, _) => v.capacity(),
                Self::Env { bindings, .. } => bindings
                    .keys()
                    .map(|k| k.len() + core::mem::size_of::<(String, Option<Value>)>() + 32)
                    .sum(),
                Self::Continuation(continuation) => continuation.bytes(),
                Self::RecordType(t) => t.bytes(),
                Self::Record(_, fields) => fields.len() * core::mem::size_of::<Value>(),
                Self::ConstructorDescriptor { .. } | Self::Native(_) | Self::Promise { .. } => 0,
                Self::Condition(parts) => parts.len() * core::mem::size_of::<Value>(),
                Self::Hashtable(t) => t.bytes(),
                Self::EvaluationEnvironment(imports) => imports
                    .iter()
                    .map(|(n, b)| n.len() + b.canonical.len() + core::mem::size_of_val(b) + 64)
                    .sum(),
                Self::Enumeration { members, .. } => members.capacity(),
                Self::Port(p) => p.bytes(),
                Self::Eof | Self::HostReference(_) => 0,
                Self::Codec(_) | Self::Transcoder(_) => 0,
                Self::Syntax(syntax) => syntax.bytes(),
                Self::SyntaxPlan(plan) => plan.bytes(),
                Self::VariableTransformer(_) => 0,
                Self::PortPosition { ahead, .. } => ahead.capacity() * 4,
            }
    }
    fn children(&self, out: &mut Vec<Value>) {
        match self {
            Self::Pair(a, b, _) => {
                out.push(a.clone());
                out.push(b.clone());
            }
            Self::Vector(xs, _) | Self::CaseClosure(xs) => out.extend_from_slice(xs),
            Self::Closure { env, .. } => out.push(env.clone()),
            Self::Env { parent, bindings } => {
                out.extend(parent.iter().cloned());
                out.extend(bindings.values().flatten().cloned());
            }
            Self::Continuation(continuation) => continuation.roots(out),
            Self::Condition(parts) => out.extend_from_slice(parts),
            Self::Hashtable(t) => t.roots(out),
            Self::Port(p) => p.roots(out),
            Self::Transcoder(t) => out.push(t.codec.clone()),
            Self::Syntax(syntax) => syntax.roots(out),
            Self::SyntaxPlan(plan) => plan.roots(out),
            Self::VariableTransformer(procedure) => out.push(procedure.clone()),
            Self::PortPosition { owner, cookie, .. } => {
                out.push(owner.clone());
                out.push(cookie.clone());
            }
            Self::Record(rtd, fields) => {
                out.push(rtd.clone());
                out.extend_from_slice(fields);
            }
            Self::RecordType(t) => out.extend(t.parent.iter().cloned()),
            Self::Promise { thunk, value } => {
                out.push(thunk.clone());
                out.extend(value.iter().cloned());
            }
            Self::Enumeration { universe, .. } => out.push(universe.clone()),
            Self::ConstructorDescriptor {
                rtd,
                parent,
                protocol,
            } => {
                out.push(rtd.clone());
                out.extend(parent.iter().cloned());
                out.extend(protocol.iter().cloned());
            }
            Self::Native(native) => native.roots(out),
            _ => {}
        }
    }
}
struct Slot {
    object: Option<Object>,
    bytes: usize,
    marked: bool,
}
pub(crate) struct Heap {
    slots: Vec<Slot>,
    free: Vec<usize>,
    pub live: usize,
    pub bytes: usize,
    pub collections: usize,
    max_objects: usize,
    max_bytes: usize,
}
impl Heap {
    pub fn new(max_objects: usize, max_bytes: usize) -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            live: 0,
            bytes: 0,
            collections: 0,
            max_objects,
            max_bytes,
        }
    }
    pub fn alloc(&mut self, object: Object) -> Result<Value> {
        let bytes = object.bytes();
        if self.live >= self.max_objects || bytes > self.max_bytes.saturating_sub(self.bytes) {
            return Err(Error::new(
                ErrorKind::Resource,
                "Managed heap limit exceeded",
            ));
        }
        let slot = Slot {
            object: Some(object),
            bytes,
            marked: false,
        };
        let id = if let Some(id) = self.free.pop() {
            self.slots[id] = slot;
            id
        } else {
            self.slots.push(slot);
            self.slots.len() - 1
        };
        self.live += 1;
        self.bytes += bytes;
        Ok(Value::Object(id))
    }
    pub fn get(&self, value: &Value) -> Result<&Object> {
        if let Value::Object(id) = value {
            if let Some(object) = self.slots.get(*id).and_then(|s| s.object.as_ref()) {
                return Ok(object);
            }
        }
        Err(Error::new(ErrorKind::Type, "Unexpected value type"))
    }
    pub fn replace(&mut self, value: &Value, object: Object) -> Result<()> {
        let Value::Object(id) = value else {
            return Err(Error::new(ErrorKind::Type, "Expected heap object"));
        };
        let size = object.bytes();
        let slot = self
            .slots
            .get_mut(*id)
            .ok_or_else(|| Error::new(ErrorKind::State, "Invalid heap reference"))?;
        if slot.object.is_none() {
            return Err(Error::new(ErrorKind::State, "Retired heap reference"));
        }
        let total = self.bytes - slot.bytes;
        if size > self.max_bytes.saturating_sub(total) {
            return Err(Error::new(
                ErrorKind::Resource,
                "Managed heap byte limit exceeded",
            ));
        }
        self.bytes = total + size;
        slot.bytes = size;
        slot.object = Some(object);
        Ok(())
    }
    pub fn collect(&mut self, mut roots: Vec<Value>) {
        while let Some(value) = roots.pop() {
            if let Value::Object(id) = value {
                let slot = &mut self.slots[id];
                if slot.marked {
                    continue;
                }
                if let Some(object) = &slot.object {
                    slot.marked = true;
                    object.children(&mut roots);
                }
            }
        }
        for (id, slot) in self.slots.iter_mut().enumerate() {
            if slot.object.is_some() && !slot.marked {
                slot.object = None;
                self.bytes -= slot.bytes;
                slot.bytes = 0;
                self.live -= 1;
                self.free.push(id);
            }
            slot.marked = false;
        }
        self.collections += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    #[test]
    fn collector_traces_and_reclaims_cycles() {
        let mut heap = Heap::new(8, 16384);
        let pair = heap
            .alloc(Object::Pair(Value::Nil, Value::Nil, true))
            .unwrap();
        heap.replace(&pair, Object::Pair(pair.clone(), pair.clone(), true))
            .unwrap();
        heap.collect(vec![pair.clone()]);
        assert_eq!(heap.live, 1);
        assert!(heap.get(&pair).is_ok());
        heap.collect(Vec::new());
        assert_eq!(heap.live, 0);
        assert_eq!(heap.bytes, 0);
        for _ in 0..20 {
            heap.alloc(Object::Pair(Value::Nil, Value::Nil, true))
                .unwrap();
            heap.collect(Vec::new());
        }
        assert_eq!(heap.slots.len(), 1);
    }
    #[test]
    fn rejected_replacement_keeps_original() {
        let mut heap = Heap::new(8, 1024);
        let value = heap.alloc(Object::String(vec!['x'], true)).unwrap();
        let before = heap.bytes;
        assert_eq!(
            heap.replace(&value, Object::String(vec!['y'; 1000], true))
                .unwrap_err()
                .kind,
            ErrorKind::Resource
        );
        assert_eq!(heap.bytes, before);
        assert!(matches!(heap.get(&value).unwrap(),Object::String(s,_) if s==&vec!['x']));
    }
}
