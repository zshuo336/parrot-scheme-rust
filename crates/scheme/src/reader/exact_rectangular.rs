use super::{Number, Reader, Result, exact_decimal::ExactDecimal};
use crate::{Error, number::NumericPrefix};
use alloc::boxed::Box;
use core::task::Poll;
use fallible_collections::FallibleBox;

pub(super) struct ExactRectangular {
    body_start: usize,
    cursor: usize,
    split: Option<usize>,
    range: Option<core::ops::Range<usize>>,
    real: Option<Number>,
    decimal: Option<ExactDecimal>,
}

impl ExactRectangular {
    pub(super) fn new(raw: &str) -> Result<Option<Box<Self>>> {
        if !raw.ends_with(['i', 'I']) {
            return Ok(None);
        }
        let Some(prefix) = NumericPrefix::parse(raw, 10) else {
            return Ok(None);
        };
        if prefix.exact != Some(true) || prefix.radix != 10 {
            return Ok(None);
        }
        // Small ordinary literals use the regular parser. A short decimal
        // exponent can nevertheless expand to thousands of digits.
        if raw.len() <= 256
            && !prefix
                .body
                .bytes()
                .any(crate::number::decimal_exponent_marker)
        {
            return Ok(None);
        }
        let body_start = raw.len() - prefix.body.len();
        let state = Self {
            body_start,
            cursor: body_start,
            split: None,
            range: None,
            real: None,
            decimal: None,
        };
        <Box<Self> as FallibleBox<Self>>::try_new(state)
            .map(Some)
            .map_err(|_| Error::allocation_failed("Complex number reader allocation failed"))
    }

    fn start_component(&mut self, raw: &str, range: core::ops::Range<usize>) {
        self.decimal = ExactDecimal::from_body(&raw[range.clone()], 0);
        self.range = Some(range);
    }

    pub(super) fn read(&mut self, raw: &str, reader: &Reader<'_>) -> Result<Poll<Option<Number>>> {
        if let Some(cancel) = reader.cancellation {
            cancel.check()?;
        }
        let end = raw.len() - 1;
        let Some(range) = &self.range else {
            let bytes = raw.as_bytes();
            let stop = (self.cursor + 256).min(end);
            while self.cursor < stop {
                let i = self.cursor;
                self.cursor += 1;
                if bytes[i] == b'@' {
                    return Ok(Poll::Ready(None));
                }
                if i > self.body_start
                    && matches!(bytes[i], b'+' | b'-')
                    && !crate::number::decimal_exponent_marker(bytes[i - 1])
                {
                    self.split = Some(i);
                }
            }
            if stop < end {
                return Ok(Poll::Pending);
            }
            let first_end = match self.split {
                Some(split) => split,
                None if raw[self.body_start..end].starts_with(['+', '-']) => {
                    self.real = Some(Number::integer(0));
                    end
                }
                None => return Ok(Poll::Ready(None)),
            };
            Number::charge_parse(raw, reader.budget, reader.cancellation)?;
            self.start_component(raw, self.body_start..first_end);
            return Ok(Poll::Pending);
        };
        let component = &raw[range.clone()];
        let decimal = match &mut self.decimal {
            Some(state) => match state.read(component, reader)? {
                Poll::Pending => return Ok(Poll::Pending),
                Poll::Ready(value) => value,
            },
            None => None,
        };
        let value = match decimal {
            Some(value) => value,
            None => {
                let text = match (self.real.is_some(), component) {
                    (true, "+") => "+1",
                    (true, "-") => "-1",
                    _ => component,
                };
                Number::parse_real(
                    text,
                    10,
                    Some(true),
                    reader.limits.exact_bits(),
                    reader.budget,
                    reader.cancellation,
                )?
            }
        };
        if let Some(real) = self.real.take() {
            return Ok(Poll::Ready(Some(Number::rectangular(real, value)?)));
        }
        let imag_start = range.end;
        self.real = Some(value);
        self.start_component(raw, imag_start..end);
        Ok(Poll::Pending)
    }
}
