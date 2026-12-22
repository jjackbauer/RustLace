//! Independent residue classes after bit reversal. See Partitions.lean.
use super::{P1, P2, P3, ROOT, mul_mod, pow_mod};

// Quarter-stage time is modeled as n units. Each helper adds a launch,
// join and scheduling charge in the same units.
const LAUNCH: usize = 1 << 18;

pub(super) fn parts(n: usize, available: usize) -> usize {
    let d = n.ilog2() as usize;
    if available >= 4 && 4 * n + 2 * LAUNCH < d * n {
        4
    } else if available >= 2 && 2 * n + LAUNCH < 2 * d * n {
        2
    } else {
        1
    }
}

pub(super) fn ntt(values: &mut [u64], prime: u64, inverse: bool, lanes: usize) {
    let n = values.len();
    if n <= 1 {
        return;
    }
    debug_assert!(n.is_power_of_two());
    let count = parts(n, crate::thread_budget() / lanes);
    // Keep the modulus constant through each butterfly loop.
    match prime {
        P1 => transform::<P1>(values, inverse, count),
        P2 => transform::<P2>(values, inverse, count),
        P3 => transform::<P3>(values, inverse, count),
        _ => unreachable!("unknown transform modulus"),
    }
}

fn transform<const P: u64>(values: &mut [u64], inverse: bool, count: usize) {
    run::<P>(values, inverse, count, values.len())
}

pub(super) fn inverse_prefix(values: &mut [u64], prime: u64, keep: usize) {
    let n = values.len();
    if n <= 1 {
        return;
    }
    debug_assert!(keep > n / 2 && keep <= n);
    let count = parts(n, crate::thread_budget() / 3);
    match prime {
        P1 => run::<P1>(values, true, count, keep),
        P2 => run::<P2>(values, true, count, keep),
        P3 => run::<P3>(values, true, count, keep),
        _ => unreachable!(),
    }
}

fn run<const P: u64>(values: &mut [u64], inverse: bool, count: usize, keep: usize) {
    let n = values.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            values.swap(i, j);
        }
    }
    finish::<P>(values, inverse, count, 2, keep);
}

pub(super) fn finish<const P: u64>(
    values: &mut [u64],
    inverse: bool,
    count: usize,
    start: usize,
    keep: usize,
) {
    let n = values.len();
    debug_assert!(n / count >= start / 2);
    let width = n / count;
    if count == 1 {
        limited::<P>(values, start, inverse, keep);
    } else {
        // Every stage through width is local. One join before all
        // cross-region stages, with no barriers inside the local work.
        let (first, rest) = values.split_at_mut(width);
        std::thread::scope(|scope| {
            for piece in rest.chunks_exact_mut(width) {
                scope.spawn(move || stages::<P>(piece, start, inverse));
            }
            stages::<P>(first, start, inverse);
        });
        limited::<P>(values, 2 * width, inverse, keep);
    }
    // Restore canonical residues before exposing spectra or CRT inputs.
    if inverse {
        let scale = factor::<P>(pow_mod(n as u64, P - 2, P));
        for v in &mut values[..keep] {
            *v = residue::<P>(*v, scale);
        }
    } else {
        for v in values {
            *v %= P;
        }
    }
}

// See LazyButterfly.lean. After d stages the representative is below
// (d+1)P. A canonical twist times any value below 18P fits in u64.
const WINDOW: u32 = 17;
const TABLE_LOG: usize = 18;

// Reciprocal.lean: c = ceil(2^64 * w / P) makes the quotient exact
// for x < 18P. Its low product word encodes the remainder.
#[inline]
fn factor<const P: u64>(w: u64) -> u64 {
    debug_assert!(w < P);
    (u128::from(w) << 64).div_ceil(u128::from(P)) as u64
}

#[inline]
pub(super) fn residue<const P: u64>(x: u64, c: u64) -> u64 {
    debug_assert!(x < 18 * P);
    ((u128::from(x.wrapping_mul(c)) * u128::from(P)) >> 64) as u64
}

pub(super) fn powers<const P: u64>(len: usize, inverse: bool) -> std::borrow::Cow<'static, [u64]> {
    use std::{borrow::Cow, sync::OnceLock};
    type Row = [OnceLock<Vec<u64>>; TABLE_LOG];
    static TABLE: [Row; 6] = [const { [const { OnceLock::new() }; TABLE_LOG] }; 6];
    let build = || {
        let mut root = pow_mod(ROOT, (P - 1) / len as u64, P);
        if inverse {
            root = pow_mod(root, P - 2, P);
        }
        let mut t = 1;
        (0..len / 2)
            .map(|_| {
                let value = factor::<P>(t);
                t = mul_mod(t, root, P);
                value
            })
            .collect()
    };
    let index = len.ilog2() as usize - 1;
    if index >= TABLE_LOG {
        return Cow::Owned(build());
    }
    let row = match P {
        P1 => 0,
        P2 => 2,
        P3 => 4,
        _ => unreachable!(),
    };
    Cow::Borrowed(TABLE[row + usize::from(inverse)][index].get_or_init(build))
}

fn stages<const P: u64>(values: &mut [u64], len: usize, inverse: bool) {
    limited::<P>(values, len, inverse, values.len())
}

// Reciprocal.stage proves that discarding 30 bits and rounding up
// preserves the residue for inputs to stages 1..=17. The final scale
// can consume 18P representatives and must keep the wide product.
#[cfg(test)]
#[inline]
fn stage_residue<const P: u64>(x: u64, c: u64) -> u64 {
    debug_assert!(x < 17 * P);
    (((x.wrapping_mul(c) >> 30) + 1) * P) >> 34
}

fn limited<const P: u64>(values: &mut [u64], mut len: usize, inverse: bool, keep: usize) {
    // The first two dense stages have three unity factors per quartet.
    // Keep their intermediate sums in registers. Pruned starts skip this.
    if len == 2 && values.len() >= 8 {
        let twist = powers::<P>(4, inverse)[1];
        for v in values.chunks_exact_mut(4) {
            let (a, b, c, d) = (v[0], v[1], v[2], v[3]);
            debug_assert!(a < P && b < P && c < P && d < P);
            let even = a + b;
            let odd = a + P - b;
            let sum = if c + d >= P { c + d - P } else { c + d };
            let diff = residue::<P>(c + P - d, twist);
            v[0] = even + sum;
            v[1] = odd + diff;
            v[2] = even + P - sum;
            v[3] = odd + P - diff;
        }
        len = 8;
    }
    while len <= values.len() {
        // Use the global stage width so partition joins never reset the
        // count. At most 21 stages are supported, so one checkpoint suffices.
        if len == 1 << (WINDOW + 1) {
            for v in &mut *values {
                *v %= P;
            }
        }
        let twists = powers::<P>(len, inverse);
        // Only the last stage has no subsequent dependencies. Compute
        // both branches through keep-half, then just the low outputs.
        if len == values.len() && keep < len {
            let half = len / 2;
            let k = keep - half;
            let (lo, hi) = values.split_at_mut(half);
            for i in 0..k {
                let even = lo[i];
                let odd = residue::<P>(hi[i], twists[i]);
                lo[i] = even + odd;
                hi[i] = even + P - odd;
            }
            for i in k..half {
                lo[i] += residue::<P>(hi[i], twists[i]);
            }
            break;
        }
        for block in values.chunks_exact_mut(len) {
            let (low, high) = block.split_at_mut(len / 2);
            for ((a, b), &twist) in low.iter_mut().zip(high).zip(twists.iter()) {
                let even = *a;
                let odd = residue::<P>(*b, twist);
                *a = even + odd;
                *b = even + P - odd;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Nat, PreparedDivisor};

    fn check_factor<const P: u64>() {
        let verify = |x: u64, w: u64| {
            let c = factor::<P>(w);
            let product = u128::from(x) * u128::from(w);
            if x < 17 * P {
                assert_eq!(stage_residue::<P>(x, c), (product % u128::from(P)) as u64);
            }
            assert_eq!(residue::<P>(x, c), (product % u128::from(P)) as u64);
            assert_eq!(
                (u128::from(x) * u128::from(c)) >> 64,
                product / u128::from(P)
            );
        };
        for w in [0, 1, P / 2, P - 2, P - 1] {
            for k in 0..18 {
                for r in [0, 1, P / 2, P - 1] {
                    verify(k * P + r, w);
                }
            }
        }
        let mut x = 0xd217_ab13_48fe_b53cu64;
        for _ in 0..20_000 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            verify(x % (18 * P), x.rotate_left(27) % P);
        }
    }

    #[test]
    fn exact_reciprocals_cover_lazy_inputs() {
        check_factor::<P1>();
        check_factor::<P2>();
        check_factor::<P3>();
        // The next interval is unsafe even with wrapping multiplication.
        let x = 19 * P2 - 1;
        let w = 447_316_785;
        let low = x.wrapping_mul(factor::<P2>(w));
        let result = (u128::from(low) * u128::from(P2)) >> 64;
        assert_eq!(result, (u128::from(x) * u128::from(w)) % u128::from(P2) + 1);
    }

    #[test]
    fn prefix_is_not_an_inverse_scale_replacement() {
        let x = 18_081_644_559u64;
        let c = factor::<P2>(447_316_785);
        let rounded = (((x.wrapping_mul(c) >> 30) + 1) * P2) >> 34;
        assert_eq!(rounded, residue::<P2>(x, c) + 1);
    }

    #[test]
    fn interval_limit_and_global_checkpoint() {
        let mut a = vec![0; 1 << WINDOW];
        a[0] = P2 - 1;
        stages::<P2>(&mut a, 2, false);
        assert_eq!(a[a.len() - 1], 18 * P2 - 1);
        assert!(a.iter().all(|&x| x % P2 == P2 - 1));
        // The next stage starts at a partition boundary. Its reset must
        // happen before multiplying by an arbitrary root power.
        a.resize(1 << (WINDOW + 1), 18 * P2 - 1);
        stages::<P2>(&mut a, 1 << (WINDOW + 1), false);
        assert!(a.iter().all(|&x| x < 2 * P2));

        // An impulse with no checkpoint would reach 19P-1 on the last
        // minus path. Even a canonical inverse scale can then overflow.
        let scale = pow_mod(a.len() as u64, P2 - 2, P2);
        assert_eq!(scale, 1_004_531_977);
        assert!((19 * P2 - 1).checked_mul(scale).is_none());
        a.fill(0);
        a[0] = P2 - 1;
        transform::<P2>(&mut a, true, 2);
        assert!(a.iter().all(|&v| v == P2 - scale));
    }

    #[test]
    fn cached_powers_and_owned_fallback_round_trip() {
        for d in [17, 18, 19] {
            let n = 1usize << d;
            let mut v: Vec<_> = (0..n)
                .map(|i| if i % 3 == 0 { P2 - 1 } else { i as u64 })
                .collect();
            let original = v.clone();
            transform::<P2>(&mut v, false, 4);
            assert!(v.iter().all(|&x| x < P2));
            transform::<P2>(&mut v, true, 2);
            assert_eq!(v, original);
            assert_eq!(
                matches!(powers::<P2>(n, false), std::borrow::Cow::Borrowed(_)),
                d <= TABLE_LOG
            );
        }
    }

    #[test]
    fn concurrent_roots_match_independent_exponentiation() {
        std::thread::scope(|s| {
            for inverse in [false, true, false, true] {
                s.spawn(move || {
                    let n = 1 << 15;
                    let row = powers::<P3>(n, inverse);
                    let r = pow_mod(ROOT, (P3 - 1) / n as u64, P3);
                    let base = if inverse { pow_mod(r, P3 - 2, P3) } else { r };
                    for j in [0, 1, 37, n / 2 - 1] {
                        assert_eq!(residue::<P3>(1, row[j]), pow_mod(base, j as u64, P3));
                    }
                });
            }
        });
    }

    fn check<const P: u64>() {
        for n in [4, 8, 16, 64, 256, 16384, 65536] {
            let input: Vec<_> = (0..n).map(|i| ((i as u64 + 1) * 12345679) % P).collect();
            let mut reference = input.clone();
            transform::<P>(&mut reference, false, 1);
            if n <= 64 {
                let root = pow_mod(ROOT, (P - 1) / n as u64, P);
                for (k, &actual) in reference.iter().enumerate() {
                    let mut expected = 0;
                    for (i, &a) in input.iter().enumerate() {
                        expected = (expected + a * pow_mod(root, (i * k) as u64, P)) % P;
                    }
                    assert_eq!(actual, expected);
                }
            }
            for count in [1, 2, 4] {
                let mut a = input.clone();
                transform::<P>(&mut a, false, count);
                assert_eq!(a, reference);
                transform::<P>(&mut a, true, count);
                assert_eq!(a, input);
            }
        }
    }

    #[test]
    fn residue_splits_match_direct_transform_and_round_trip() {
        check::<P1>();
        check::<P2>();
        check::<P3>();
    }

    #[test]
    fn dispatch_minimizes_modeled_cost_within_budget() {
        for d in 2..=21 {
            let n = 1usize << d;
            let costs = [
                4 * d * n,
                2 * (d + 1) * n + LAUNCH,
                (d + 6) * n + 3 * LAUNCH,
            ];
            for available in 0usize..=8 {
                let choices = available.clamp(1, 4).ilog2() as usize + 1;
                let best = (0..choices).min_by_key(|&i| costs[i]).unwrap();
                assert_eq!(parts(n, available), 1 << best);
            }
        }
    }

    #[test]
    fn wide_product_and_division_preserve_canonical_limbs() {
        let d = Nat::from_limbs(vec![u64::MAX; 4200]);
        let q = Nat::from_limbs(vec![u64::MAX - 2; 4200]);
        let p = d.mul(&q);
        let plan = PreparedDivisor::new(&d, 8400).unwrap();
        for r in [Nat::zero(), d.sub(&Nat::from_u64(1)).unwrap()] {
            let n = p.add(&r);
            let (got, rem) = plan.div_rem(&n);
            assert_eq!((&got, &rem), (&q, &r));
            assert_eq!(got.mul(&d).add(&rem), n);
            assert_eq!(rem.to_limbs().is_empty(), r.is_zero());
            assert_ne!(got.to_limbs().last(), Some(&0));
            assert_ne!(rem.to_limbs().last(), Some(&0));
        }
    }
}
