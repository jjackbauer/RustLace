//! Two exact quotient blocks with one short reciprocal. See SplitDivision.lean.
use super::{Nat, lift, ntt, residual};

pub(crate) fn divide(x: &Nat, d: &Nat) -> Option<(Nat, Nat)> {
    let n = d.limb_count();
    let p = x.limb_count().checked_sub(n)?;
    let k = p / 2;
    let h = p.div_ceil(2) + 1;
    let (y, _) = lift::seed(d, h)?;
    let spectra = ntt::DivisorSpectra::default();
    // X < B^(n+h-1) at both calls. The lower estimate leaves
    // less than 3d, so a cyclic difference determines the full residual.
    let block = |value: &Nat| {
        let a = Nat::from_limbs(value.limbs().get(n - 1..).unwrap_or_default().to_vec());
        let product = a.mul(&y);
        let mut q = Nat::from_limbs(product.limbs().get(h + 1..).unwrap_or_default().to_vec());
        let mut r = match residual(&spectra, d, value, &q) {
            Some(r) => r,
            None => value.sub(&q.mul(d))?,
        };
        for _ in 0..2 {
            if &r < d {
                break;
            }
            r = r.sub(d)?;
            q.increment();
        }
        (&r < d).then_some((q, r))
    };
    let (lo, hi) = x.limbs().split_at(k);
    let (upper, r) = block(&Nat::from_limbs(hi.to_vec()))?;
    let mut next = lo.to_vec();
    next.extend_from_slice(r.limbs());
    let (lower, r) = block(&Nat::from_limbs(next))?;
    if lower.limb_count() > k {
        return None;
    }
    let mut q = lower.to_limbs();
    q.resize(k, 0);
    q.extend_from_slice(upper.limbs());
    Some((Nat::from_limbs(q), r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_even_and_short_blocks_match_knuth() {
        let mut s = 0x9340_9431_7852_9761u64;
        let mut word = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        for (n, p) in [(65, 32), (65, 65), (64, 65), (1025, 1025), (1543, 1542)] {
            for lead in [1, 2, u64::MAX] {
                let mut d = (0..n).map(|_| word()).collect::<Vec<_>>();
                d[n - 1] = lead;
                let d = Nat::from_limbs(d);
                let x = Nat::from_limbs((0..n + p).map(|_| word()).collect());
                assert_eq!(divide(&x, &d), x.div_rem_knuth(&d));
            }
        }
    }

    #[test]
    fn dispatch_edges_and_zero_lower_block() {
        for (n, p) in [
            (4095, 4095),
            (4096, 2047),
            (4096, 2048),
            (4096, 4097),
            (4096, 4098),
        ] {
            let d = Nat::from_limbs(vec![u64::MAX; n]);
            let q = Nat::from_u64(1).shift_limbs(p);
            let x = q.mul(&d);
            assert_eq!(x.div_rem(&d), Some((q.clone(), Nat::zero())));
            let below = x.sub(&Nat::from_u64(1)).unwrap();
            assert_eq!(
                below.div_rem(&d),
                Some((
                    q.sub(&Nat::from_u64(1)).unwrap(),
                    d.sub(&Nat::from_u64(1)).unwrap()
                ))
            );
        }
    }

    #[test]
    fn shared_cyclic_grid_and_extreme_remainders() {
        let d = Nat::from_limbs(vec![u64::MAX / 3; 6000]);
        let q = Nat::from_limbs(vec![u64::MAX; 6001]);
        let x = q.mul(&d);
        for r in [
            Nat::zero(),
            Nat::from_u64(1),
            d.sub(&Nat::from_u64(1)).unwrap(),
        ] {
            let value = x.add(&r);
            assert_eq!(divide(&value, &d), Some((q.clone(), r.clone())));
            assert_eq!(value.div_rem(&d), Some((q.clone(), r)));
        }
    }
}
