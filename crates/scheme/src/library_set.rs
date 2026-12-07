use crate::{Datum, Error, ErrorKind, Limits, Result};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};

/// A fixed set of R6RS libraries for one VM. Names use the suffix after `rnrs`.
/// The default enables all libraries; `only` always includes `base`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibrarySet {
    selected: Option<BTreeSet<String>>,
}

impl LibrarySet {
    pub fn only(names: &[&str]) -> Result<Self> {
        let mut selected = BTreeSet::from(["base".into()]);
        for &name in names {
            if !crate::standard_libraries::STANDARD
                .iter()
                .any(|entry| entry.0 == name)
            {
                return Err(Error::new(
                    ErrorKind::Library,
                    "Unknown configured standard library",
                ));
            }
            selected.insert(name.into());
        }
        Ok(Self {
            selected: Some(selected),
        })
    }

    pub fn is_full(&self) -> bool {
        self.selected.is_none()
    }

    pub fn contains(&self, name: &str) -> bool {
        crate::standard_libraries::STANDARD
            .iter()
            .any(|entry| entry.0 == name)
            && self
                .selected
                .as_ref()
                .is_none_or(|selected| selected.contains(name))
    }

    pub fn names(&self) -> Vec<&'static str> {
        crate::standard_libraries::STANDARD
            .iter()
            .map(|entry| entry.0)
            .filter(|name| self.contains(name))
            .collect()
    }

    pub(crate) fn syntax_enabled(&self, name: &str) -> bool {
        self.is_full()
            || !crate::standard_libraries::STANDARD
                .iter()
                .any(|entry| entry.2.contains(&name))
            || crate::standard_libraries::STANDARD
                .iter()
                .any(|entry| self.contains(entry.0) && entry.2.contains(&name))
    }

    pub(crate) fn exports(&self) -> BTreeSet<String> {
        crate::standard_libraries::STANDARD
            .iter()
            .filter(|entry| self.contains(entry.0))
            .flat_map(|entry| entry.1.iter().chain(entry.2))
            .map(|name| (*name).into())
            .collect()
    }

    pub(crate) fn reference(&self, form: &Datum) -> Result<crate::libraries::Imports> {
        let imports = crate::libraries::reference(form)?;
        if self.is_full() {
            return Ok(imports);
        }
        let Datum::List(parts, _) = form else {
            unreachable!()
        };
        let suffix: Vec<_> = parts
            .iter()
            .skip(1)
            .filter_map(|part| match part {
                Datum::Symbol(name) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        let enabled = if suffix.is_empty() {
            crate::standard_libraries::STANDARD
                .iter()
                .filter(|entry| {
                    !matches!(
                        entry.0,
                        "r5rs" | "eval" | "mutable-pairs" | "mutable-strings"
                    )
                })
                .all(|entry| self.contains(entry.0))
        } else {
            self.contains(&suffix.join(" "))
        };
        if enabled {
            Ok(imports)
        } else {
            Err(Error::new(
                ErrorKind::Library,
                "Standard library is disabled by VM configuration",
            ))
        }
    }

    pub(crate) fn import_set(&self, form: &Datum) -> Result<crate::libraries::Imports> {
        crate::libraries::import_set_with_resources(
            form,
            0,
            &mut |reference| self.reference(reference),
            None,
            &crate::Cancellation::default(),
            &crate::libraries::ResolutionWork::default(),
        )
    }

    pub(crate) fn implicit_imports(&self) -> Result<crate::libraries::Imports> {
        let mut imports = crate::libraries::Imports::new();
        for name in self.names() {
            let mut parts = alloc::vec![Datum::symbol("rnrs")];
            parts.extend(name.split(' ').map(Datum::symbol));
            // Implicit sessions expose all enabled bindings in both phases, as the full session does.
            for (name, mut binding) in self.import_set(&Datum::list(parts))? {
                binding.phases.extend([0.into(), 1.into()]);
                imports.insert(name, binding);
            }
        }
        Ok(imports)
    }

    pub(crate) fn bootstrap(&self) -> Result<Bootstrap> {
        let exports = self.exports();
        let mut definitions = BTreeMap::new();
        let mut order = Vec::new();
        let io = self.contains("io simple") || self.contains("io ports") || self.contains("r5rs");
        for source in [
            crate::stdlib::SOURCE,
            crate::stdlib::PORT_READER,
            crate::stdlib::FILES,
        ] {
            for form in crate::read(source, &Limits::default())? {
                let Datum::List(parts, _) = &form else {
                    unreachable!()
                };
                let name = match &parts[1] {
                    Datum::Symbol(name) => name.clone(),
                    Datum::List(signature, _) => match &signature[0] {
                        Datum::Symbol(name) => name.clone(),
                        _ => unreachable!(),
                    },
                    _ => unreachable!(),
                };
                order.push(name.clone());
                definitions.insert(name, form);
            }
        }
        let mut needed = exports.clone();
        // Syntactic record constructors emit a private call to the procedural constructor.
        if self.contains("records syntactic") || self.contains("conditions") {
            needed.insert("record-constructor".into());
        }
        // Port primitives dispatch to private Scheme helpers by name, outside the source graph.
        if io {
            needed.extend(
                definitions
                    .keys()
                    .filter(|name| name.starts_with('%'))
                    .cloned(),
            );
        }
        let mut pending: Vec<_> = needed.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            if let Some(form) = definitions.get(&name) {
                let mut nodes = alloc::vec![form];
                while let Some(node) = nodes.pop() {
                    match node {
                        Datum::Symbol(symbol) if needed.insert(symbol.clone()) => {
                            pending.push(symbol.clone())
                        }
                        Datum::List(items, tail) => {
                            nodes.extend(items);
                            nodes.extend(tail.as_deref());
                        }
                        Datum::Vector(items) => nodes.extend(items),
                        _ => {}
                    }
                }
            }
        }
        let mut source = String::new();
        for name in order {
            if needed.contains(&name) {
                source.push_str(&definitions[&name].write());
                source.push('\n');
            }
        }
        Ok(Bootstrap {
            source,
            needed,
            exports,
        })
    }
}

pub(crate) struct Bootstrap {
    pub source: String,
    pub needed: BTreeSet<String>,
    pub exports: BTreeSet<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_selected_library_resolves_each_declared_runtime_export() {
        for &(name, values, _) in crate::standard_libraries::STANDARD {
            let mut vm =
                crate::Vm::with_libraries(Limits::default(), LibrarySet::only(&[name]).unwrap())
                    .unwrap();
            let source = alloc::format!(
                "(import (rnrs base) (rnrs {name})) (list {})",
                values.join(" ")
            );
            vm.eval(&source)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        }
    }
}
