//! Project the low quotient before the exact upper remainder is known.
use super::{Nat, lift, ntt, residual};

// Experimental schedule. See docs/projected-division.md.
pub(crate) fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LOVELACE_PROJECT_QUOTIENT").as_deref() == Ok("1"))
}

fn join<A: Send, B>(left: impl FnOnce() -> A + Send, right: impl FnOnce() -> B) -> (A, B) {
    if crate::thread_budget() < 9 {
        return (left(), right());
    }
    std::thread::scope(|scope| {
        let job = scope.spawn(left);
        let b = right();
        (job.join().expect("projection worker"), b)
    })
}

pub(crate) fn divide(x: &Nat, d: &Nat) -> Option<(Nat, Nat)> {
    let n = d.limb_count();
    let p = x.limb_count() - n;
    let k = p / 2;
    let h = p.div_ceil(2) + 1;
    let (y, drop) = lift::seed(d, h)?;
    let spectra = ntt::DivisorSpectra::default();
    let rem = |x: &Nat, q: &Nat| match residual(&spectra, d, x, q) {
        Some(r) => Some(r),
        None => x.sub(&q.mul(d)),
    };
    // x = (aH+b)t+c. Project both quotient blocks with the same y.
    // The error E = S-dy is below 3d by the rounded seed bound.
    let (b, a) = x.limbs()[n - 1..].split_at(k);
    let cut = n + h - k - drop;
    let shift = cut - (h + 1);
    let b = Nat::from_limbs(b.to_vec()).shift_limbs(shift);
    let scale = Nat::from_u64(1).shift_limbs(n + h);
    let (high, sum) = if let Some((shared, high, dy, grid)) =
        ntt::shared::Shared::start(a, y.limbs(), b.limbs(), d.limbs(), h, &spectra)
    {
        let e = super::folded_difference(&scale, dy, grid)?;
        let sum = shared.finish(
            high.get(h + 1..).unwrap_or_default(),
            e.limbs().get(drop..).unwrap_or_default(),
        );
        (high, sum)
    } else {
        let ((fixed, high), e) = join(
            || ntt::projection::Fixed::start(a, y.limbs(), h),
            || rem(&scale, &y),
        );
        let e = e?;
        let sum = fixed.finish(
            b.limbs(),
            high.get(h + 1..).unwrap_or_default(),
            e.limbs().get(drop..).unwrap_or_default(),
        );
        (high, sum)
    };
    let v = Nat::from_limbs(high)
        .shift_limbs(k + shift)
        .add(&Nat::from_limbs(sum));
    let mut q = Nat::from_limbs(v.limbs().get(cut..).unwrap_or_default().to_vec());
    let mut r = rem(x, &q)?;
    for _ in 0..2 {
        if &r < d {
            break;
        }
        r = r.sub(d)?;
        q.increment();
    }
    (&r < d).then_some((q, r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_blocks_match_knuth() {
        let mut state = 0x32af675933208b4u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for (n, p) in [
            (64, 32),
            (127, 127),
            (128, 129),
            (513, 512),
            (1025, 1025),
            (2049, 2048),
        ] {
            for lead in [1, 2, u64::MAX] {
                let mut limbs = (0..n).map(|_| next()).collect::<Vec<_>>();
                limbs[n - 1] = lead;
                let d = Nat::from_limbs(limbs);
                let x = Nat::from_limbs((0..n + p).map(|_| next()).collect());
                assert_eq!(divide(&x, &d), x.div_rem_knuth(&d));
            }
        }
    }

    #[test]
    fn zero_error_and_empty_low_digits() {
        for n in [128, 4096] {
            let d = Nat::from_u64(1).shift_limbs(n - 1);
            let q = Nat::from_u64(1).shift_limbs(n + 1);
            let x = q.mul(&d);
            assert_eq!(divide(&x, &d), Some((q, Nat::zero())));
        }
    }

    #[test]
    fn cyclic_projection_exact_and_just_below() {
        let n = 6000;
        let d = Nat::from_limbs(vec![u64::MAX; n]);
        let q = Nat::from_limbs(vec![u64::MAX; n + 1]);
        let x = q.mul(&d);
        assert_eq!(divide(&x, &d), Some((q.clone(), Nat::zero())));
        let one = Nat::from_u64(1);
        assert_eq!(
            divide(&x.sub(&one).unwrap(), &d),
            Some((q.sub(&one).unwrap(), d.sub(&one).unwrap()))
        );
    }
}
