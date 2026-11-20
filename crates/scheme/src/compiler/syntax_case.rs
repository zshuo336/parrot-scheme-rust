use super::*;
use crate::syntax::{Pattern, Plan, Template, Wrapped};

#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub variables: Vec<(String, usize)>,
    pub expression: Datum,
}
fn invalid(message: &str) -> Error {
    Error::new(ErrorKind::Syntax, message)
}
impl Compiler<'_> {
    pub(super) fn quasisyntax(&mut self, d: &Datum, level: usize, depth: usize) -> Result<Datum> {
        self.expansion_tick()?;
        if depth > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Quasisyntax depth exceeded",
            ));
        }
        if let Datum::List(items, tail) = d {
            let marker = items.first().and_then(|d| self.keyword(d)).filter(|name| {
                matches!(
                    name.as_str(),
                    "quasisyntax" | "unsyntax" | "unsyntax-splicing"
                )
            });
            if let Some(marker) = marker {
                if tail.is_some() {
                    return Err(error("Malformed quasisyntax marker"));
                }
                if marker != "quasisyntax" && level == 1 {
                    if marker == "unsyntax-splicing" || items.len() != 2 {
                        return Err(error("Misplaced or non-single unsyntax"));
                    }
                    return Ok(items[1].clone());
                }
                if marker == "quasisyntax" && items.len() != 2 {
                    return Err(error("quasisyntax requires one operand"));
                }
                let new_level = if marker == "quasisyntax" {
                    level + 1
                } else {
                    level - 1
                };
                let mut result = Datum::Constant(RuntimeDatum::list(Vec::new()));
                for item in items[1..].iter().rev() {
                    let expression = self.quasisyntax(item, new_level, depth + 1)?;
                    result = Self::intrinsic("cons", vec![expression, result]);
                }
                let head = self.syntax_template(&items[0])?;
                return Ok(Self::intrinsic("cons", vec![head, result]));
            }
        }
        let (items, tail, vector) = match d {
            Datum::List(items, tail) => (items.as_slice(), tail.as_deref(), false),
            Datum::Vector(items) => (items.as_slice(), None, true),
            _ => return self.syntax_template(d),
        };
        // Reader 正规化后的列表仍须逐个检查 cdr 上的标记，点尾也可以是 unsyntax。
        let suffix = if vector {
            None
        } else {
            items.iter().enumerate().skip(1).find_map(|(i, item)| {
                self.keyword(item)
                    .filter(|name| {
                        matches!(
                            name.as_str(),
                            "quasisyntax" | "unsyntax" | "unsyntax-splicing"
                        )
                    })
                    .map(|_| i)
            })
        };
        let (items, mut result) = if let Some(index) = suffix {
            let rest = Datum::List(items[index..].to_vec(), tail.cloned().map(Box::new));
            (&items[..index], self.quasisyntax(&rest, level, depth + 1)?)
        } else {
            (
                items,
                match tail {
                    Some(tail) => self.quasisyntax(tail, level, depth + 1)?,
                    None => Datum::Constant(RuntimeDatum::list(Vec::new())),
                },
            )
        };
        let mut segments = Vec::new();
        let mut index = 0;
        while index < items.len() {
            let mut end = index + 1;
            while items
                .get(end)
                .is_some_and(|d| self.keyword(d).as_deref() == Some("..."))
            {
                end += 1;
            }
            segments.push((index, end));
            index = end;
        }
        for (start, end) in segments.into_iter().rev() {
            if end > start + 1 {
                let repeated =
                    self.syntax_template(&Datum::List(items[start..end].to_vec(), None))?;
                result = Self::intrinsic(
                    "append",
                    vec![Self::intrinsic("%syntax-splice", vec![repeated]), result],
                );
                continue;
            }
            let item = &items[start];
            if level == 1 {
                if let Datum::List(parts, None) = item {
                    let marker = parts.first().and_then(|d| self.keyword(d));
                    if matches!(marker.as_deref(), Some("unsyntax" | "unsyntax-splicing")) {
                        for expression in parts[1..].iter().rev() {
                            result = if marker.as_deref() == Some("unsyntax") {
                                Self::intrinsic("cons", vec![expression.clone(), result])
                            } else {
                                Self::intrinsic(
                                    "append",
                                    vec![
                                        Self::intrinsic("%syntax-splice", vec![expression.clone()]),
                                        result,
                                    ],
                                )
                            };
                        }
                        continue;
                    }
                }
            }
            let expression = self.quasisyntax(item, level, depth + 1)?;
            result = Self::intrinsic("cons", vec![expression, result]);
        }
        Ok(if vector {
            Self::intrinsic("list->vector", vec![result])
        } else {
            result
        })
    }
    pub(super) fn pattern_binding(&self, name: &str) -> Option<(String, usize)> {
        self.pattern_scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .filter(|(slot, _)| self.slot(name) == *slot)
            .cloned()
    }
    fn pattern(
        &mut self,
        d: &Datum,
        literals: &BTreeMap<String, Wrapped>,
        dimensions: &mut BTreeMap<String, usize>,
        level: usize,
        nesting: usize,
    ) -> Result<Pattern> {
        self.expansion_tick()?;
        if nesting > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Syntax pattern depth exceeded",
            ));
        }
        if let Some(name) = d.as_symbol() {
            if self.keyword(d).as_deref() == Some("_") {
                return Ok(Pattern::Any);
            }
            if let Some(literal) = literals.get(name) {
                return Ok(Pattern::Literal(Box::new(literal.clone())));
            }
            if self.keyword(d).as_deref() == Some("...") {
                return Err(invalid("Misplaced pattern ellipsis"));
            }
            if dimensions.insert(name.into(), level).is_some() {
                return Err(invalid("Duplicate pattern variable"));
            }
            return Ok(Pattern::Variable(name.into()));
        }
        Ok(match d {
            Datum::List(items, tail) => Pattern::List(
                self.pattern_sequence(items, literals, dimensions, level, nesting + 1)?,
                tail.as_deref()
                    .map(|d| self.pattern(d, literals, dimensions, level, nesting + 1))
                    .transpose()?
                    .map(Box::new),
            ),
            Datum::Vector(items) => Pattern::Vector(self.pattern_sequence(
                items,
                literals,
                dimensions,
                level,
                nesting + 1,
            )?),
            _ => Pattern::Constant(d.runtime()?),
        })
    }
    fn pattern_sequence(
        &mut self,
        items: &[Datum],
        literals: &BTreeMap<String, Wrapped>,
        dimensions: &mut BTreeMap<String, usize>,
        level: usize,
        nesting: usize,
    ) -> Result<Vec<(Pattern, bool)>> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let repeat = items
                .get(i + 1)
                .is_some_and(|d| self.keyword(d).as_deref() == Some("..."));
            out.push((
                self.pattern(
                    &items[i],
                    literals,
                    dimensions,
                    level + usize::from(repeat),
                    nesting,
                )?,
                repeat,
            ));
            i += 1 + usize::from(repeat);
        }
        Ok(out)
    }
    pub(super) fn syntax_case(&mut self, args: &[Datum]) -> Result<Datum> {
        if args.len() < 2 {
            return Err(invalid("syntax-case requires input and literals"));
        }
        let context = self.syntax_context();
        let mut literals = BTreeMap::new();
        for d in args[1]
            .proper()
            .map_err(|_| invalid("Expected syntax literal list"))?
        {
            let name = d
                .as_symbol()
                .ok_or_else(|| invalid("Expected literal identifier"))?;
            if matches!(self.keyword(d).as_deref(), Some("_" | "..."))
                || literals.contains_key(name)
            {
                return Err(invalid("Invalid or duplicate literal identifier"));
            }
            literals.insert(
                name.into(),
                Wrapped {
                    datum: self.syntax_datum(d, 0)?,
                    context: context.clone(),
                },
            );
        }
        let input = self.fresh();
        let mut next = Self::intrinsic(
            "syntax-violation",
            vec![
                Datum::Boolean(false),
                Datum::Literal(RuntimeDatum::String(
                    "No matching syntax-case clause".into(),
                )),
                s(&input),
            ],
        );
        for clause in args[2..].iter().rev() {
            let parts = clause
                .proper()
                .map_err(|_| invalid("Expected syntax-case clause"))?;
            if !(2..=3).contains(&parts.len()) {
                return Err(invalid(
                    "syntax-case clause requires pattern, optional fender, and result",
                ));
            }
            let mut dimensions = BTreeMap::new();
            let pattern = self.pattern(&parts[0], &literals, &mut dimensions, 0, 0)?;
            let variables = dimensions.into_iter().collect::<Vec<_>>();
            let plan = Datum::SyntaxPlan(Box::new(Plan::Pattern {
                pattern,
                variables: variables.iter().map(|(name, _)| name.clone()).collect(),
            }));
            let captures = self.fresh();
            let fallback = self.fresh();
            let expression = if parts.len() == 3 {
                list(vec![
                    core_form("if"),
                    parts[1].clone(),
                    parts[2].clone(),
                    list(vec![s(&fallback)]),
                ])
            } else {
                parts[1].clone()
            };
            let expression = Datum::PatternBody(Box::new(Body {
                variables: variables.clone(),
                expression,
            }));
            let bindings = variables
                .iter()
                .enumerate()
                .map(|(index, (name, _))| {
                    list(vec![
                        s(name),
                        Self::intrinsic(
                            "list-ref",
                            vec![
                                s(&captures),
                                Datum::Literal(RuntimeDatum::Number(crate::Number::integer(
                                    index as i64,
                                ))),
                            ],
                        ),
                    ])
                })
                .collect();
            let matched = list(vec![core_form("let"), list(bindings), expression]);
            let test = list(vec![
                core_form("if"),
                s(&captures),
                matched,
                list(vec![s(&fallback)]),
            ]);
            let capture = list(vec![
                core_form("let"),
                list(vec![list(vec![
                    s(&captures),
                    Self::intrinsic("%syntax-match", vec![plan, s(&input)]),
                ])]),
                test,
            ]);
            next = list(vec![
                core_form("let"),
                list(vec![list(vec![
                    s(&fallback),
                    list(vec![core_form("lambda"), list(Vec::new()), next]),
                ])]),
                capture,
            ]);
        }
        Ok(list(vec![
            core_form("let"),
            list(vec![list(vec![s(&input), args[0].clone()])]),
            next,
        ]))
    }
    pub(super) fn with_syntax(&mut self, args: &[Datum]) -> Result<Datum> {
        if args.len() < 2 {
            return Err(invalid("with-syntax requires bindings and body"));
        }
        let mut patterns = Vec::new();
        let mut inputs = Vec::new();
        for binding in args[0]
            .proper()
            .map_err(|_| invalid("Expected with-syntax bindings"))?
        {
            let pair = binding
                .proper()
                .map_err(|_| invalid("Expected with-syntax binding"))?;
            if pair.len() != 2 {
                return Err(invalid(
                    "with-syntax binding requires pattern and expression",
                ));
            }
            patterns.push(pair[0].clone());
            inputs.push(pair[1].clone());
        }
        let mut body = vec![core_form("let"), list(Vec::new())];
        body.extend_from_slice(&args[1..]);
        self.syntax_case(&[
            Self::intrinsic("list", inputs),
            list(Vec::new()),
            list(vec![list(patterns), list(body)]),
        ])
    }
    pub(super) fn syntax_template(&mut self, d: &Datum) -> Result<Datum> {
        let mut variables = Vec::new();
        let template = self.template(d, &mut variables, 0, false, 0)?;
        let mut args = vec![Datum::SyntaxPlan(Box::new(Plan::Template(template)))];
        args.extend(variables.into_iter().map(|(name, _)| {
            Datum::Identifier(Box::new(Identifier {
                name: name.clone(),
                key: self.fresh(),
                binding: IdentifierBinding::Runtime(self.slot(&name)),
            }))
        }));
        Ok(Self::intrinsic("%syntax-render", args))
    }
    fn template(
        &mut self,
        d: &Datum,
        variables: &mut Vec<(String, usize)>,
        level: usize,
        escaped: bool,
        nesting: usize,
    ) -> Result<Template> {
        self.expansion_tick()?;
        if nesting > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Syntax template depth exceeded",
            ));
        }
        if let Some(name) = d.as_symbol() {
            if let Some((_, dimension)) = self.pattern_binding(name) {
                if dimension > level {
                    return Err(invalid("Pattern variable outside its repetition dimension"));
                }
                let index = variables
                    .iter()
                    .position(|(n, _)| n == name)
                    .unwrap_or_else(|| {
                        variables.push((name.into(), dimension));
                        variables.len() - 1
                    });
                return Ok(Template::Variable { index, dimension });
            }
            if !escaped && self.keyword(d).as_deref() == Some("...") {
                return Err(invalid("Misplaced template ellipsis"));
            }
        }
        let (items, tail, vector) = match d {
            Datum::List(items, tail) => (items.as_slice(), tail.as_deref(), false),
            Datum::Vector(items) => (items.as_slice(), None, true),
            _ => {
                return Ok(Template::Constant(Box::new(Wrapped {
                    datum: self.syntax_datum(d, 0)?,
                    context: self.syntax_context_for(d),
                })));
            }
        };
        if !escaped
            && items
                .first()
                .is_some_and(|d| self.keyword(d).as_deref() == Some("..."))
        {
            if items.len() != 2 || tail.is_some() {
                return Err(invalid("Ellipsis escape requires one template"));
            }
            return self.template(&items[1], variables, level, true, nesting + 1);
        }
        let mut out = Vec::new();
        let mut i = 0;
        let mut dynamic = false;
        while i < items.len() {
            let mut repeats = 0;
            if !escaped {
                while items
                    .get(i + 1 + repeats)
                    .is_some_and(|d| self.keyword(d).as_deref() == Some("..."))
                {
                    repeats += 1;
                }
            }
            let template =
                self.template(&items[i], variables, level + repeats, escaped, nesting + 1)?;
            for depth in level..level + repeats {
                if !template.drives(depth) {
                    return Err(invalid(
                        "Template ellipsis has no repeated pattern variable",
                    ));
                }
            }
            dynamic |= template.dynamic();
            out.push((template, repeats));
            i += 1 + repeats;
        }
        let tail = tail
            .map(|d| self.template(d, variables, level, escaped, nesting + 1))
            .transpose()?
            .map(Box::new);
        dynamic |= tail.as_ref().is_some_and(|t| t.dynamic());
        if !dynamic {
            let datum = if vector {
                Datum::Vector(out.iter().map(|(t, _)| t.constant_datum()).collect())
            } else {
                Datum::List(
                    out.iter().map(|(t, _)| t.constant_datum()).collect(),
                    tail.as_ref().map(|t| Box::new(t.constant_datum())),
                )
            };
            return Ok(Template::Constant(Box::new(Wrapped {
                datum,
                context: self.syntax_context_for(d),
            })));
        }
        Ok(if vector {
            Template::Vector(out)
        } else {
            Template::List(out, tail)
        })
    }
}
