//! Exact floor(B^width / d) for prepared divisors. See ReciprocalLift.lean.
use crate::{Nat, ntt::DivisorSpectra};

fn power(width: usize) -> Nat {
    Nat::from_u64(1).shift_limbs(width)
}

// Return the lower reciprocal at scale B^(n+h) and the discarded limb count.
pub(super) fn seed(d: &Nat, h: usize) -> Option<(Nat, usize)> {
    let n = d.limb_count();
    // J = B^drop. Round the divisor upward, so the seed is a lower bound.
    // When drop > 0, J*S <= d^2 for S = B^(n+h). Otherwise use d exactly.
    let drop = n.saturating_sub(h + 2);
    let mut top = Nat::from_limbs(d.limbs()[drop..].to_vec());
    if d.limbs()[..drop].iter().any(|&x| x != 0) {
        top.increment();
    }
    // Each recursive divisor needs its own spectra.
    let y = reciprocal(&top, n + h - drop, &DivisorSpectra::default())?;
    Some((y, drop))
}

pub(super) fn reciprocal(d: &Nat, width: usize, spectra: &DivisorSpectra) -> Option<Nat> {
    let n = d.limb_count();
    let p = width - n;
    if p < 512 || n < 512 {
        return Some(power(width).div_rem(d)?.0);
    }
    let h = p.div_ceil(2) + 1;
    let (y, drop) = seed(d, h)?;
    let s = power(n + h);
    let e = match super::residual(spectra, d, &s, &y) {
        Some(e) => e,
        None => s.sub(&d.mul(&y))?,
    };
    // S = H*T with H = B^(p-h). Split y*floor(e/J) at T/J.
    let high = Nat::from_limbs(e.limbs().get(drop..).unwrap_or_default().to_vec());
    let product = y.mul(&high);
    let cut = n + (2 * h - p) - drop;
    let z = Nat::from_limbs(product.limbs().get(cut..).unwrap_or_default().to_vec());
    let q = y.shift_limbs(p - h).add(&z);
    // T >= B^(n+2). A non-maximal leading remainder limb leaves at
    // least T/B > 10*d for the squared error and discarded tail.
    if product.limbs().get(cut - 1) == Some(&u64::MAX) {
        let next = q.add_small(1);
        if next.mul(d) <= power(width) {
            return Some(next);
        }
    }
    Some(q)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PreparedDivisor;

    #[test]
    fn lift_matches_knuth_for_uneven_lengths_and_rounding() {
        let mut state = 9u64;
        for (n, p) in [
            (512, 511),
            (512, 512),
            (513, 515),
            (515, 1027),
            (1025, 512),
            (1537, 1536),
            (1793, 1793),
            (530, 2131),
        ] {
            for leading in [1, 2, u64::MAX] {
                let mut limbs = (0..n)
                    .map(|_| {
                        state ^= state << 13;
                        state ^= state >> 7;
                        state ^= state << 17;
                        state
                    })
                    .collect::<Vec<_>>();
                limbs[n - 1] = leading;
                let d = Nat::from_limbs(limbs);
                let want = power(n + p).div_rem_knuth(&d).unwrap().0;
                assert_eq!(
                    reciprocal(&d, n + p, &DivisorSpectra::default()),
                    Some(want)
                );
            }
        }
    }

    #[test]
    fn near_integer_requires_the_final_increment() {
        // B^(2k) = (B^k+1)(B^k-1)+1. The omitted tail makes
        // the provisional quotient one too small.
        let k = 4097;
        let d = power(k).add_small(1);
        let plan = PreparedDivisor::new(&d, 2 * k).unwrap();
        let q = Nat::from_limbs(vec![u64::MAX; k]);
        assert_eq!(plan.reciprocal.as_ref(), Some(&q));
        assert_eq!(
            plan.div_rem(&Nat::from_limbs(vec![u64::MAX; 2 * k])),
            (q, Nat::zero())
        );
    }

    #[test]
    fn exact_power_and_rounded_prefix_carry() {
        for d in [power(1023), Nat::from_limbs(vec![u64::MAX; 1024])] {
            let q = reciprocal(&d, 2048, &DivisorSpectra::default()).unwrap();
            assert!(q.mul(&d) <= power(2048));
            assert!(q.add_small(1).mul(&d) > power(2048));
        }
    }

    #[test]
    fn construction_spectra_match_later_products() {
        let d = Nat::from_limbs(vec![u64::MAX / 3; 6000]);
        let plan = PreparedDivisor::new(&d, 12000).unwrap();
        let q = power(5999).add_small(19);
        let x = q.mul(&d);
        for r in [Nat::zero(), d.sub(&Nat::from_u64(1)).unwrap()] {
            assert_eq!(plan.div_rem(&x.add(&r)), (q.clone(), r));
        }
    }
}
