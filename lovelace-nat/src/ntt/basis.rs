//! Ordinary product planning and shared digit conversion. Block high
//! products supply their own alignment. Cyclic grids stay fixed.
use super::{
    CRT_RANGE, P1, P2, P3, PARALLEL_NTT_LENGTH, add_mod, convolve_mod, crt_constants,
    crt_reconstruct, mul_mod,
};

const PAIR: u128 = P1 as u128 * P2 as u128;

// TransformBasis.lean: needed gives the lower bound, increasing proves
// that once the envelope fails, wider digits cannot restore safety.
fn width(a: usize, b: usize, n: usize, m: u128) -> Option<usize> {
    let mut w = (a + b).div_ceil(n + 1).max(2);
    while w <= 44 {
        let (x, y) = (a.div_ceil(w), b.div_ceil(w));
        if x + y <= n + 1 {
            return ((x.min(y) as u128) * ((1u128 << w) - 1).pow(2) < m).then_some(w);
        }
        w += 1;
    }
    None
}

fn choose(a: usize, b: usize) -> Option<(usize, usize, bool)> {
    let n = (a.div_ceil(32) + b.div_ceil(32) - 1).next_power_of_two();
    if n < 8192 {
        return None;
    }
    // Three half-length transforms beat two full-length transforms
    // in the butterfly model. Half length requires at least 32 bits.
    width(a, b, n / 2, CRT_RANGE)
        .map(|w| (n / 2, w, true))
        .or_else(|| width(a, b, n, PAIR).map(|w| (n, w, false)))
}

pub(super) fn split(a: &[u64], w: usize) -> Vec<u64> {
    let mut digits = Vec::with_capacity((64 * a.len()).div_ceil(w));
    let (mut buf, mut bits) = (0u128, 0);
    for &x in a {
        buf |= (x as u128) << bits;
        bits += 64;
        while bits >= w {
            digits.push(buf as u64 & ((1 << w) - 1));
            buf >>= w;
            bits -= w;
        }
    }
    if buf != 0 {
        digits.push(buf as u64);
    }
    while digits.last() == Some(&0) {
        digits.pop();
    }
    digits
}

pub(super) fn pack(len: usize, w: usize, coefficient: impl Fn(usize) -> u128) -> Vec<u64> {
    let mut out = Vec::with_capacity((len * w).div_ceil(64) + 1);
    let (mut buf, mut bits, mut carry) = (0u128, 0, 0u128);
    let mut i = 0;
    while i < len || carry != 0 {
        if i < len {
            carry += coefficient(i);
        }
        buf |= (carry & ((1 << w) - 1)) << bits;
        carry >>= w;
        bits += w;
        if bits >= 64 {
            out.push(buf as u64);
            buf >>= 64;
            bits -= 64;
        }
        i += 1;
    }
    if buf != 0 {
        out.push(buf as u64);
    }
    out
}

// On a grid that would otherwise take three 32-bit transforms, use
// the widest safe digits to shorten the bit-reversed spectrum. The
// three-quarter limit is a cost heuristic, not a correctness bound.
fn short_grid(a: usize, b: usize) -> Option<(usize, usize, bool)> {
    let n = (a.div_ceil(32) + b.div_ceil(32) - 1).next_power_of_two();
    if n < 32768 {
        return None;
    }
    let w = (32..=44).rev().find(|&w| {
        let terms = a.min(b).div_ceil(w) as u128;
        terms * ((1u128 << w) - 1).pow(2) < CRT_RANGE
    })?;
    let k = a.div_ceil(w) + b.div_ceil(w) - 1;
    (k * 4 <= 3 * n).then_some((n, w, true))
}

pub(super) fn product(a: &[u64], b: &[u64]) -> Option<Vec<u64>> {
    let bits = |v: &[u64]| 64 * v.len() - v.last().unwrap().leading_zeros() as usize;
    if a.last() == Some(&0) || b.last() == Some(&0) {
        return None;
    }
    let (x_bits, y_bits) = (bits(a), bits(b));
    let standard = choose(x_bits, y_bits);
    let (n, w, third) = standard.or_else(|| short_grid(x_bits, y_bits))?;
    let (a, b) = (split(a, w), split(b, w));
    let len = a.len() + b.len() - 1;
    debug_assert!(len <= n);
    let run = |p| {
        if standard.is_none() {
            super::truncated::product(&a, &b, n, p)
        } else {
            convolve_mod(&a, &b, n, p, None)
        }
    };
    let (x, y, z) = if n >= PARALLEL_NTT_LENGTH && crate::thread_budget() > 1 {
        std::thread::scope(|s| {
            let x = s.spawn(|| run(P1));
            let z = third.then(|| s.spawn(|| run(P3)));
            let y = run(P2);
            (
                x.join().expect("worker"),
                y,
                z.map(|h| h.join().expect("worker")),
            )
        })
    } else {
        (run(P1), run(P2), third.then(|| run(P3)))
    };
    let c = crt_constants();
    Some(if let Some(z) = z {
        pack(len, w, |i| crt_reconstruct(x[i], y[i], z[i], c))
    } else {
        pack(len, w, |i| {
            let t = mul_mod(add_mod(y[i], P2 - x[i], P2), c.inverse_p1_mod_p2, P2);
            (x[i] + P1 * t) as u128
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Nat;
    #[test]
    fn planner_and_strict_bound() {
        assert_eq!(choose(1_063_018, 1_063_018), Some((65536, 33, true)));
        assert_eq!(choose(1_330_000, 1_330_000), Some((131072, 21, false)));
        assert_eq!(choose(1_660_000, 1_660_000), None);
        assert_eq!(choose(65536, 65536), None);
        assert_eq!(width(8, 8, 3, 450), None);
        assert_eq!(width(8, 8, 3, 451), Some(4));
    }
    #[test]
    fn first_width_matches_exhaustive_search() {
        for n in [4096, 8192, 65536, 131072, 262144] {
            for m in [PAIR, CRT_RANGE] {
                for k in 1..=64 {
                    for d in [-1isize, 0, 1] {
                        let a = (n * k / 4usize).wrapping_add_signed(d);
                        let b = (a + 71).min(4194304);
                        let brute = (2..=44).find(|&w| {
                            a.div_ceil(w) + b.div_ceil(w) <= n + 1
                                && (a.min(b).div_ceil(w) as u128) * ((1u128 << w) - 1).pow(2) < m
                        });
                        assert_eq!(width(a, b, n, m), brute);
                    }
                }
            }
        }
    }
    #[test]
    fn crossing_word_boundaries() {
        for w in 2..=44 {
            for top in 0..64 {
                let a = [u64::MAX, 0, 0x123456789abcdef0, 1 << top];
                let digits = split(&a, w);
                assert_eq!(pack(digits.len(), w, |i| digits[i] as u128), a);
            }
        }
    }
    #[test]
    fn adaptive_products_match_schoolbook() {
        for (l, r, third) in [
            (1050, 1050, true),
            (1300, 1300, false),
            (1024, 1600, false),
            (2100, 2100, true),
        ] {
            let a = vec![u64::MAX; l];
            let mut b = vec![u64::MAX; r];
            if l != r {
                for x in b.iter_mut().step_by(3) {
                    *x = 17;
                }
            }
            assert_eq!(choose(64 * l, 64 * r).unwrap().2, third);
            let got = product(&a, &b).unwrap();
            let reference = Nat::from_limbs(a).mul_schoolbook(&Nat::from_limbs(b));
            assert_eq!(got, reference.to_limbs());
        }
    }
}
