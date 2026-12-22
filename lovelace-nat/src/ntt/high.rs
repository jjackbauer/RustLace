//! Guarded high product for a fixed reciprocal. See HighProduct.lean.
use super::{
    CRT_RANGE, MAX_DIGIT, MAX_NTT_LIMBS, MAX_TRANSFORM_LOG2, P1, P2, P3, PARALLEL_NTT_LENGTH,
    add_mod, add_shifted, crt_pack, mul_mod, ntt, to_digits,
};
use std::sync::OnceLock;

pub(super) type Pair = (Vec<u64>, Vec<u64>);

// Smaller transforms were sensitive to thread launch cost. See docs/parallel-high.md.
const SPLIT_POINTS: usize = 1 << 15;

/// Owned only by a single prepared divisor, whose reciprocal and shift are immutable.
#[derive(Default)]
pub(crate) struct HighProduct(OnceLock<Box<[Pair; 3]>>, super::blocks::Cache);

pub(super) fn three<T: Send>(points: usize, f: impl Fn(usize, u64) -> T + Sync) -> [T; 3] {
    if points >= PARALLEL_NTT_LENGTH && crate::thread_budget() > 1 {
        std::thread::scope(|s| {
            let first = s.spawn(|| f(0, P1));
            let second = s.spawn(|| f(1, P2));
            let third = f(2, P3);
            [
                first.join().expect("worker"),
                second.join().expect("worker"),
                third,
            ]
        })
    } else {
        [f(0, P1), f(1, P2), f(2, P3)]
    }
}

pub(super) fn transform(a: &[u32], points: usize, prime: u64) -> Vec<u64> {
    super::pruned::forward(a, points, prime, 6)
}

fn forward(x: &[u32], cut: usize, points: usize, prime: u64) -> Pair {
    let (low, high) = x.split_at(2 * cut);
    (
        transform(low, points, prime),
        transform(high, points, prime),
    )
}

// See ParallelHigh.lean. The high worker sends Xh*Vl once, then runs
// its inverse independently. Neither lane borrows the other's output.
fn split_product(x: &[u32], cut: usize, fixed: &Pair, prime: u64) -> Pair {
    let (vl, vh) = fixed;
    let points = vl.len();
    let (lo, hi) = x.split_at(2 * cut);
    std::thread::scope(|s| {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let worker = s.spawn(move || {
            let mut high = transform(hi, points, prime);
            let mut mixed = Vec::with_capacity(points);
            for i in 0..points {
                mixed.push(mul_mod(high[i], vl[i], prime));
                high[i] = mul_mod(high[i], vh[i], prime);
            }
            tx.send(mixed).expect("cross receiver");
            ntt(&mut high, prime, true, 6);
            high
        });
        let mut cross = transform(lo, points, prime);
        super::pointwise(&mut cross, vh, prime);
        let mixed = rx.recv().expect("high worker");
        for (word, other) in cross.iter_mut().zip(mixed) {
            *word = add_mod(*word, other, prime);
        }
        ntt(&mut cross, prime, true, 6);
        (cross, worker.join().expect("high worker"))
    })
}

impl HighProduct {
    /// For leading divisor limb >= 2, omit the low-low product. Its
    /// weight is less than half a quotient unit, just like the discarded
    /// low dividend limbs. The combined estimate stays within two units.
    pub(crate) fn estimate(
        &self,
        x: &[u64],
        v: &[u64],
        width: usize,
        leading: u64,
    ) -> Option<Vec<u64>> {
        if leading < 2
            || !(4..=MAX_NTT_LIMBS).contains(&width)
            || x.len().min(v.len()) < crate::ntt_threshold().max(257)
            || x.len().min(v.len()) < width - 1
            || x.len().max(v.len()) > width
        {
            return None;
        }
        let cut = (width - 1) / 2;
        let high_digits = 2 * (width - cut);
        let points = (2 * high_digits - 1).next_power_of_two();
        // Each retained coefficient is a subset of a full product diagonal.
        // Use a fixed size for every input sharing this reciprocal.
        let terms = 2 * width as u128;
        let end = 4 * width - 2 * cut - 1;
        let combined = end <= points;
        if points > 1 << MAX_TRANSFORM_LOG2
            || terms * MAX_DIGIT * MAX_DIGIT >= CRT_RANGE
            || 2 * (x.len() + v.len()) - 3 <= points
        {
            return None;
        }
        if let Some(plan) =
            super::blocks::plan(width, points, crate::thread_budget()).filter(|_| !combined)
        {
            return Some(self.1.apply(plan, x, v));
        }
        let fixed = self.0.get_or_init(|| {
            let digits = to_digits(v);
            Box::new(three(points, |_, p| {
                if combined {
                    (
                        transform(&digits, points, p),
                        transform(&digits[2 * cut..], points, p),
                    )
                } else {
                    forward(&digits, cut, points, p)
                }
            }))
        });
        let digits = to_digits(x);
        let mut residues = three(points, |index, prime| {
            if combined {
                return super::window::fused(
                    &digits,
                    cut,
                    &fixed[index],
                    prime,
                    points >= SPLIT_POINTS && crate::thread_budget() >= 6,
                );
            }
            if points >= SPLIT_POINTS && crate::thread_budget() >= 6 {
                return split_product(&digits, cut, &fixed[index], prime);
            }
            let (vl, vh) = &fixed[index];
            let (mut cross, mut high) = forward(&digits, cut, points, prime);
            for i in 0..points {
                cross[i] = add_mod(
                    mul_mod(cross[i], vh[i], prime),
                    mul_mod(high[i], vl[i], prime),
                    prime,
                );
                high[i] = mul_mod(high[i], vh[i], prime);
            }
            ntt(&mut cross, prime, true, 6);
            ntt(&mut high, prime, true, 6);
            (cross, high)
        });
        if let Some(result) = super::window::recover(&mut residues, width, cut, combined) {
            return Some(result);
        }
        // Ambiguous incoming carry. The unmodified residues still allow full packing.
        let [a, b, c] = residues;
        if combined {
            let full = crt_pack(&a.0, &b.0, &c.0, end);
            return Some(full.get(width - cut..).unwrap_or_default().to_vec());
        }
        let mut combined = crt_pack(&a.0, &b.0, &c.0, 2 * width - 1);
        let high = crt_pack(&a.1, &b.1, &c.1, 2 * high_digits - 1);
        add_shifted(&mut combined, &high, cut);
        Some(combined.get(width - cut..).unwrap_or_default().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Nat;

    #[test]
    fn omitted_product_and_last_carry_match_schoolbook() {
        if crate::ntt_threshold() > 1024 {
            return;
        }
        let mut state = 0x9638_76a4_be31_e187u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            state
        };
        for w in [1027, 1032, 1537] {
            let j = (w - 1) / 2;
            for ones in [false, true] {
                let cache = HighProduct::default();
                let v: Vec<_> = (0..w)
                    .map(|_| if ones { u64::MAX } else { next() })
                    .collect();
                for len in [w, w - 1] {
                    let x: Vec<_> = (0..len)
                        .map(|_| if ones { u64::MAX } else { next() })
                        .collect();
                    let actual = cache.estimate(&x, &v, w, 2).unwrap();
                    let mul = |a: &[u64], b: &[u64]| {
                        Nat::from_limbs(a.to_vec()).mul_schoolbook(&Nat::from_limbs(b.to_vec()))
                    };
                    let full = mul(&x, &v);
                    let kept = full.sub(&mul(&x[..j], &v[..j])).unwrap();
                    assert_eq!(actual, kept.limbs()[w..]);
                    if len == w && ones {
                        assert_eq!(
                            Nat::from_limbs(actual).add_small(1).limbs(),
                            &full.limbs()[w..]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn split_keeps_cross_when_high_product_vanishes() {
        // A unit low multiplier and zero high multiplier make the
        // cross output exactly the high input, even with a zero high product.
        let mut x = vec![u32::MAX; 4096];
        x[2048] = 0;
        for p in [P1, P2, P3] {
            let fixed = (vec![1; 8192], vec![0; 8192]);
            let (cross, high) = split_product(&x, 1024, &fixed, p);
            assert!(high.iter().all(|&v| v == 0));
            let mut expected: Vec<_> = x[2048..].iter().map(|&v| u64::from(v) % p).collect();
            expected.resize(8192, 0);
            assert_eq!(cross, expected);
        }
    }

    #[test]
    fn wide_division_recovers_canonical_outputs_after_reuse() {
        use crate::PreparedDivisor;
        if crate::ntt_threshold() > 9000 {
            return;
        }
        let d = Nat::from_limbs(vec![u64::MAX - 18; 9000]);
        let q = Nat::from_limbs(vec![u64::MAX - 12; 9000]);
        let plan = PreparedDivisor::new(&d, 18000).unwrap();
        let product = q.mul(&d);
        for r in [Nat::zero(), d.sub(&Nat::from_u64(1)).unwrap()] {
            let n = product.add(&r);
            let (actual, rem) = plan.div_rem(&n);
            assert_eq!((&actual, &rem), (&q, &r));
            assert_eq!(actual.mul(&d).add(&rem), n);
            assert!(rem < d);
            assert_eq!(rem.to_limbs().is_empty(), r.is_zero());
            for value in [actual, rem] {
                assert_ne!(value.to_limbs().last(), Some(&0));
            }
        }
    }

    #[test]
    fn rejected_shapes_do_not_allocate_spectra() {
        let cache = HighProduct::default();
        let a = vec![u64::MAX; 2048];
        for (w, len, lead) in [(2048, 2048, 2), (1536, 1536, 1), (1536, 1534, 2)] {
            assert!(cache.estimate(&a[..len], &a[..w], w, lead).is_none());
        }
        assert!(cache.0.get().is_none());
    }
}
