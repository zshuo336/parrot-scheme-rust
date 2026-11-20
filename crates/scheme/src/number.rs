use crate::{Error, ErrorKind, Result};
use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
};
use core::cmp::Ordering;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

#[derive(Clone, Debug, PartialEq)]
pub enum Number {
    Exact(BigRational),
    Inexact(f64),
    Complex(Box<(Number, Number)>),
}

impl Number {
    pub fn integer(value: i64) -> Self {
        Self::Exact(BigRational::from_integer(value.into()))
    }
    pub fn as_integer(&self) -> Result<BigInt> {
        match self {
            Self::Exact(v) if v.is_integer() => Ok(v.to_integer()),
            _ => Err(Error::new(ErrorKind::Type, "Expected exact integer")),
        }
    }
    pub fn as_index(&self, maximum: usize) -> Result<usize> {
        self.as_integer()?
            .to_usize()
            .filter(|v| *v <= maximum)
            .ok_or_else(|| Error::new(ErrorKind::Range, "Index outside supported range"))
    }
    pub fn as_f64(&self) -> f64 {
        match self {
            Self::Inexact(v) => *v,
            Self::Complex(_) => f64::NAN,
            Self::Exact(v) => v.to_f64().unwrap_or_else(|| {
                if v.is_negative() {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }
            }),
        }
    }
    pub fn bounded(self, bits: u64) -> Result<Self> {
        if let Self::Complex(parts) = self {
            return Self::rectangular(parts.0.bounded(bits)?, parts.1.bounded(bits)?);
        }
        if let Self::Exact(v) = &self {
            if v.numer().bits() > bits || v.denom().bits() > bits {
                return Err(Error::new(
                    ErrorKind::Unsupported,
                    "Exact number size limit exceeded",
                ));
            }
        }
        Ok(self)
    }
    pub(crate) fn calculate(&self, rhs: &Self, op: char, bits: u64) -> Result<Self> {
        if matches!(self, Self::Complex(_)) || matches!(rhs, Self::Complex(_)) {
            return crate::complex::calculate(self, rhs, op, bits);
        }
        let value = match (self, rhs) {
            (Self::Exact(a), Self::Exact(b)) => {
                if op == '/' && b.is_zero() {
                    return Err(Error::new(ErrorKind::Numeric, "Exact division by zero"));
                }
                Self::Exact(match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => unreachable!(),
                })
            }
            _ => {
                let a = self.as_f64();
                let b = rhs.as_f64();
                let binary = |a: f64, b: f64| match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => unreachable!(),
                };
                if matches!(self, Self::Inexact(_)) && matches!(rhs, Self::Inexact(_)) {
                    Self::Inexact(binary(a, b))
                } else {
                    let precise = if let Self::Exact(n) = self { n } else if let Self::Exact(n) = rhs { n } else { unreachable!() };
                    let exact_left = matches!(self, Self::Exact(_));
                    let floating = if exact_left { b } else { a };
                    let proxy = precise.numer().signum().to_f64().expect("integer sign");
                    let approximate = || if exact_left { binary(proxy, b) } else { binary(a, proxy) };
                    if precise.is_integer() && precise.numer().bits() <= 53 {
                        Self::Inexact(binary(a, b))
                    } else if !floating.is_finite() || op == '/' && rhs.is_zero() {
                        Self::Inexact(approximate())
                    } else {
                        let exact = |n: &Self| match n {
                            Self::Exact(n) => n.clone(),
                            Self::Inexact(n) => BigRational::from_float(*n).expect("finite operand"),
                            _ => unreachable!(),
                        };
                        let (x, y) = (exact(self), exact(rhs));
                        let result = match op { '+' => x + y, '-' => x - y, '*' => x * y, '/' => x / y, _ => unreachable!() };
                        if result.is_zero() {
                            Self::Inexact(if matches!(op, '+' | '-') && !precise.is_zero() { 0.0 } else { approximate() })
                        } else {
                            Self::Inexact(Self::Exact(result).as_f64())
                        }
                    }
                }
            }
        };
        value.bounded(bits)
    }
    pub(crate) fn compare(&self, rhs: &Self) -> Option<Ordering> {
        match (self, rhs) {
            (Self::Exact(a), Self::Exact(b)) => Some(a.cmp(b)),
            (Self::Exact(a), Self::Inexact(b)) => {
                if b.is_nan() {
                    None
                } else if *b == f64::INFINITY {
                    Some(Ordering::Less)
                } else if *b == f64::NEG_INFINITY {
                    Some(Ordering::Greater)
                } else {
                    BigRational::from_float(*b).map(|b| a.cmp(&b))
                }
            }
            (Self::Inexact(_), Self::Exact(_)) => rhs.compare(self).map(Ordering::reverse),
            (Self::Inexact(a), Self::Inexact(b)) => a.partial_cmp(b),
            _ => None,
        }
    }
    pub fn write(&self) -> String {
        match self {
            Self::Complex(parts) => {
                let imaginary = parts.1.write();
                format!(
                    "{}{}{}i",
                    parts.0.write(),
                    if imaginary.starts_with(['+', '-']) {
                        ""
                    } else {
                        "+"
                    },
                    imaginary
                )
            }
            Self::Exact(v) if v.is_integer() => v.to_integer().to_string(),
            Self::Exact(v) => format!("{}/{}", v.numer(), v.denom()),
            Self::Inexact(v) if v.is_nan() => "+nan.0".into(),
            Self::Inexact(v) if *v == f64::INFINITY => "+inf.0".into(),
            Self::Inexact(v) if *v == f64::NEG_INFINITY => "-inf.0".into(),
            Self::Inexact(v) if *v != 0.0 && (v.abs() < 0.001 || v.abs() >= 10_000_000.0) => {
                let shortest = format!("{v:e}");
                // Java 的科学记数法至少保留两位有效数字，再对精确二进制值舍入。
                let text = if shortest.split('e').next().unwrap().contains('.') {
                    shortest
                } else {
                    format!("{v:.1e}")
                };
                let (mantissa, exponent) = text.split_once('e').expect("scientific format");
                format!(
                    "{}{}E{}",
                    mantissa,
                    if mantissa.contains('.') { "" } else { ".0" },
                    exponent
                )
            }
            Self::Inexact(v) => {
                let s = v.to_string();
                if s.contains('.') || s.contains('e') {
                    s
                } else {
                    s + ".0"
                }
            }
        }
    }
    pub(crate) fn write_radix(&self, radix: u32) -> Result<String> {
        if radix == 10 {
            return Ok(self.write());
        }
        Ok(match self {
            Self::Exact(n) if n.is_integer() => n.to_integer().to_str_radix(radix),
            Self::Exact(n) => format!(
                "{}/{}",
                n.numer().to_str_radix(radix),
                n.denom().to_str_radix(radix)
            ),
            Self::Complex(parts) => {
                let re = parts.0.write_radix(radix)?;
                let im = parts.1.write_radix(radix)?;
                format!(
                    "{}{}{}i",
                    re,
                    if im.starts_with('-') { "" } else { "+" },
                    im
                )
            }
            _ => {
                return Err(Error::new(
                    ErrorKind::Assertion,
                    "Nondecimal radix requires exact number",
                ));
            }
        })
    }
    pub(crate) fn parse(token: &str, bits: u64) -> Result<Option<Self>> {
        let original = token;
        let mut t = token;
        let mut radix = 10;
        let mut exact = None;
        let mut seen_radix = false;
        while t.starts_with('#') && t.len() >= 2 {
            match t.as_bytes()[1].to_ascii_lowercase() {
                b'e' | b'i' if exact.is_none() => {
                    exact = Some(t.as_bytes()[1].eq_ignore_ascii_case(&b'e'))
                }
                b'b' | b'o' | b'd' | b'x' if !seen_radix => {
                    radix = match t.as_bytes()[1].to_ascii_lowercase() {
                        b'b' => 2,
                        b'o' => 8,
                        b'x' => 16,
                        _ => 10,
                    };
                    seen_radix = true;
                }
                _ => return Err(Error::new(ErrorKind::Reader, "Invalid numeric prefix")),
            }
            t = &t[2..];
        }
        let bad = || Error::new(ErrorKind::Reader, "Invalid number syntax");
        let prefix = &original[..original.len() - t.len()];
        let component = |text: &str| -> Result<Self> {
            let value = Self::parse(&format!("{prefix}{text}"), bits)?.ok_or_else(bad)?;
            if matches!(value, Self::Complex(_)) {
                return Err(bad());
            }
            Ok(value)
        };
        if let Some((radius, angle)) = t.split_once('@') {
            if angle.contains('@') {
                return Err(bad());
            }
            return Ok(Some(crate::complex::polar(
                component(radius)?,
                component(angle)?,
            )?));
        }
        if let Some(body) = t.strip_suffix(['i', 'I']) {
            let starts = body
                .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
                || !prefix.is_empty();
            if starts {
                let mut split = None;
                for (index, ch) in body.char_indices().skip(1) {
                    if matches!(ch, '+' | '-')
                        && !(radix == 10
                            && matches!(
                                body.as_bytes()[index - 1],
                                b'e' | b'E' | b's' | b'S' | b'f' | b'F' | b'd' | b'D' | b'l' | b'L'
                            ))
                    {
                        split = Some(index);
                    }
                }
                let (real, imag) = if let Some(index) = split {
                    (component(&body[..index])?, &body[index..])
                } else if body.starts_with(['+', '-']) {
                    (Self::integer(0), body)
                } else {
                    return Err(bad());
                };
                let imag = component(match imag {
                    "+" => "+1",
                    "-" => "-1",
                    other => other,
                })?;
                return Ok(Some(Self::rectangular(real, imag)?));
            }
        }
        if let Some((value, precision)) = t.split_once('|') {
            if precision.is_empty() || !precision.bytes().all(|c| c.is_ascii_digit()) {
                return Err(bad());
            }
            t = value;
        }
        let lower = t.to_ascii_lowercase();
        if matches!(lower.as_str(), "+inf.0" | "-inf.0" | "+nan.0" | "-nan.0") {
            if exact == Some(true) || radix != 10 {
                return Err(Error::new(
                    ErrorKind::Reader,
                    "Invalid exact nonfinite number",
                ));
            }
            return Ok(Some(Self::Inexact(match lower.as_str() {
                "+inf.0" => f64::INFINITY,
                "-inf.0" => f64::NEG_INFINITY,
                _ => f64::NAN,
            })));
        }
        let numeric = t.chars().next().is_some_and(|c| c.is_ascii_digit())
            || t.strip_prefix(['+', '-'])
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit() || c == '.'))
            || t.starts_with('.') && t[1..].starts_with(|c: char| c.is_ascii_digit())
            || original.starts_with('#');
        if !numeric {
            return Ok(None);
        }
        let bad = || {
            Error::new(
                ErrorKind::Reader,
                "Invalid number syntax (complex numbers pending)",
            )
        };
        let integer = |s: &str| BigInt::parse_bytes(s.as_bytes(), radix).ok_or_else(bad);
        let rational = if let Some((a, b)) = t.split_once('/') {
            let n = integer(a)?;
            let d = integer(b)?;
            if d.is_zero() {
                return Err(bad());
            }
            BigRational::new(n, d)
        } else if radix == 10 && t.contains(['.', 'e', 'E', 's', 'S', 'f', 'F', 'd', 'D', 'l', 'L'])
        {
            let normalized = t.replace(['s', 'S', 'f', 'F', 'd', 'D', 'l', 'L'], "e");
            let t = normalized.as_str();
            if exact != Some(true) {
                return Ok(Some(Self::Inexact(t.parse().map_err(|_| bad())?)));
            }
            let (mantissa, exp) = if let Some((m, e)) = t.split_once(['e', 'E']) {
                (m, e.parse::<i32>().map_err(|_| bad())?)
            } else {
                (t, 0)
            };
            let (a, b) = mantissa.split_once('.').unwrap_or((mantissa, ""));
            if !b.chars().all(|c| c.is_ascii_digit()) {
                return Err(bad());
            }
            let scale = exp.checked_sub(b.len() as i32).ok_or_else(bad)?;
            if scale.unsigned_abs() as u64 > bits {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Numeric exponent exceeds limit",
                ));
            }
            let n = integer(&format!("{a}{b}"))?;
            let pow = BigInt::from(10).pow(scale.unsigned_abs());
            if scale >= 0 {
                BigRational::from_integer(n * pow)
            } else {
                BigRational::new(n, pow)
            }
        } else {
            BigRational::from_integer(integer(t)?)
        };
        let value = Self::Exact(rational).bounded(bits)?;
        Ok(Some(if exact == Some(false) {
            Self::Inexact(value.as_f64())
        } else {
            value
        }))
    }
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Self::Complex(parts) => {
                parts.0.bytes() + parts.1.bytes() + core::mem::size_of::<(Self, Self)>()
            }
            Self::Inexact(_) => 8,
            Self::Exact(v) => {
                (v.numer().bits().div_ceil(8) + v.denom().bits().div_ceil(8)) as usize
            }
        }
    }
    pub(crate) fn is_zero(&self) -> bool {
        match self {
            Self::Complex(parts) => parts.0.is_zero() && parts.1.is_zero(),
            Self::Exact(v) => v.is_zero(),
            Self::Inexact(v) => *v == 0.0,
        }
    }
    pub(crate) fn one() -> Self {
        Self::Exact(BigRational::one())
    }
    pub(crate) fn is_exact(&self) -> bool {
        match self {
            Self::Exact(_) => true,
            Self::Inexact(_) => false,
            Self::Complex(parts) => parts.0.is_exact() && parts.1.is_exact(),
        }
    }
    pub(crate) fn real(&self) -> Result<&Self> {
        if matches!(self, Self::Complex(_)) {
            Err(Error::new(ErrorKind::Assertion, "Expected real number"))
        } else {
            Ok(self)
        }
    }
    pub(crate) fn parts(&self) -> (Self, Self) {
        match self {
            Self::Complex(parts) => (*parts).as_ref().clone(),
            n => (n.clone(), Self::integer(0)),
        }
    }
    pub(crate) fn rectangular(mut re: Self, mut im: Self) -> Result<Self> {
        re.real()?;
        im.real()?;
        if im.is_exact() && im.is_zero() {
            return Ok(re);
        }
        if !re.is_exact() || !im.is_exact() {
            re = Self::Inexact(re.as_f64());
            im = Self::Inexact(im.as_f64());
        }
        Ok(Self::Complex(Box::new((re, im))))
    }
    pub(crate) fn converted(&self, exact: bool) -> Result<Self> {
        match self {
            Self::Complex(parts) => {
                Self::rectangular(parts.0.converted(exact)?, parts.1.converted(exact)?)
            }
            _ if !exact => Ok(Self::Inexact(self.as_f64())),
            Self::Exact(_) => Ok(self.clone()),
            Self::Inexact(n) => BigRational::from_float(*n).map(Self::Exact).ok_or_else(|| {
                Error::new(ErrorKind::Assertion, "Nonfinite number has no exact value")
            }),
        }
    }
    pub(crate) fn negated(&self) -> Self {
        match self {
            Self::Exact(n) => Self::Exact(-n),
            Self::Inexact(n) => Self::Inexact(-n),
            Self::Complex(parts) => Self::Complex(Box::new((parts.0.negated(), parts.1.negated()))),
        }
    }
    pub(crate) fn numeric_equal(&self, other: &Self) -> bool {
        let (a, b) = self.parts();
        let (c, d) = other.parts();
        a.compare(&c) == Some(Ordering::Equal) && b.compare(&d) == Some(Ordering::Equal)
    }
    pub(crate) fn equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a == b,
            (Self::Inexact(a), Self::Inexact(b)) => a.to_bits() == b.to_bits(),
            (Self::Complex(a), Self::Complex(b)) => a.0.equivalent(&b.0) && a.1.equivalent(&b.1),
            _ => false,
        }
    }
}
