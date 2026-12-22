//! Independent residue classes after bit reversal. See Partitions.lean.
use super::{P1, P2, P3, ROOT, add_mod, mul_mod, pow_mod, sub_mod};

// Quarter-stage time is modeled as n units. Each helper adds a launch,
// join and scheduling charge in the same units.
const LAUNCH: usize = 1 << 18;

fn parts(n: usize, available: usize) -> usize {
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
    let width = n / count;
    if count == 1 {
        stages::<P>(values, 2, inverse);
    } else {
        // Every stage through width is local. One join before all
        // cross-region stages, with no barriers inside the local work.
        let (first, rest) = values.split_at_mut(width);
        std::thread::scope(|scope| {
            for piece in rest.chunks_exact_mut(width) {
                scope.spawn(move || stages::<P>(piece, 2, inverse));
            }
            stages::<P>(first, 2, inverse);
        });
        stages::<P>(values, 2 * width, inverse);
    }
    if inverse {
        let scale = pow_mod(n as u64, P - 2, P);
        for v in values {
            *v = mul_mod(*v, scale, P);
        }
    }
}

fn stages<const P: u64>(values: &mut [u64], mut len: usize, inverse: bool) {
    while len <= values.len() {
        let mut root = pow_mod(ROOT, (P - 1) / len as u64, P);
        if inverse {
            root = pow_mod(root, P - 2, P);
        }
        for block in values.chunks_exact_mut(len) {
            let (low, high) = block.split_at_mut(len / 2);
            let mut twist = 1;
            for (a, b) in low.iter_mut().zip(high) {
                let even = *a;
                let odd = mul_mod(*b, twist, P);
                *a = add_mod(even, odd, P);
                *b = sub_mod(even, odd, P);
                twist = mul_mod(twist, root, P);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Nat, PreparedDivisor};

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
