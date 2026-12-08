use crate::{Error, Result};
use alloc::string::String;
use core::fmt::Write;

#[derive(Clone, Copy)]
struct Dyadic {
    m: u64,
    e: i32,
}

impl Dyadic {
    fn below(self, narrow_at_power: bool) -> Self {
        let shift = if narrow_at_power { 2 } else { 1 };
        Self {
            m: (self.m << shift) - 1,
            e: self.e - shift,
        }
    }
    fn above(self) -> Self {
        Self {
            m: 2 * self.m + 1,
            e: self.e - 1,
        }
    }
    // First/last value on the unbounded-exponent, width-bit grid inside a binary64 midpoint.
    fn inside(self, width: u32, lower: bool, closed: bool) -> Self {
        let shift = (64 - self.m.leading_zeros()) as i32 - width as i32;
        let (mut m, rem) = if shift > 0 {
            (self.m >> shift, self.m & ((1 << shift) - 1))
        } else {
            (self.m << -shift, 0)
        };
        let mut e = self.e + shift;
        if lower && (rem != 0 || !closed) {
            m += 1;
            if m == 1 << width {
                m >>= 1;
                e += 1;
            }
        } else if !lower && rem == 0 && !closed {
            if m == 1 << (width - 1) {
                m *= 2;
                e -= 1;
            }
            m -= 1;
        }
        Self { m, e }
    }
}

// Decimal candidates have at most 18 significant digits including an upper carry.
// One sticky bit distinguishes an exact candidate from a midpoint with the same prefix.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Prefix {
    exponent: i32,
    head: u64,
    sticky: bool,
}

impl Prefix {
    fn from_dyadic(value: Dyadic) -> Self {
        const BASE: u64 = 1_000_000_000;
        // Even a reduced-precision midpoint of the smallest subnormal needs fewer
        // than 810 decimal digits (at most 55 significand bits and 1129 factors of 5).
        let mut limbs = [0u32; 92];
        let mut n = value.m;
        let mut len = 0;
        while n > 0 {
            limbs[len] = (n % BASE) as u32;
            n /= BASE;
            len += 1;
        }
        let mut steps = value.e.unsigned_abs();
        while steps > 0 {
            let (multiplier, take) = if value.e < 0 {
                let k = steps.min(13);
                (5u32.pow(k), k)
            } else {
                let k = steps.min(30);
                (1u32 << k, k)
            };
            let mut carry = 0;
            for limb in &mut limbs[..len] {
                let product = u64::from(*limb) * u64::from(multiplier) + carry;
                *limb = (product % BASE) as u32;
                carry = product / BASE;
            }
            while carry > 0 {
                limbs[len] = (carry % BASE) as u32;
                len += 1;
                carry /= BASE;
            }
            steps -= take;
        }
        let digits = 9 * (len - 1) + limbs[len - 1].ilog10() as usize + 1;
        let mut head = 0;
        for i in 0..18 {
            head *= 10;
            if i < digits {
                let pos = digits - i - 1;
                head += u64::from(limbs[pos / 9] / 10u32.pow((pos % 9) as u32) % 10);
            }
        }
        let rest = digits.saturating_sub(18);
        let sticky = limbs[..rest / 9].iter().any(|&x| x != 0)
            || limbs[rest / 9] % 10u32.pow((rest % 9) as u32) != 0;
        Self {
            exponent: digits as i32 - 1 + value.e.min(0),
            head,
            sticky,
        }
    }
    fn candidate(&self, digits: u64, place: u64) -> Self {
        let head = digits * place;
        if head == 1_000_000_000_000_000_000 {
            Self {
                exponent: self.exponent + 1,
                head: head / 10,
                sticky: false,
            }
        } else {
            Self {
                exponent: self.exponent,
                head,
                sticky: false,
            }
        }
    }
}

fn emit(
    negative: bool,
    mut m: u64,
    mut scale: i32,
    suffix: Option<(crate::decimal::Precision<'_>, u32)>,
) -> Result<String> {
    while m % 10 == 0 {
        m /= 10;
        scale -= 1;
    }
    let mut digits = [0u8; 18];
    let mut start = digits.len();
    while m != 0 {
        start -= 1;
        digits[start] = b'0' + (m % 10) as u8;
        m /= 10;
    }
    let d = core::str::from_utf8(&digits[start..]).unwrap();
    let exp = d.len() as i32 - scale - 1;
    let mut text = String::new();
    text.try_reserve_exact(48)
        .map_err(|_| Error::allocation_failed("Number text allocation failed"))?;
    if negative {
        text.push('-');
    }
    if !(-3..7).contains(&exp) {
        text.push_str(&d[..1]);
        text.push('.');
        text.push_str(if d.len() == 1 { "0" } else { &d[1..] });
        write!(text, "E{exp}").unwrap();
    } else if exp < 0 {
        text.push_str("0.");
        for _ in 0..-1 - exp {
            text.push('0');
        }
        text.push_str(d);
    } else {
        let point = exp as usize + 1;
        if point >= d.len() {
            text.push_str(d);
            for _ in d.len()..point {
                text.push('0');
            }
            text.push_str(".0");
        } else {
            text.push_str(&d[..point]);
            text.push('.');
            text.push_str(&d[point..]);
        }
    }
    if let Some((precision, width)) = suffix {
        precision.append(&mut text, width)?;
    }
    Ok(text)
}

pub(crate) fn format(
    number: f64,
    precision: Option<crate::decimal::Precision<'_>>,
    charge: &mut impl FnMut(u64, u64) -> Result<()>,
) -> Result<String> {
    debug_assert!(number.is_finite() && number != 0.0);
    let bits = number.to_bits();
    let encoded = ((bits >> 52) & 2047) as i32;
    let fraction = bits & ((1 << 52) - 1);
    let m = if encoded == 0 {
        fraction
    } else {
        fraction | 1 << 52
    };
    let width = match precision {
        Some(p) => p
            .binary_width()
            .max(64 - m.leading_zeros() - m.trailing_zeros()),
        None if encoded == 0 => 64 - m.leading_zeros(),
        None => 53,
    };
    let value = Dyadic {
        m,
        e: encoded.max(1) - 1075,
    };
    let mut low = value.below(encoded > 1 && fraction == 0);
    let mut high = value.above();
    let mut low_closed = m % 2 == 0;
    let mut high_closed = low_closed;
    if width < 53 {
        let first = low.inside(width, true, low_closed);
        let last = high.inside(width, false, high_closed);
        low = first.below(first.m.is_power_of_two());
        high = last.above();
        low_closed = first.m.is_power_of_two() || first.m % 2 == 0;
        high_closed = last.m % 2 == 0;
    }
    charge(128, 2048)?;
    let x = Prefix::from_dyadic(value);
    let left = Prefix::from_dyadic(low);
    let right = Prefix::from_dyadic(high);
    let within = |p: Prefix| {
        (p > left || low_closed && p == left) && (p < right || high_closed && p == right)
    };
    let mut place = 100_000_000_000_000_000;
    for count in 1..=17 {
        if count > 1 {
            charge(128, 2048)?;
        }
        let floor = x.head / place;
        let rem = x.head % place;
        let ceil = floor + u64::from(rem != 0 || x.sticky);
        let lower = within(x.candidate(floor, place));
        let upper = within(x.candidate(ceil, place));
        if lower || upper {
            let closer = rem < place / 2 || rem == place / 2 && !x.sticky && floor % 2 == 0;
            let picked = if lower && (!upper || closer) {
                floor
            } else {
                ceil
            };
            return emit(
                number.is_sign_negative(),
                picked,
                count - 1 - x.exponent,
                if precision.is_some() || encoded == 0 {
                    Some((
                        precision.unwrap_or(crate::decimal::Precision::Small(width)),
                        width,
                    ))
                } else {
                    None
                },
            );
        }
        place /= 10;
    }
    unreachable!("binary64 has a round trip decimal within 17 digits")
}
