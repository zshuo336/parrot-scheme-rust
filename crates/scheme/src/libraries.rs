use crate::{Datum, Error, ErrorKind, Result};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec,
    vec::Vec,
};
use num_bigint::BigInt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Binding {
    pub canonical: String,
    pub syntax: bool,
    pub phases: BTreeSet<BigInt>,
}
pub(crate) type Imports = BTreeMap<String, Binding>;
pub(crate) fn library_slot(name: &str) -> Option<usize> {
    name.strip_prefix("\0library:")?
        .split(':')
        .next()?
        .parse()
        .ok()
}
pub(crate) fn runs(spec: &Datum) -> Result<bool> {
    fn levels(spec: &Datum) -> Result<BTreeSet<BigInt>> {
        let xs = proper(spec)?;
        match xs.first().and_then(|d| symbol(d).ok()) {
            Some("for") => {
                let inherited = levels(&xs[1])?;
                let mut out = BTreeSet::new();
                for shift in &xs[2..] {
                    let n = match symbol(shift).ok() {
                        Some("run") => BigInt::from(0),
                        Some("expand") => BigInt::from(1),
                        _ => integer(&proper(shift)?[1])?,
                    };
                    out.extend(inherited.iter().map(|level| level + &n));
                }
                Ok(out)
            }
            Some("only" | "except" | "prefix" | "rename") => levels(&xs[1]),
            _ => Ok([BigInt::from(0)].into_iter().collect()),
        }
    }
    Ok(levels(spec)?.contains(&BigInt::from(0)))
}
fn error(message: &str) -> Error {
    Error::new(ErrorKind::Library, message)
}
fn symbol(d: &Datum) -> Result<&str> {
    if let Datum::Symbol(s) = d {
        Ok(s)
    } else {
        Err(error("Expected library identifier"))
    }
}
fn proper(d: &Datum) -> Result<&[Datum]> {
    if let Datum::List(xs, None) = d {
        Ok(xs)
    } else {
        Err(error("Expected proper library syntax list"))
    }
}
fn integer(d: &Datum) -> Result<BigInt> {
    if let Datum::Number(n) = d {
        n.as_integer()
            .map_err(|_| error("Expected exact version or phase integer"))
    } else {
        Err(error("Expected version or phase integer"))
    }
}
fn nonnegative(d: &Datum) -> Result<BigInt> {
    let n = integer(d)?;
    if n < BigInt::from(0) {
        Err(error("Version must be nonnegative"))
    } else {
        Ok(n)
    }
}
fn version_component(form: &Datum, actual: &BigInt, depth: usize) -> Result<bool> {
    if depth > 128 {
        return Err(Error::new(
            ErrorKind::Resource,
            "Library version reference nesting exceeded",
        ));
    }
    if let Datum::Number(_) = form {
        return Ok(nonnegative(form)? == *actual);
    }
    let xs = proper(form)?;
    let Some(head) = xs.first() else {
        return Err(error("Empty version component reference"));
    };
    match symbol(head)? {
        ">=" | "<=" => {
            if xs.len() != 2 {
                return Err(error("Invalid version comparison"));
            }
            let bound = nonnegative(&xs[1])?;
            Ok(if symbol(head)? == ">=" {
                *actual >= bound
            } else {
                *actual <= bound
            })
        }
        "and" | "or" => {
            let and = symbol(head)? == "and";
            let mut answer = and;
            for x in &xs[1..] {
                let yes = version_component(x, actual, depth + 1)?;
                if and {
                    answer &= yes;
                } else {
                    answer |= yes;
                }
            }
            Ok(answer)
        }
        "not" => {
            if xs.len() != 2 {
                return Err(error("Invalid not version reference"));
            }
            Ok(!version_component(&xs[1], actual, depth + 1)?)
        }
        _ => Err(error("Unknown version component operator")),
    }
}
pub(crate) fn version_matches(form: &Datum, version: &[BigInt], depth: usize) -> Result<bool> {
    if depth > 128 {
        return Err(Error::new(
            ErrorKind::Resource,
            "Library version reference nesting exceeded",
        ));
    }
    let xs = proper(form)?;
    if let Some(Datum::Symbol(op)) = xs.first() {
        match op.as_str() {
            "and" | "or" => {
                let and = op == "and";
                let mut answer = and;
                for x in &xs[1..] {
                    let yes = version_matches(x, version, depth + 1)?;
                    if and {
                        answer &= yes;
                    } else {
                        answer |= yes;
                    }
                }
                return Ok(answer);
            }
            "not" => {
                if xs.len() != 2 {
                    return Err(error("Invalid not version reference"));
                }
                return Ok(!version_matches(&xs[1], version, depth + 1)?);
            }
            _ => return Err(error("Unknown version reference operator")),
        }
    }
    let mut answer = xs.len() <= version.len();
    for (index, x) in xs.iter().enumerate() {
        let zero = BigInt::from(0);
        answer &= version_component(x, version.get(index).unwrap_or(&zero), depth + 1)?;
    }
    Ok(answer)
}
pub(crate) fn insert(out: &mut Imports, name: String, binding: Binding) -> Result<()> {
    if let Some(old) = out.get_mut(&name) {
        if old.canonical != binding.canonical || old.syntax != binding.syntax {
            return Err(error("Conflicting import bindings"));
        }
        old.phases.extend(binding.phases);
    } else {
        out.insert(name, binding);
    }
    Ok(())
}
pub(crate) fn reference(form: &Datum) -> Result<Imports> {
    let mut xs = proper(form)?;
    if xs.is_empty() {
        return Err(error("Empty library reference"));
    }
    if matches!(xs.last(), Some(Datum::List(..))) {
        if !version_matches(xs.last().unwrap(), &[BigInt::from(6)], 0)? {
            return Err(error("No matching standard library version"));
        }
        xs = &xs[..xs.len() - 1];
    }
    let names = xs.iter().map(symbol).collect::<Result<Vec<_>>>()?;
    if names.first() != Some(&"rnrs") {
        return Err(error(&alloc::format!("Unknown library: {}", form.write())));
    }
    let composite = names.len() == 1;
    let mut out = Imports::new();
    let mut found = composite;
    for &(library, values, syntax) in crate::standard_libraries::STANDARD {
        if composite
            && matches!(
                library,
                "r5rs" | "eval" | "mutable-pairs" | "mutable-strings"
            )
        {
            continue;
        }
        if !composite && !library.split(' ').eq(names[1..].iter().copied()) {
            continue;
        }
        found = true;
        for (is_syntax, names) in [(false, values), (true, syntax)] {
            for &name in names {
                let phases = if composite || (library == "base" && name == "set!") {
                    vec![BigInt::from(0), BigInt::from(1)]
                } else if library == "base"
                    && matches!(name, "syntax-rules" | "identifier-syntax" | "..." | "_")
                {
                    vec![BigInt::from(1)]
                } else {
                    vec![BigInt::from(0)]
                };
                insert(
                    &mut out,
                    name.into(),
                    Binding {
                        canonical: name.into(),
                        syntax: is_syntax,
                        phases: phases.into_iter().collect(),
                    },
                )?;
            }
        }
    }
    if !found {
        Err(error("Unknown standard library"))
    } else {
        Ok(out)
    }
}
pub(crate) fn import_set(form: &Datum, depth: usize) -> Result<Imports> {
    import_set_with(form, depth, &mut reference)
}
pub(crate) fn import_set_with(
    form: &Datum,
    depth: usize,
    reference: &mut impl FnMut(&Datum) -> Result<Imports>,
) -> Result<Imports> {
    if depth > 128 {
        return Err(Error::new(
            ErrorKind::Resource,
            "Import nesting limit exceeded",
        ));
    }
    let xs = proper(form)?;
    let Some(head) = xs.first().and_then(|d| {
        if let Datum::Symbol(s) = d {
            Some(s.as_str())
        } else {
            None
        }
    }) else {
        return Err(error("Invalid import set"));
    };
    if head == "library" {
        if xs.len() != 2 {
            return Err(error("Invalid explicit library wrapper"));
        }
        return reference(&xs[1]);
    }
    if !matches!(head, "only" | "except" | "prefix" | "rename" | "for") {
        return reference(form);
    }
    if xs.len() < 2 {
        return Err(error("Missing import set"));
    }
    let mut original = import_set_with(&xs[1], depth + 1, reference)?;
    match head {
        "prefix" => {
            if xs.len() != 3 {
                return Err(error("Invalid import prefix"));
            }
            let prefix = symbol(&xs[2])?;
            Ok(original
                .into_iter()
                .map(|(name, binding)| (alloc::format!("{prefix}{name}"), binding))
                .collect())
        }
        "only" | "except" => {
            let mut seen = BTreeSet::new();
            for name in &xs[2..] {
                let name = symbol(name)?;
                if !original.contains_key(name) {
                    return Err(error("Unknown import identifier"));
                }
                seen.insert(name.to_string());
            }
            original.retain(|name, _| seen.contains(name) == (head == "only"));
            Ok(original)
        }
        "rename" => {
            let mut seen = BTreeSet::new();
            let mut out = Imports::new();
            let mut renames = Vec::new();
            for rename in &xs[2..] {
                let pair = proper(rename)?;
                if pair.len() != 2 {
                    return Err(error("Invalid import rename"));
                }
                let from = symbol(&pair[0])?;
                let to = symbol(&pair[1])?;
                seen.insert(from.to_string());
                let binding = original
                    .get(from)
                    .ok_or_else(|| error("Unknown renamed import"))?
                    .clone();
                renames.push((to.to_string(), binding));
            }
            for name in seen {
                original.remove(&name);
            }
            for (to, binding) in renames {
                if out.insert(to, binding).is_some() {
                    return Err(error("Repeated rename target"));
                }
            }
            for (name, binding) in original {
                if out.insert(name, binding).is_some() {
                    return Err(error("Conflicting rename target"));
                }
            }
            Ok(out)
        }
        "for" => {
            let mut shifts = BTreeSet::new();
            for phase in &xs[2..] {
                let shift = match phase {
                    Datum::Symbol(s) if s == "run" => BigInt::from(0),
                    Datum::Symbol(s) if s == "expand" => BigInt::from(1),
                    _ => {
                        let parts = proper(phase)?;
                        if parts.len() != 2 || symbol(&parts[0])? != "meta" {
                            return Err(error("Invalid import phase"));
                        }
                        integer(&parts[1])?
                    }
                };
                shifts.insert(shift);
            }
            for binding in original.values_mut() {
                binding.phases = binding
                    .phases
                    .iter()
                    .flat_map(|phase| shifts.iter().map(move |shift| phase + shift))
                    .collect();
            }
            Ok(original)
        }
        _ => unreachable!(),
    }
}
