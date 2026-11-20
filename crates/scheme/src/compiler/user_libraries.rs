use super::*;
use crate::libraries::{self, Binding, Imports};
use num_bigint::BigInt;

#[derive(Clone)]
pub(super) struct Library {
    native: bool,
    name: Vec<String>,
    version: Vec<BigInt>,
    exports: Vec<(String, String)>,
    body: Vec<RuntimeDatum>,
    loaded: Option<Imports>,
}
fn library_error(message: &str) -> Error {
    Error::new(ErrorKind::Library, message)
}
fn proper(d: &RuntimeDatum) -> Result<&[RuntimeDatum]> {
    if let RuntimeDatum::List(xs, None) = d {
        Ok(xs)
    } else {
        Err(library_error("Expected proper library form"))
    }
}
fn name(d: &RuntimeDatum) -> Result<String> {
    if let RuntimeDatum::Symbol(s) = d {
        Ok(s.clone())
    } else {
        Err(library_error("Expected library identifier"))
    }
}
fn parts(d: &RuntimeDatum) -> Result<(Vec<String>, Option<&RuntimeDatum>)> {
    let mut xs = proper(d)?;
    let version = if matches!(xs.last(), Some(RuntimeDatum::List(..))) {
        let v = xs.last();
        xs = &xs[..xs.len() - 1];
        v
    } else {
        None
    };
    if xs.is_empty() {
        return Err(library_error("Empty library name"));
    }
    Ok((xs.iter().map(name).collect::<Result<Vec<_>>>()?, version))
}
impl Realm {
    pub(super) fn add_native_libraries(&mut self, native: &[crate::NativeLibrary]) {
        let mut index = 0usize;
        for library in native {
            let mut loaded = Imports::new();
            for name in library.functions.keys() {
                let canonical = alloc::format!("\0native:{index}");
                index += 1;
                self.frozen.insert(canonical.clone());
                loaded.insert(
                    name.clone(),
                    Binding {
                        canonical,
                        syntax: false,
                        phases: [BigInt::from(0)].into_iter().collect(),
                    },
                );
            }
            self.libraries.push(Library {
                native: true,
                name: library.name.split(' ').map(String::from).collect(),
                version: library.version.iter().map(|n| BigInt::from(*n)).collect(),
                exports: Vec::new(),
                body: Vec::new(),
                loaded: Some(loaded),
            });
        }
    }
    pub(super) fn add_libraries(&mut self, forms: &[RuntimeDatum]) -> Result<Vec<RuntimeDatum>> {
        let mut program = Vec::new();
        for form in forms {
            let RuntimeDatum::List(xs, None) = form else {
                program.push(form.clone());
                continue;
            };
            if !matches!(xs.first(),Some(RuntimeDatum::Symbol(s)) if s=="library") {
                program.push(form.clone());
                continue;
            }
            if xs.len() < 4 {
                return Err(library_error("Library needs name, exports and imports"));
            }
            let (library_name, version) = parts(&xs[1])?;
            if library_name.first().is_some_and(|n| n == "rnrs") {
                return Err(library_error("Reserved standard library namespace"));
            }
            let version = version
                .map(|v| {
                    proper(v)?
                        .iter()
                        .map(|n| match n {
                            RuntimeDatum::Number(n) => n
                                .as_integer()
                                .map_err(|_| library_error("Invalid library version")),
                            _ => Err(library_error("Invalid library version")),
                        })
                        .collect::<Result<Vec<_>>>()
                })
                .transpose()?
                .unwrap_or_default();
            if version.iter().any(|n| n < &BigInt::from(0)) {
                return Err(library_error("Negative library version"));
            }
            if self
                .libraries
                .iter()
                .any(|l| l.name == library_name && (l.native || l.version == version))
            {
                return Err(library_error("Duplicate library declaration"));
            }
            let exports = proper(&xs[2])?;
            if exports.first().map(name).transpose()?.as_deref() != Some("export") {
                return Err(library_error("Missing export declaration"));
            }
            let mut bindings = Vec::new();
            for export in &exports[1..] {
                let aliases = if let RuntimeDatum::Symbol(s) = export {
                    vec![(s.clone(), s.clone())]
                } else {
                    let aliases = proper(export)?;
                    if aliases.first().map(name).transpose()?.as_deref() != Some("rename") {
                        return Err(library_error("Invalid export form"));
                    }
                    let mut result = Vec::new();
                    for alias in &aliases[1..] {
                        let pair = proper(alias)?;
                        if pair.len() != 2 {
                            return Err(library_error("Invalid export rename"));
                        }
                        result.push((name(&pair[0])?, name(&pair[1])?));
                    }
                    result
                };
                for (local, external) in aliases {
                    bindings.push((local, external));
                }
            }
            if proper(&xs[3])?.first().map(name).transpose()?.as_deref() != Some("import") {
                return Err(library_error("Missing library import declaration"));
            }
            self.libraries.push(Library {
                native: false,
                name: library_name,
                version,
                exports: bindings,
                body: xs[3..].to_vec(),
                loaded: None,
            });
        }
        Ok(program)
    }
}
impl Compiler<'_> {
    pub(super) fn resolve_import_forms(
        &mut self,
        forms: &[RuntimeDatum],
        initializer: usize,
    ) -> Result<Option<Imports>> {
        let mut imports = Imports::new();
        let mut explicit = false;
        for form in forms {
            if let RuntimeDatum::List(xs, None) = form {
                if !matches!(xs.first(),Some(RuntimeDatum::Symbol(s)) if s=="import") {
                    continue;
                }
                explicit = true;
                for spec in &xs[1..] {
                    let mut units = BTreeSet::new();
                    let next = libraries::import_set_with(spec, 0, &mut |reference| {
                        let (bindings, unit) = self.resolve_library(reference)?;
                        units.extend(unit);
                        Ok(bindings)
                    })?;
                    if libraries::runs(spec)? {
                        for library in units {
                            let function = self.initializers.get(&library).copied();
                            self.emit(initializer, Op::InvokeLibrary { library, function })?;
                        }
                    }
                    for (name, binding) in next {
                        libraries::insert(&mut imports, name, binding)?;
                    }
                    if imports.len() > self.limits.syntax_nodes {
                        return Err(Error::new(
                            ErrorKind::Resource,
                            "Import binding limit exceeded",
                        ));
                    }
                }
            }
        }
        Ok(if explicit { Some(imports) } else { None })
    }
    fn resolve_library(&mut self, reference: &RuntimeDatum) -> Result<(Imports, Option<usize>)> {
        let (library_name, version) = parts(reference)?;
        if library_name.first().is_some_and(|name| name == "rnrs") {
            return Ok((libraries::reference(reference)?, None));
        }
        let mut selected = None;
        for (index, library) in self.realm.libraries.iter().enumerate() {
            if library.name != library_name
                || version.is_some_and(|v| {
                    !libraries::version_matches(v, &library.version, 0).unwrap_or(false)
                })
            {
                continue;
            }
            if selected.is_none_or(|previous: usize| {
                library.version > self.realm.libraries[previous].version
            }) {
                selected = Some(index);
            }
        }
        let index = selected.ok_or_else(|| {
            library_error(&alloc::format!(
                "Unknown library or unmatched version: {}",
                reference.write()
            ))
        })?;
        if let Some(exports) = &self.realm.libraries[index].loaded {
            return Ok((exports.clone(), Some(index)));
        }
        if !self.loading.insert(index) {
            return Err(library_error("Cyclic library imports"));
        }
        if self.loading.len() > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Library dependency depth exceeded",
            ));
        }
        let declaration = self.realm.libraries[index].clone();
        let function = self.functions.len();
        self.functions.push(Function::default());
        let imported = self
            .resolve_import_forms(&declaration.body, function)?
            .unwrap_or_default();
        let saved_imports = self.imports.replace(imported);
        let saved_globals = core::mem::take(&mut self.globals);
        let saved_slots = core::mem::take(&mut self.global_slots);
        let saved_namespace = self.namespace.replace(alloc::format!("\0library:{index}:"));
        let saved_macros = core::mem::replace(&mut self.macro_scopes, vec![SyntaxScope::default()]);
        let saved_records = core::mem::replace(&mut self.record_scopes, vec![BTreeMap::new()]);
        if let Some(imports) = &self.imports {
            for (local, binding) in imports {
                if binding.syntax && binding.canonical.starts_with('&') {
                    self.record_scopes[0]
                        .insert(local.clone(), (binding.canonical.clone(), String::new()));
                }
                if let Some(record) = self.realm.records.get(&binding.canonical) {
                    self.record_scopes[0].insert(local.clone(), record.clone());
                }
            }
        }
        let body = declaration.body[1..]
            .iter()
            .map(Datum::from_runtime)
            .collect::<Vec<_>>();
        self.body(function, &body, false)?;
        self.emit(function, Op::Return)?;
        let mut exported = Imports::new();
        for (local, external) in declaration.exports {
            let record = self.record_scopes[0].get(&local).cloned();
            let binding = if let Some(id) = self.macro_scopes[0].bindings.get(&local) {
                Binding {
                    canonical: alloc::format!("\0macro:{id}"),
                    syntax: true,
                    phases: vec![BigInt::from(0)].into_iter().collect(),
                }
            } else if self.globals.contains(&local) || record.is_some() {
                Binding {
                    canonical: self.slot(&local),
                    syntax: record.is_some(),
                    phases: vec![BigInt::from(0)].into_iter().collect(),
                }
            } else if let Some(binding) = self
                .imports
                .as_ref()
                .and_then(|imports| imports.get(&local))
            {
                binding.clone()
            } else {
                return Err(library_error("Export refers to missing binding"));
            };
            if let Some(record) = record {
                self.realm.records.insert(binding.canonical.clone(), record);
            }
            self.freeze_binding(&binding)?;
            libraries::insert(&mut exported, external, binding)?;
        }
        self.imports = saved_imports;
        self.globals = saved_globals;
        self.global_slots = saved_slots;
        self.namespace = saved_namespace;
        self.macro_scopes = saved_macros;
        self.record_scopes = saved_records;
        self.realm.libraries[index].loaded = Some(exported.clone());
        self.loading.remove(&index);
        self.initializers.insert(index, function);
        Ok((exported, Some(index)))
    }
    fn freeze_binding(&mut self, binding: &Binding) -> Result<()> {
        if !binding.syntax {
            self.realm.frozen.insert(binding.canonical.clone());
            return Ok(());
        }
        if let Some(id) = binding
            .canonical
            .strip_prefix("\0macro:")
            .and_then(|n| n.parse().ok())
        {
            self.freeze_macro(id, &mut BTreeSet::new())?;
        }
        Ok(())
    }
    fn freeze_macro(&mut self, id: usize, seen: &mut BTreeSet<usize>) -> Result<()> {
        if !seen.insert(id) {
            return Ok(());
        }
        let transformer = self.macros[id]
            .clone()
            .ok_or_else(|| library_error("Uninitialized exported macro"))?;
        for binding in transformer.references() {
            match binding {
                IdentifierBinding::Runtime(slot) => {
                    self.realm.frozen.insert(slot.clone());
                }
                IdentifierBinding::Macro(id) => self.freeze_macro(*id, seen)?,
                _ => {}
            }
        }
        Ok(())
    }
    pub(super) fn validate_frozen(&self) -> Result<()> {
        for function in &self.functions {
            for op in &function.code {
                if let Op::Set(slot) = op {
                    if self.realm.frozen.contains(slot) {
                        return Err(error("Cannot assign exported library binding"));
                    }
                }
            }
        }
        Ok(())
    }
}
