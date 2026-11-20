use super::{Compiler, Datum, Identifier, IdentifierBinding};
use crate::{Error, ErrorKind, Result};
use alloc::{boxed::Box, collections::BTreeMap, string::String, vec, vec::Vec};

#[derive(Clone, Debug)]
enum Pattern {
    Any,
    Variable(String),
    Literal(IdentifierBinding),
    Constant(crate::Datum),
    List(Vec<(Pattern, bool)>, Option<Box<Pattern>>),
    Vector(Vec<(Pattern, bool)>),
}
#[derive(Clone, Debug)]
enum Capture {
    One(Datum),
    Many(Vec<Capture>),
}
type Captures = BTreeMap<String, Capture>;
struct TemplateState<'a> {
    rule: &'a Rule,
    captures: &'a Captures,
    path: Vec<usize>,
    introduced: BTreeMap<String, String>,
}
#[derive(Clone, Debug)]
struct Rule {
    pattern: Pattern,
    template: Datum,
    dimensions: BTreeMap<String, usize>,
}
#[derive(Clone, Debug)]
pub(crate) struct Transformer {
    rules: Vec<Rule>,
    getter: Option<Rule>,
    setter: Option<Rule>,
    enumeration: Option<(Vec<String>, Option<String>)>,
    definitions: BTreeMap<String, IdentifierBinding>,
    ellipsis: Vec<String>,
    procedure: Option<(String, bool)>,
}
fn syntax(message: &str) -> Error {
    Error::new(ErrorKind::Syntax, message)
}
impl Compiler<'_> {
    pub(super) fn expansion_tick(&mut self) -> Result<()> {
        self.expansion.cancellation.check()?;
        self.expansion_work = self.expansion_work.saturating_add(1);
        if self.expansion_work > self.limits.syntax_nodes {
            Err(Error::new(
                ErrorKind::Resource,
                "Macro expansion work limit exceeded",
            ))
        } else {
            Ok(())
        }
    }
}
fn pattern(
    c: &mut Compiler<'_>,
    datum: &Datum,
    literals: &BTreeMap<String, IdentifierBinding>,
    dimensions: &mut BTreeMap<String, usize>,
    depth: usize,
    nesting: usize,
    head: bool,
) -> Result<Pattern> {
    c.expansion_tick()?;
    if nesting > c.limits.syntax_depth {
        return Err(Error::new(
            ErrorKind::Resource,
            "Pattern nesting limit exceeded",
        ));
    }
    if let Some(name) = datum.as_symbol() {
        if head || c.keyword(datum).as_deref() == Some("_") {
            return Ok(Pattern::Any);
        }
        if let Some(binding) = literals.get(name) {
            return Ok(Pattern::Literal(binding.clone()));
        }
        if c.keyword(datum).as_deref() == Some("...") {
            return Err(syntax("Misplaced ellipsis in pattern"));
        }
        if dimensions.insert(name.into(), depth).is_some() {
            return Err(syntax("Duplicate pattern variable"));
        }
        return Ok(Pattern::Variable(name.into()));
    }
    match datum {
        Datum::List(xs, tail) => {
            let elements = pattern_sequence(c, xs, literals, dimensions, depth, nesting + 1, head)?;
            let tail = tail
                .as_deref()
                .map(|tail| pattern(c, tail, literals, dimensions, depth, nesting + 1, false))
                .transpose()?
                .map(Box::new);
            Ok(Pattern::List(elements, tail))
        }
        Datum::Vector(xs) => Ok(Pattern::Vector(pattern_sequence(
            c,
            xs,
            literals,
            dimensions,
            depth,
            nesting + 1,
            false,
        )?)),
        _ => Ok(Pattern::Constant(datum.runtime()?)),
    }
}
fn pattern_sequence(
    c: &mut Compiler<'_>,
    xs: &[Datum],
    literals: &BTreeMap<String, IdentifierBinding>,
    dimensions: &mut BTreeMap<String, usize>,
    depth: usize,
    nesting: usize,
    root: bool,
) -> Result<Vec<(Pattern, bool)>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < xs.len() {
        let repeat = xs
            .get(i + 1)
            .is_some_and(|d| c.keyword(d).as_deref() == Some("..."));
        out.push((
            pattern(
                c,
                &xs[i],
                literals,
                dimensions,
                depth + usize::from(repeat),
                nesting,
                root && i == 0,
            )?,
            repeat,
        ));
        i += 1 + usize::from(repeat);
    }
    Ok(out)
}
fn variables(pattern: &Pattern, out: &mut Vec<String>) {
    match pattern {
        Pattern::Variable(name) => out.push(name.clone()),
        Pattern::List(xs, tail) => {
            for (p, _) in xs {
                variables(p, out);
            }
            if let Some(p) = tail {
                variables(p, out);
            }
        }
        Pattern::Vector(xs) => {
            for (p, _) in xs {
                variables(p, out);
            }
        }
        _ => {}
    }
}
fn matches(
    c: &mut Compiler<'_>,
    pattern: &Pattern,
    datum: &Datum,
    captures: &mut Captures,
) -> Result<bool> {
    c.expansion_tick()?;
    match pattern {
        Pattern::Any => Ok(true),
        Pattern::Variable(name) => {
            captures.insert(name.clone(), Capture::One(datum.clone()));
            Ok(true)
        }
        Pattern::Literal(binding) => {
            Ok(datum.as_symbol().is_some() && c.identifier_binding(datum) == *binding)
        }
        Pattern::Constant(expected) => Ok(datum.runtime().is_ok_and(|actual| actual == *expected)),
        Pattern::List(pattern, tail) => {
            let Datum::List(xs, rest) = datum else {
                return Ok(false);
            };
            sequence_match(c, pattern, tail.as_deref(), xs, rest.as_deref(), captures)
        }
        Pattern::Vector(pattern) => {
            let Datum::Vector(xs) = datum else {
                return Ok(false);
            };
            sequence_match(c, pattern, None, xs, None, captures)
        }
    }
}
fn remainder(xs: &[Datum], tail: Option<&Datum>) -> Datum {
    if xs.is_empty() {
        if let Some(tail) = tail {
            return tail.clone();
        }
    }
    Datum::List(xs.to_vec(), tail.cloned().map(Box::new))
}
fn sequence_match(
    c: &mut Compiler<'_>,
    patterns: &[(Pattern, bool)],
    tail: Option<&Pattern>,
    xs: &[Datum],
    rest: Option<&Datum>,
    captures: &mut Captures,
) -> Result<bool> {
    c.expansion_tick()?;
    let Some((first, repeat)) = patterns.first() else {
        return if let Some(tail) = tail {
            matches(c, tail, &remainder(xs, rest), captures)
        } else {
            Ok(xs.is_empty() && rest.is_none())
        };
    };
    if !repeat {
        let Some(datum) = xs.first() else {
            return Ok(false);
        };
        return Ok(matches(c, first, datum, captures)?
            && sequence_match(c, &patterns[1..], tail, &xs[1..], rest, captures)?);
    }
    let mut names = Vec::new();
    variables(first, &mut names);
    for count in (0..=xs.len()).rev() {
        let mut repeated = names
            .iter()
            .map(|n| (n.clone(), Vec::new()))
            .collect::<BTreeMap<_, _>>();
        let mut matched = true;
        for datum in &xs[..count] {
            let mut item = Captures::new();
            if !matches(c, first, datum, &mut item)? {
                matched = false;
                break;
            }
            for name in &names {
                repeated.get_mut(name).unwrap().push(
                    item.remove(name)
                        .ok_or_else(|| syntax("Missing repetition capture"))?,
                );
            }
        }
        if !matched {
            continue;
        }
        let mut candidate = captures.clone();
        for (name, items) in repeated {
            candidate.insert(name, Capture::Many(items));
        }
        if sequence_match(c, &patterns[1..], tail, &xs[count..], rest, &mut candidate)? {
            *captures = candidate;
            return Ok(true);
        }
    }
    Ok(false)
}
fn collect_identifiers(
    c: &Compiler<'_>,
    d: &Datum,
    definitions: &mut BTreeMap<String, IdentifierBinding>,
    ellipsis: &mut Vec<String>,
) {
    if let Some(name) = d.as_symbol() {
        definitions
            .entry(name.into())
            .or_insert_with(|| c.identifier_binding(d));
        if c.keyword(d).as_deref() == Some("...") && !ellipsis.iter().any(|key| key == name) {
            ellipsis.push(name.into());
        }
    }
    match d {
        Datum::List(xs, tail) => {
            for d in xs {
                collect_identifiers(c, d, definitions, ellipsis);
            }
            if let Some(d) = tail {
                collect_identifiers(c, d, definitions, ellipsis);
            }
        }
        Datum::Vector(xs) => {
            for d in xs {
                collect_identifiers(c, d, definitions, ellipsis);
            }
        }
        _ => {}
    }
}
impl Transformer {
    pub(crate) fn roots(&self, out: &mut Vec<crate::heap::Value>) {
        fn visit(d: &Datum, out: &mut Vec<crate::heap::Value>) {
            match d {
                Datum::Embedded(v) => out.push(v.clone()),
                Datum::SyntaxPlan(plan) => plan.roots(out),
                Datum::List(items, tail) => {
                    for item in items {
                        visit(item, out);
                    }
                    if let Some(tail) = tail {
                        visit(tail, out);
                    }
                }
                Datum::Vector(items) => {
                    for item in items {
                        visit(item, out);
                    }
                }
                _ => {}
            }
        }
        for rule in self
            .rules
            .iter()
            .chain(self.getter.iter())
            .chain(self.setter.iter())
        {
            visit(&rule.template, out);
        }
    }
    pub(super) fn references(&self) -> impl Iterator<Item = &IdentifierBinding> {
        self.definitions.values()
    }
    pub(super) fn parse(c: &mut Compiler<'_>, source: &Datum) -> Result<Self> {
        let xs = match source.proper() {
            Ok(xs) => xs,
            Err(_) => return c.procedural_transformer(source),
        };
        if xs.first().and_then(|d| c.keyword(d)).as_deref() == Some("identifier-syntax") {
            return Self::identifier(c, xs);
        }
        if xs.first().and_then(|d| c.keyword(d)).as_deref() != Some("syntax-rules") {
            return c.procedural_transformer(source);
        }
        if xs.len() < 3 {
            return Err(syntax("syntax-rules requires at least one rule"));
        }
        let mut literals = BTreeMap::new();
        for literal in xs[1].proper()? {
            let name = literal
                .as_symbol()
                .ok_or_else(|| syntax("Expected literal identifier"))?;
            if literals
                .insert(name.into(), c.identifier_binding(literal))
                .is_some()
            {
                return Err(syntax("Duplicate literal identifier"));
            }
        }
        let mut rules = Vec::new();
        let mut definitions = BTreeMap::new();
        let mut ellipsis = Vec::new();
        for rule in &xs[2..] {
            let parts = rule.proper()?;
            if parts.len() != 2 {
                return Err(syntax("Rule requires pattern and template"));
            }
            let Datum::List(elements, _) = &parts[0] else {
                return Err(syntax("Transformer pattern requires a macro name"));
            };
            if elements.first().and_then(Datum::as_symbol).is_none() {
                return Err(syntax("Pattern head must be identifier"));
            }
            let mut dimensions = BTreeMap::new();
            let pattern = pattern(c, &parts[0], &literals, &mut dimensions, 0, 0, true)?;
            collect_identifiers(c, &parts[1], &mut definitions, &mut ellipsis);
            rules.push(Rule {
                pattern,
                template: parts[1].clone(),
                dimensions,
            });
        }
        let transformer = Self {
            rules,
            getter: None,
            setter: None,
            enumeration: None,
            definitions,
            ellipsis,
            procedure: None,
        };
        for rule in &transformer.rules {
            transformer.validate(c, &rule.template, &rule.dimensions, 0, false, 0)?;
        }
        Ok(transformer)
    }
    fn identifier(c: &mut Compiler<'_>, xs: &[Datum]) -> Result<Self> {
        let (template, setter) = match xs.len() {
            2 => (&xs[1], None),
            3 => {
                let get = xs[1].proper()?;
                let set = xs[2].proper()?;
                if get.len() != 2 || get[0].as_symbol().is_none() || set.len() != 2 {
                    return Err(super::error("Invalid identifier-syntax clauses"));
                }
                let assignment = set[0].proper()?;
                if assignment.len() != 3
                    || c.keyword(&assignment[0]).as_deref() != Some("set!")
                    || assignment[1].as_symbol().is_none()
                {
                    return Err(super::error("Invalid identifier-syntax assignment pattern"));
                }
                let mut dimensions = BTreeMap::new();
                let value = pattern(
                    c,
                    &assignment[2],
                    &BTreeMap::new(),
                    &mut dimensions,
                    0,
                    0,
                    false,
                )?;
                (
                    &get[1],
                    Some(Rule {
                        pattern: Pattern::List(
                            vec![(Pattern::Any, false), (Pattern::Any, false), (value, false)],
                            None,
                        ),
                        template: set[1].clone(),
                        dimensions,
                    }),
                )
            }
            _ => {
                return Err(super::error(
                    "identifier-syntax requires one or two clauses",
                ));
            }
        };
        let getter = Rule {
            pattern: Pattern::Any,
            template: template.clone(),
            dimensions: BTreeMap::new(),
        };
        let mut definitions = BTreeMap::new();
        let mut ellipsis = Vec::new();
        collect_identifiers(c, template, &mut definitions, &mut ellipsis);
        if let Some(set) = &setter {
            collect_identifiers(c, &set.template, &mut definitions, &mut ellipsis);
        }
        let transformer = Self {
            rules: Vec::new(),
            getter: Some(getter),
            setter,
            enumeration: None,
            definitions,
            ellipsis,
            procedure: None,
        };
        for rule in transformer.getter.iter().chain(transformer.setter.iter()) {
            transformer.validate(c, &rule.template, &rule.dimensions, 0, false, 0)?;
        }
        Ok(transformer)
    }
    fn is_ellipsis(&self, d: &Datum) -> bool {
        d.as_symbol()
            .is_some_and(|name| self.ellipsis.iter().any(|key| key == name))
    }
    fn validate(
        &self,
        c: &mut Compiler<'_>,
        d: &Datum,
        dimensions: &BTreeMap<String, usize>,
        depth: usize,
        escaped: bool,
        nesting: usize,
    ) -> Result<()> {
        c.expansion_tick()?;
        if nesting > c.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Template nesting limit exceeded",
            ));
        }
        if let Some(name) = d.as_symbol() {
            if dimensions.get(name).is_some_and(|n| *n > depth) {
                return Err(syntax("Pattern variable requires more ellipses"));
            }
            if !escaped && self.is_ellipsis(d) {
                return Err(syntax("Misplaced template ellipsis"));
            }
        }
        let (xs, tail) = match d {
            Datum::List(xs, tail) => (xs.as_slice(), tail.as_deref()),
            Datum::Vector(xs) => (xs.as_slice(), None),
            _ => return Ok(()),
        };
        if !escaped && xs.first().is_some_and(|d| self.is_ellipsis(d)) {
            if xs.len() != 2 || tail.is_some() {
                return Err(syntax("Ellipsis escape requires one template"));
            }
            return self.validate(c, &xs[1], dimensions, depth, true, nesting + 1);
        }
        let mut i = 0;
        while i < xs.len() {
            let mut repeats = 0;
            if !escaped {
                while xs.get(i + 1 + repeats).is_some_and(|d| self.is_ellipsis(d)) {
                    repeats += 1;
                }
            }
            if repeats > 0 {
                let mut vars = Vec::new();
                template_variables(&xs[i], dimensions, &mut vars);
                if !vars.iter().any(|name| dimensions[*name] >= depth + repeats) {
                    return Err(syntax(
                        "Template repetition has no variable with enough dimensions",
                    ));
                }
            }
            self.validate(c, &xs[i], dimensions, depth + repeats, escaped, nesting + 1)?;
            i += 1 + repeats;
        }
        if let Some(tail) = tail {
            self.validate(c, tail, dimensions, depth, escaped, nesting + 1)?;
        }
        Ok(())
    }
    pub(super) fn expand(&self, c: &mut Compiler<'_>, datum: &Datum) -> Result<Datum> {
        if let Some((slot, variable)) = &self.procedure {
            return c.apply_transformer(slot, *variable, datum);
        }
        if let Some((names, runtime)) = &self.enumeration {
            let xs = datum
                .proper()
                .map_err(|_| syntax("Enumeration syntax requires application"))?;
            if runtime.is_none() && xs.len() != 2 {
                return Err(syntax("Enumeration name requires one member"));
            }
            let mut members = Vec::new();
            for d in &xs[1..] {
                let name = if let Datum::Identifier(id) = d {
                    id.name.as_str()
                } else {
                    d.as_symbol()
                        .ok_or_else(|| syntax("Expected enumeration member name"))?
                };
                if !names.iter().any(|n| n == name) {
                    return Err(syntax("Unknown enumeration member"));
                }
                members.push(crate::Datum::symbol(name));
            }
            return if let Some(slot) = runtime {
                Ok(Compiler::intrinsic(
                    "%enum-create",
                    vec![
                        Datum::Identifier(Box::new(Identifier {
                            name: slot.clone(),
                            key: c.fresh(),
                            binding: IdentifierBinding::Runtime(slot.clone()),
                        })),
                        Datum::Constant(crate::Datum::list(members)),
                    ],
                ))
            } else {
                Ok(Datum::Constant(members.remove(0)))
            };
        }
        if let Some(getter) = &self.getter {
            if let Datum::List(xs, tail) = datum {
                if xs.first().and_then(|d| c.keyword(d)).as_deref() == Some("set!") {
                    let setter = self.setter.as_ref().ok_or_else(|| {
                        super::error("Identifier macro does not support assignment")
                    })?;
                    return self
                        .apply(c, setter, datum)?
                        .ok_or_else(|| syntax("Identifier assignment pattern did not match"));
                }
                let operator = self
                    .apply(c, getter, &xs[0])?
                    .ok_or_else(|| syntax("Identifier getter did not match"))?;
                let mut out = vec![operator];
                out.extend_from_slice(&xs[1..]);
                return Ok(Datum::List(out, tail.clone()));
            }
            return self
                .apply(c, getter, datum)?
                .ok_or_else(|| syntax("Identifier getter did not match"));
        }
        if !matches!(datum, Datum::List(..)) {
            return Err(super::error("Pattern macro requires an application"));
        }
        if let Datum::List(xs, _) = datum {
            if xs.first().and_then(|d| c.keyword(d)).as_deref() == Some("set!") {
                return Err(super::error("Pattern macro does not support assignment"));
            }
        }
        for rule in &self.rules {
            if let Some(result) = self.apply(c, rule, datum)? {
                return Ok(result);
            }
        }
        Err(syntax("No syntax-rules pattern matched"))
    }
    fn apply(&self, c: &mut Compiler<'_>, rule: &Rule, datum: &Datum) -> Result<Option<Datum>> {
        let mut captures = Captures::new();
        if matches(c, &rule.pattern, datum, &mut captures)? {
            Ok(Some(self.render(
                c,
                &rule.template,
                false,
                0,
                &mut TemplateState {
                    rule,
                    captures: &captures,
                    path: Vec::new(),
                    introduced: BTreeMap::new(),
                },
            )?))
        } else {
            Ok(None)
        }
    }
    pub(super) fn enumeration(names: Vec<String>, runtime: Option<String>) -> Self {
        Self {
            rules: Vec::new(),
            getter: None,
            setter: None,
            enumeration: Some((names, runtime)),
            definitions: BTreeMap::new(),
            ellipsis: Vec::new(),
            procedure: None,
        }
    }
    pub(super) fn procedural(
        c: &Compiler<'_>,
        source: &Datum,
        slot: String,
        variable: bool,
    ) -> Self {
        let mut definitions = BTreeMap::new();
        let mut ellipsis = Vec::new();
        collect_identifiers(c, source, &mut definitions, &mut ellipsis);
        Self {
            rules: Vec::new(),
            getter: None,
            setter: None,
            enumeration: None,
            definitions,
            ellipsis,
            procedure: Some((slot, variable)),
        }
    }
    fn render(
        &self,
        c: &mut Compiler<'_>,
        d: &Datum,
        escaped: bool,
        nesting: usize,
        state: &mut TemplateState<'_>,
    ) -> Result<Datum> {
        c.expansion_tick()?;
        if nesting > c.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Expanded syntax nesting limit exceeded",
            ));
        }
        if let Some(name) = d.as_symbol() {
            if let Some(capture) = state.captures.get(name) {
                return match navigate(capture, &state.path)? {
                    Capture::One(d) => Ok(d.clone()),
                    Capture::Many(_) => Err(syntax("Pattern variable used outside repetition")),
                };
            }
            let key = state
                .introduced
                .entry(name.into())
                .or_insert_with(|| c.fresh())
                .clone();
            let original = if let Datum::Identifier(id) = d {
                id.name.clone()
            } else {
                name.into()
            };
            let group = state
                .introduced
                .values()
                .find_map(|key| c.introductions.get(key).map(|(_, group)| group.clone()))
                .unwrap_or_else(|| key.clone());
            c.introductions
                .insert(key.clone(), (original.clone(), group));
            let binding = self
                .definitions
                .get(name)
                .cloned()
                .ok_or_else(|| syntax("Missing template identifier context"))?;
            return Ok(Datum::Identifier(Box::new(Identifier {
                name: original,
                key,
                binding,
            })));
        }
        let (xs, tail, vector) = match d {
            Datum::List(xs, tail) => (xs.as_slice(), tail.as_deref(), false),
            Datum::Vector(xs) => (xs.as_slice(), None, true),
            _ => return Ok(d.clone()),
        };
        if !escaped && xs.first().is_some_and(|d| self.is_ellipsis(d)) {
            return self.render(c, &xs[1], true, nesting + 1, state);
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < xs.len() {
            let mut repeats = 0;
            if !escaped {
                while xs.get(i + 1 + repeats).is_some_and(|d| self.is_ellipsis(d)) {
                    repeats += 1;
                }
            }
            if repeats == 0 {
                out.push(self.render(c, &xs[i], escaped, nesting + 1, state)?);
            } else {
                self.repeat(c, &xs[i], repeats, nesting + 1, &mut out, state)?;
            }
            i += 1 + repeats;
        }
        if vector {
            return Ok(Datum::Vector(out));
        }
        let tail = tail
            .map(|d| self.render(c, d, escaped, nesting + 1, state))
            .transpose()?;
        if let Some(Datum::List(more, rest)) = tail {
            out.extend(more);
            Ok(Datum::List(out, rest))
        } else {
            Ok(Datum::List(out, tail.map(Box::new)))
        }
    }
    fn repeat(
        &self,
        c: &mut Compiler<'_>,
        d: &Datum,
        count: usize,
        nesting: usize,
        out: &mut Vec<Datum>,
        state: &mut TemplateState<'_>,
    ) -> Result<()> {
        if count == 0 {
            out.push(self.render(c, d, false, nesting + 1, state)?);
            return Ok(());
        }
        let mut names = Vec::new();
        template_variables(d, &state.rule.dimensions, &mut names);
        let mut length = None;
        for name in names {
            if state.rule.dimensions[name] <= state.path.len() {
                continue;
            }
            let Capture::Many(items) = navigate(&state.captures[name], &state.path)? else {
                return Err(syntax("Invalid repetition dimensions"));
            };
            if length.is_some_and(|length| length != items.len()) {
                return Err(syntax("Repetition dimensions have different lengths"));
            }
            length = Some(items.len());
        }
        let length = length.ok_or_else(|| syntax("Repetition has no driving pattern variable"))?;
        for index in 0..length {
            state.path.push(index);
            let result = self.repeat(c, d, count - 1, nesting + 1, out, state);
            state.path.pop();
            result?;
        }
        Ok(())
    }
}
fn navigate<'a>(capture: &'a Capture, path: &[usize]) -> Result<&'a Capture> {
    let mut capture = capture;
    for &index in path {
        if let Capture::Many(items) = capture {
            capture = items
                .get(index)
                .ok_or_else(|| syntax("Repetition index outside dimensions"))?;
        } else {
            break;
        }
    }
    Ok(capture)
}
fn template_variables<'a>(
    d: &'a Datum,
    dimensions: &'a BTreeMap<String, usize>,
    out: &mut Vec<&'a str>,
) {
    if let Some(name) = d.as_symbol() {
        if dimensions.contains_key(name) {
            out.push(name);
        }
    }
    match d {
        Datum::List(xs, tail) => {
            for d in xs {
                template_variables(d, dimensions, out);
            }
            if let Some(tail) = tail {
                template_variables(tail, dimensions, out);
            }
        }
        Datum::Vector(xs) => {
            for d in xs {
                template_variables(d, dimensions, out);
            }
        }
        _ => {}
    }
}
