// Derived from fdlibm s_sin.c, s_cos.c, k_sin.c, k_cos.c, e_rem_pio2.c,
// and k_rem_pio2.c, https://netlib.org/fdlibm/.
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// Developed at SunSoft, a Sun Microsystems, Inc. business.
// Permission to use, copy, modify, and distribute this software is freely
// granted, provided that this notice is preserved.
// Keep the original binary64 evaluation order for JVM StrictMath compatibility.
#![allow(clippy::excessive_precision, clippy::needless_range_loop)]

const S1: f64 = -1.66666666666666324348e-01;
const S2: f64 = 8.33333333332248946124e-03;
const S3: f64 = -1.98412698298579493134e-04;
const S4: f64 = 2.75573137070700676789e-06;
const S5: f64 = -2.50507602534068634195e-08;
const S6: f64 = 1.58969099521155010221e-10;
const C1: f64 = 4.16666666666666019037e-02;
const C2: f64 = -1.38888888888741095749e-03;
const C3: f64 = 2.48015872894767294178e-05;
const C4: f64 = -2.75573143513906633035e-07;
const C5: f64 = 2.08757232129817482790e-09;
const C6: f64 = -1.13596475577881948265e-11;
const INV_PIO2: f64 = f64::from_bits(0x3fe45f306dc9c883);
const PIO2_1: f64 = 1.57079632673412561417e+00;
const PIO2_1T: f64 = 6.07710050650619224932e-11;
const PIO2_2: f64 = 6.07710050630396597660e-11;
const PIO2_2T: f64 = 2.02226624879595063154e-21;
const PIO2_3: f64 = 2.02226624871116645580e-21;
const PIO2_3T: f64 = 8.47842766036889956997e-32;
const TWO24: f64 = 16777216.0;
const TWO_NEG24: f64 = 5.96046447753906250000e-08;
const NPIO2_HW: [u32; 32] = [
    0x3ff921fb, 0x400921fb, 0x4012d97c, 0x401921fb, 0x401f6a7a, 0x4022d97c, 0x4025fdbb, 0x402921fb,
    0x402c463a, 0x402f6a7a, 0x4031475c, 0x4032d97c, 0x40346b9c, 0x4035fdbb, 0x40378fdb, 0x403921fb,
    0x403ab41b, 0x403c463a, 0x403dd85a, 0x403f6a7a, 0x40407e4c, 0x4041475c, 0x4042106c, 0x4042d97c,
    0x4043a28c, 0x40446b9c, 0x404534ac, 0x4045fdbb, 0x4046c6cb, 0x40478fdb, 0x404858eb, 0x404921fb,
];
const TWO_OVER_PI: [i32; 66] = [
    0xa2f983, 0x6e4e44, 0x1529fc, 0x2757d1, 0xf534dd, 0xc0db62, 0x95993c, 0x439041, 0xfe5163,
    0xabdebb, 0xc561b7, 0x246e3a, 0x424dd2, 0xe00649, 0x2eea09, 0xd1921c, 0xfe1deb, 0x1cb129,
    0xa73ee8, 0x8235f5, 0x2ebb44, 0x84e99c, 0x7026b4, 0x5f7e41, 0x3991d6, 0x398353, 0x39f49c,
    0x845f8b, 0xbdf928, 0x3b1ff8, 0x97ffde, 0x05980f, 0xef2f11, 0x8b5a0a, 0x6d1f6d, 0x367ecf,
    0x27cb09, 0xb74f46, 0x3f669e, 0x5fea2d, 0x7527ba, 0xc7ebe5, 0xf17b3d, 0x0739f7, 0x8a5292,
    0xea6bfb, 0x5fb11f, 0x8d5d08, 0x560330, 0x46fc7b, 0x6babf0, 0xcfbc20, 0x9af436, 0x1da9e3,
    0x91615e, 0xe61b08, 0x659985, 0x5f14a0, 0x68408d, 0xffd880, 0x4d7327, 0x310606, 0x1556ca,
    0x73a8c9, 0x60e27b, 0xc08c6b,
];
const PIO2: [f64; 8] = [
    1.57079625129699707031e+00,
    7.54978941586159635335e-08,
    5.39030252995776476554e-15,
    3.28200341580791294123e-22,
    1.27065575308067607349e-29,
    1.22933308981111328932e-36,
    2.73370053816464559624e-44,
    2.16741683877804819444e-51,
];

fn high(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32 & 0x7fffffff
}
fn kernel_sin(x: f64, y: f64, tail: bool) -> f64 {
    if high(x) < 0x3e400000 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    if tail {
        x - ((z * (0.5 * y - v * r) - y) - v * S1)
    } else {
        x + v * (S1 + z * r)
    }
}
fn kernel_cos(x: f64, y: f64) -> f64 {
    let ix = high(x);
    if ix < 0x3e400000 {
        return 1.0;
    }
    let z = x * x;
    let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    if ix < 0x3fd33333 {
        1.0 - (0.5 * z - (z * r - x * y))
    } else {
        let qx = if ix > 0x3fe90000 {
            0.28125
        } else {
            f64::from_bits(u64::from(ix - 0x00200000) << 32)
        };
        let hz = 0.5 * z - qx;
        let a = 1.0 - qx;
        a - (hz - (z * r - x * y))
    }
}

// fdlibm's 64-bit-precision reduction (prec=2); fixed work arrays.
fn reduce_large(x: &[f64], e0: i32) -> (i32, f64, f64) {
    const JK: usize = 4;
    let jx = x.len() - 1;
    let jv = ((e0 - 3) / 24).max(0) as usize;
    let mut q0 = e0 - 24 * (jv as i32 + 1);
    let mut f = [0.0; 20];
    let mut fq = [0.0; 20];
    let mut q = [0.0; 20];
    let mut iq = [0i32; 20];
    for i in 0..=jx + JK {
        let j = jv as i32 - jx as i32 + i as i32;
        f[i] = if j < 0 {
            0.0
        } else {
            f64::from(TWO_OVER_PI[j as usize])
        };
    }
    for i in 0..=JK {
        for j in 0..=jx {
            q[i] += x[j] * f[jx + i - j];
        }
    }
    let mut jz = JK;
    let (mut z, mut n, mut ih);
    loop {
        z = q[jz];
        for (i, j) in (1..=jz).rev().enumerate() {
            let fw = (TWO_NEG24 * z) as i32 as f64;
            iq[i] = (z - TWO24 * fw) as i32;
            z = q[j - 1] + fw;
        }
        z = libm::scalbn(z, q0);
        z -= 8.0 * libm::floor(z * 0.125);
        n = z as i32;
        z -= f64::from(n);
        ih = 0;
        if q0 > 0 {
            let i = iq[jz - 1] >> (24 - q0);
            n += i;
            iq[jz - 1] -= i << (24 - q0);
            ih = iq[jz - 1] >> (23 - q0);
        } else if q0 == 0 {
            ih = iq[jz - 1] >> 23;
        } else if z >= 0.5 {
            ih = 2;
        }
        if ih > 0 {
            n += 1;
            let mut carry = 0;
            for item in &mut iq[..jz] {
                if carry == 0 {
                    if *item != 0 {
                        carry = 1;
                        *item = 0x1000000 - *item;
                    }
                } else {
                    *item = 0xffffff - *item;
                }
            }
            match q0 {
                1 => iq[jz - 1] &= 0x7fffff,
                2 => iq[jz - 1] &= 0x3fffff,
                _ => {}
            }
            if ih == 2 {
                z = 1.0 - z;
                if carry != 0 {
                    z -= libm::scalbn(1.0, q0);
                }
            }
        }
        if z == 0.0 && iq[JK..jz].iter().all(|item| *item == 0) {
            let mut k = 1;
            while iq[JK - k] == 0 {
                k += 1;
            }
            for i in jz + 1..=jz + k {
                f[jx + i] = f64::from(TWO_OVER_PI[jv + i]);
                let mut fw = 0.0;
                for j in 0..=jx {
                    fw += x[j] * f[jx + i - j];
                }
                q[i] = fw;
            }
            jz += k;
            continue;
        }
        break;
    }
    if z == 0.0 {
        jz -= 1;
        q0 -= 24;
        while iq[jz] == 0 {
            jz -= 1;
            q0 -= 24;
        }
    } else {
        z = libm::scalbn(z, -q0);
        if z >= TWO24 {
            let fw = (TWO_NEG24 * z) as i32 as f64;
            iq[jz] = (z - TWO24 * fw) as i32;
            jz += 1;
            q0 += 24;
            iq[jz] = fw as i32;
        } else {
            iq[jz] = z as i32;
        }
    }
    let mut fw = libm::scalbn(1.0, q0);
    for i in (0..=jz).rev() {
        q[i] = fw * f64::from(iq[i]);
        fw *= TWO_NEG24;
    }
    for i in (0..=jz).rev() {
        let mut fw = 0.0;
        for k in 0..=JK.min(jz - i) {
            fw += PIO2[k] * q[i + k];
        }
        fq[jz - i] = fw;
    }
    let mut fw = 0.0;
    for i in (0..=jz).rev() {
        fw += fq[i];
    }
    let y0 = if ih == 0 { fw } else { -fw };
    fw = fq[0] - fw;
    for i in 1..=jz {
        fw += fq[i];
    }
    (n & 7, y0, if ih == 0 { fw } else { -fw })
}

fn reduce(x: f64) -> (i32, f64, f64) {
    let ix = high(x);
    if ix <= 0x3fe921fb {
        return (0, x, 0.0);
    }
    if ix < 0x4002d97c {
        let sign = if x.is_sign_negative() { -1.0 } else { 1.0 };
        let mut z = x - sign * PIO2_1;
        let tail = if ix == 0x3ff921fb {
            z -= sign * PIO2_2;
            PIO2_2T
        } else {
            PIO2_1T
        };
        let y0 = z - sign * tail;
        return (sign as i32, y0, (z - y0) - sign * tail);
    }
    if ix <= 0x413921fb {
        let mut t = x.abs();
        let n = (t * INV_PIO2 + 0.5) as i32;
        let fn_ = f64::from(n);
        let mut r = t - fn_ * PIO2_1;
        let mut w = fn_ * PIO2_1T;
        let mut y0 = r - w;
        if n >= 32 || ix == NPIO2_HW[n as usize - 1] {
            let exponent = (ix >> 20) as i32;
            if exponent - (high(y0) >> 20) as i32 > 16 {
                t = r;
                w = fn_ * PIO2_2;
                r = t - w;
                w = fn_ * PIO2_2T - ((t - r) - w);
                y0 = r - w;
                if exponent - (high(y0) >> 20) as i32 > 49 {
                    t = r;
                    w = fn_ * PIO2_3;
                    r = t - w;
                    w = fn_ * PIO2_3T - ((t - r) - w);
                    y0 = r - w;
                }
            }
        }
        let y1 = (r - y0) - w;
        return if x.is_sign_negative() {
            (-n, -y0, -y1)
        } else {
            (n, y0, y1)
        };
    }
    let e0 = (ix >> 20) as i32 - 1046;
    let mut z = f64::from_bits((x.to_bits() & 0x000fffffffffffff) | (1046u64 << 52));
    let mut tx = [0.0; 3];
    for i in 0..2 {
        tx[i] = z as i32 as f64;
        z = (z - tx[i]) * TWO24;
    }
    tx[2] = z;
    let mut nx = 3;
    while tx[nx - 1] == 0.0 {
        nx -= 1;
    }
    let (n, y0, y1) = reduce_large(&tx[..nx], e0);
    if x.is_sign_negative() {
        (-n, -y0, -y1)
    } else {
        (n, y0, y1)
    }
}

// Match the raw binary64 result of the reference StrictMath functions. A NaN
// operand keeps its sign and payload and gains the quiet bit.
pub(crate) fn nonfinite_nan(x: f64) -> f64 {
    debug_assert!(!x.is_finite());
    if x.is_infinite() {
        f64::from_bits(0xfff8_0000_0000_0000)
    } else {
        f64::from_bits(x.to_bits() | (1 << 51))
    }
}

pub(crate) fn sin(x: f64) -> f64 {
    if !x.is_finite() {
        return nonfinite_nan(x);
    }
    if high(x) <= 0x3fe921fb {
        return kernel_sin(x, 0.0, false);
    }
    let (n, y0, y1) = reduce(x);
    match n & 3 {
        0 => kernel_sin(y0, y1, true),
        1 => kernel_cos(y0, y1),
        2 => -kernel_sin(y0, y1, true),
        _ => -kernel_cos(y0, y1),
    }
}
pub(crate) fn cos(x: f64) -> f64 {
    if !x.is_finite() {
        return nonfinite_nan(x);
    }
    if high(x) <= 0x3fe921fb {
        return kernel_cos(x, 0.0);
    }
    let (n, y0, y1) = reduce(x);
    match n & 3 {
        0 => kernel_cos(y0, y1),
        1 => -kernel_sin(y0, y1, true),
        2 => -kernel_cos(y0, y1),
        _ => kernel_sin(y0, y1, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonfinite_sine_and_cosine_match_reference_nan_bits() {
        for (input, expected) in [
            (0x7ff0_0000_0000_0000, 0xfff8_0000_0000_0000),
            (0xfff0_0000_0000_0000, 0xfff8_0000_0000_0000),
            (0x7ff0_0000_0000_0042, 0x7ff8_0000_0000_0042),
            (0xfff0_1234_5678_0001, 0xfff8_1234_5678_0001),
            (0xfff8_0000_0000_0001, 0xfff8_0000_0000_0001),
        ] {
            let x = f64::from_bits(input);
            assert_eq!(sin(x).to_bits(), expected);
            assert_eq!(cos(x).to_bits(), expected);
        }
    }

    #[test]
    fn reductions_cover_every_binary64_exponent_and_preserve_symmetry() {
        for exponent in 0..2047u64 {
            for mantissa in [0, 1, 0x5555555555555, 0xfffffffffffff] {
                let bits = exponent << 52 | mantissa;
                let x = f64::from_bits(bits);
                let s = sin(x);
                let c = cos(x);
                assert!(s.is_finite() && c.is_finite(), "{bits:x}");
                assert!(s.abs() <= 1.0 && c.abs() <= 1.0, "{bits:x}");
                assert_eq!(cos(-x).to_bits(), c.to_bits(), "{bits:x}");
                assert_eq!(sin(-x).to_bits(), (-s).to_bits(), "{bits:x}");
                assert!(
                    (s * s + c * c - 1.0).abs() <= 4.0 * f64::EPSILON,
                    "{bits:x}"
                );
            }
        }
        assert_eq!(sin(-0.0).to_bits(), (-0.0f64).to_bits());
        assert_eq!(cos(-0.0), 1.0);
        for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert!(sin(value).is_nan());
            assert!(cos(value).is_nan());
        }
    }
}
