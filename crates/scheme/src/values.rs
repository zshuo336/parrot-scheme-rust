use crate::{
    Datum, Error, ErrorKind, Evaluation, Result, RunState, Vm,
    heap::{Object, Value},
};
use alloc::{
    collections::BTreeSet,
    sync::{Arc, Weak},
    vec::Vec,
};
use core::fmt;

/// 持有此句柄期间对象会被 GC 保留。句柄只可交回创建它的 VM。
#[derive(Clone)]
pub struct Root {
    owner: Arc<()>,
    value: Arc<Value>,
}
impl PartialEq for Root {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner) && self.value == other.value
    }
}
impl fmt::Debug for Root {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Root { .. }")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    HostReference,
    Unspecified,
    Null,
    Boolean,
    Character,
    Symbol,
    Number,
    String,
    Pair,
    Vector,
    Bytevector,
    Procedure,
    Port,
    Eof,
    Record,
    RecordType,
    Condition,
    Hashtable,
    Environment,
    Syntax,
    Other,
}

#[derive(Default)]
pub(crate) struct Roots {
    owner: Arc<()>,
    values: Vec<Weak<Value>>,
}
impl Roots {
    pub(crate) fn identity(&self) -> usize {
        Arc::as_ptr(&self.owner) as usize
    }
    pub(crate) fn keep(&mut self, value: Value) -> Root {
        let value = Arc::new(value);
        self.values.push(Arc::downgrade(&value));
        Root {
            owner: self.owner.clone(),
            value,
        }
    }
    pub(crate) fn get(&self, root: &Root) -> Result<Value> {
        if !Arc::ptr_eq(&self.owner, &root.owner) {
            return Err(Error::new(ErrorKind::State, "Value belongs to another VM"));
        }
        Ok((*root.value).clone())
    }
    pub(crate) fn trace(&mut self, out: &mut Vec<Value>) {
        self.values.retain(|value| {
            if let Some(value) = value.upgrade() {
                out.push((*value).clone());
                true
            } else {
                false
            }
        });
    }
}

impl Vm {
    pub fn import_value(&mut self, datum: &Datum, mutable: bool) -> Result<Root> {
        let value = self.import(datum, mutable, 0)?;
        Ok(self.roots.keep(value))
    }
    pub fn export_value(&self, root: &Root) -> Result<Datum> {
        self.export(&self.roots.get(root)?, 0, &mut BTreeSet::new())
    }
    pub fn value_kind(&self, root: &Root) -> Result<ValueKind> {
        Ok(match self.roots.get(root)? {
            Value::Unspecified => ValueKind::Unspecified,
            Value::Nil => ValueKind::Null,
            Value::Boolean(_) => ValueKind::Boolean,
            Value::Character(_) => ValueKind::Character,
            Value::Symbol(_) => ValueKind::Symbol,
            Value::Primitive(_) | Value::Host(_) | Value::NativeHost(_) => ValueKind::Procedure,
            value => match self.heap.get(&value)? {
                Object::HostReference(_) => ValueKind::HostReference,
                Object::Number(_) => ValueKind::Number,
                Object::String(..) => ValueKind::String,
                Object::Pair(..) => ValueKind::Pair,
                Object::Vector(..) => ValueKind::Vector,
                Object::Bytevector(..) => ValueKind::Bytevector,
                Object::Closure { .. }
                | Object::CaseClosure(_)
                | Object::Continuation(_)
                | Object::Native(_) => ValueKind::Procedure,
                Object::Port(_) => ValueKind::Port,
                Object::Eof => ValueKind::Eof,
                Object::Record(..) => ValueKind::Record,
                Object::RecordType(_) => ValueKind::RecordType,
                Object::Condition(_) => ValueKind::Condition,
                Object::Hashtable(_) => ValueKind::Hashtable,
                Object::EvaluationEnvironment(_) => ValueKind::Environment,
                Object::Syntax(_) => ValueKind::Syntax,
                _ => ValueKind::Other,
            },
        })
    }
    /// 可变性是容器本身的属性，不沿对象图递归。
    pub fn value_is_mutable(&self, root: &Root) -> Result<bool> {
        match self.heap.get(&self.roots.get(root)?)? {
            Object::Pair(_, _, mutable)
            | Object::String(_, mutable)
            | Object::Vector(_, mutable)
            | Object::Bytevector(_, mutable) => Ok(*mutable),
            _ => Err(Error::new(
                ErrorKind::Type,
                "Expected mutable-capable container",
            )),
        }
    }
    pub fn value_eqv(&self, a: &Root, b: &Root) -> Result<bool> {
        Ok(crate::primitives::eqv(
            self,
            &self.roots.get(a)?,
            &self.roots.get(b)?,
        ))
    }
    pub fn pair_car(&mut self, root: &Root) -> Result<Root> {
        let value = self.roots.get(root)?;
        let Object::Pair(car, _, _) = self.heap.get(&value)? else {
            return Err(Error::new(ErrorKind::Type, "Expected pair"));
        };
        Ok(self.roots.keep(car.clone()))
    }
    pub fn pair_cdr(&mut self, root: &Root) -> Result<Root> {
        let value = self.roots.get(root)?;
        let Object::Pair(_, cdr, _) = self.heap.get(&value)? else {
            return Err(Error::new(ErrorKind::Type, "Expected pair"));
        };
        Ok(self.roots.keep(cdr.clone()))
    }
    pub fn vector_ref(&mut self, root: &Root, index: usize) -> Result<Root> {
        let value = self.roots.get(root)?;
        let Object::Vector(values, _) = self.heap.get(&value)? else {
            return Err(Error::new(ErrorKind::Type, "Expected vector"));
        };
        let value = values
            .get(index)
            .ok_or_else(|| Error::new(ErrorKind::Range, "Vector index out of bounds"))?
            .clone();
        Ok(self.roots.keep(value))
    }
    pub fn set_pair_car(&mut self, root: &Root, value: &Root) -> Result<()> {
        self.set_pair_field(root, value, true)
    }
    pub fn set_pair_cdr(&mut self, root: &Root, value: &Root) -> Result<()> {
        self.set_pair_field(root, value, false)
    }
    fn set_pair_field(&mut self, root: &Root, value: &Root, car: bool) -> Result<()> {
        let target = self.roots.get(root)?;
        let value = self.roots.get(value)?;
        let Object::Pair(a, b, mutable) = self.heap.get(&target)?.clone() else {
            return Err(Error::new(ErrorKind::Type, "Expected pair"));
        };
        if !mutable {
            return Err(Error::new(ErrorKind::Assertion, "Immutable pair"));
        }
        self.heap.replace(
            &target,
            if car {
                Object::Pair(value, b, true)
            } else {
                Object::Pair(a, value, true)
            },
        )
    }
    pub fn set_vector_ref(&mut self, root: &Root, index: usize, value: &Root) -> Result<()> {
        let target = self.roots.get(root)?;
        let value = self.roots.get(value)?;
        let Object::Vector(mut values, mutable) = self.heap.get(&target)?.clone() else {
            return Err(Error::new(ErrorKind::Type, "Expected vector"));
        };
        if !mutable {
            return Err(Error::new(ErrorKind::Assertion, "Immutable vector"));
        }
        *values
            .get_mut(index)
            .ok_or_else(|| Error::new(ErrorKind::Range, "Vector index out of bounds"))? = value;
        self.heap.replace(&target, Object::Vector(values, true))
    }
    /// 标准外部表示拒绝循环数据；调试预览不参与此接口。
    pub fn write_value(&self, root: &Root) -> Result<alloc::string::String> {
        let value = self.roots.get(root)?;
        let mut work = alloc::vec![(value.clone(), false)];
        let mut path = BTreeSet::new();
        let mut count = 0usize;
        while let Some((value, leave)) = work.pop() {
            let Value::Object(id) = value else { continue };
            if leave {
                path.remove(&id);
                continue;
            }
            count += 1;
            if count > self.limits.syntax_nodes {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Writer traversal limit exceeded",
                ));
            }
            if !path.insert(id) {
                return Err(Error::new(
                    ErrorKind::Assertion,
                    "Cyclic datum has no external representation",
                ));
            }
            work.push((Value::Object(id), true));
            match self.heap.get(&Value::Object(id))? {
                Object::Pair(a, b, _) => {
                    work.push((b.clone(), false));
                    work.push((a.clone(), false));
                }
                Object::Vector(values, _) => {
                    work.extend(values.iter().rev().cloned().map(|v| (v, false)))
                }
                _ => {}
            }
        }
        self.render(&value, false)
    }
    /// 调用已保活的过程，不通过源码插值或全局临时绑定传递参数。
    pub fn call_value(&mut self, procedure: &Root, arguments: &[Root]) -> Result<Evaluation> {
        let procedure = self.roots.get(procedure)?;
        let arguments = arguments
            .iter()
            .map(|v| self.roots.get(v))
            .collect::<Result<Vec<_>>>()?;
        self.start_call(procedure, arguments)?;
        loop {
            match self.run_slice(4096)? {
                RunState::Complete(result) => return Ok(result),
                #[cfg(feature = "std")]
                RunState::Waiting { .. } => self.wait_for_host(),
                RunState::Yielded => {}
            }
        }
    }
}
