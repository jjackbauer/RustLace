//! Reuse the reciprocal on equal linear and cyclic grids. See Wavefront.lean.
use super::{
    CRT_RANGE, DivisorSpectra, MAX_DIGIT, P1, P2, P3, PrimeSlots, crt_pack, fold_limbs,
    high::three, ntt, pointwise, pruned::forward, to_digits,
};
type Row = Vec<u64>;
struct Channel {
    high: Row,
    product: Row,
    low: Row,
}

fn channel<const P: u64>(
    a: &[u32],
    y: &[u32],
    b: &[u32],
    d: &[u32],
    n: usize,
    slot: &std::sync::OnceLock<Row>,
) -> Channel {
    let wide = crate::thread_budget() >= 9;
    let lanes = if wide { 9 } else { 6 };
    std::thread::scope(|s| {
        // Six workers start A,Y and overlap D with the high inverse.
        // Nine workers can launch D immediately.
        let helper = s.spawn(|| forward(a, n, P, lanes));
        let divisor = || slot.get_or_init(|| forward(d, n, P, lanes));
        let early = wide.then(|| s.spawn(divisor));
        let mut seed = forward(y, n, P, lanes);
        let mut high = helper.join().expect("upper forward");
        pointwise(&mut high, &seed, P);
        let upper = s.spawn(move || {
            ntt(&mut high, P, true, lanes);
            high
        });
        let fixed = early.map_or_else(divisor, |j| j.join().expect("divisor"));
        // On two lanes per prime the high inverse must release its lane
        // before the low forward can start. Three lanes can overlap them.
        let (ready, pending) = if wide {
            (None, Some(upper))
        } else {
            (Some(upper.join().expect("upper inverse")), None)
        };
        let lower = s.spawn(|| forward(b, n, P, lanes));
        let mut product = Vec::with_capacity(n);
        for (&x, &v) in seed.iter().zip(fixed) {
            product.push(x * v % P);
        }
        ntt(&mut product, P, true, lanes);
        // Store an unreduced product so Y can be consumed before the join.
        for (x, t) in seed.iter_mut().zip(lower.join().expect("lower forward")) {
            *x *= t;
        }
        Channel {
            high: ready
                .unwrap_or_else(|| pending.expect("third lane").join().expect("upper inverse")),
            product,
            low: seed,
        }
    })
}

pub(crate) struct Shared {
    low: [Row; 3],
    b: usize,
    y: usize,
}
impl Shared {
    pub(crate) fn start(
        a: &[u64],
        y: &[u64],
        b: &[u64],
        d: &[u64],
        h: usize,
        cache: &DivisorSpectra,
    ) -> Option<(Self, Row, Row, usize)> {
        let n = (4 * h + 16).next_power_of_two();
        let k = (d.len() + 1).next_power_of_two();
        if crate::thread_budget() < 6
            || n != 2 * k
            || y.len() > k
            || y.len() < crate::ntt_threshold()
            || y.len() + d.len() <= k + 1
        {
            return None;
        }
        let table = cache
            .0
            .get_or_init(|| Box::new(std::array::from_fn(|_| PrimeSlots::default())));
        let slots = &table[n.ilog2() as usize];
        let (a, y, b, d) = (to_digits(a), to_digits(y), to_digits(b), to_digits(d));
        debug_assert!(a.len() + y.len() <= n + 1);
        let [x, z, w] = three(n, |i, p| match p {
            P1 => channel::<P1>(&a, &y, &b, &d, n, &slots[i]),
            P2 => channel::<P2>(&a, &y, &b, &d, n, &slots[i]),
            P3 => channel::<P3>(&a, &y, &b, &d, n, &slots[i]),
            _ => unreachable!(),
        });
        let hi = crt_pack(&x.high, &z.high, &w.high, a.len() + y.len() - 1);
        let dy = crt_pack(&x.product, &z.product, &w.product, n);
        Some((
            Self {
                low: [x.low, z.low, w.low],
                b: b.len(),
                y: y.len(),
            },
            hi,
            fold_limbs(&dy, k),
            k,
        ))
    }
    pub(crate) fn finish(self, u: &[u64], e: &[u64]) -> Row {
        let (u, e) = (to_digits(u), to_digits(e));
        let n = self.low[0].len();
        let len = (self.b + self.y).max(u.len() + e.len()) - 1;
        debug_assert!(len <= n && (self.b + u.len()) as u128 * MAX_DIGIT * MAX_DIGIT < CRT_RANGE);
        let [a, b, c] = self.low;
        let (x, y, z) = std::thread::scope(|s| {
            let x = s.spawn(|| complete::<P1>(a, &u, &e));
            let y = s.spawn(|| complete::<P2>(b, &u, &e));
            let z = complete::<P3>(c, &u, &e);
            (x.join().expect("prime 1"), y.join().expect("prime 2"), z)
        });
        crt_pack(&x, &y, &z, len)
    }
}
fn complete<const P: u64>(mut v: Row, u: &[u32], e: &[u32]) -> Row {
    let n = v.len();
    std::thread::scope(|s| {
        let upper = s.spawn(|| forward(u, n, P, 6));
        let err = forward(e, n, P, 6);
        for ((x, a), b) in v.iter_mut().zip(upper.join().expect("upper")).zip(err) {
            *x = (*x + a * b) % P;
        }
    });
    ntt(&mut v, P, true, 3);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Nat;

    #[test]
    fn shared_rows_match_independent_products() {
        // Both linear and cyclic grids have 16384 points.
        let n = 6000;
        let h = 3001;
        if crate::thread_budget() < 6 || crate::ntt_threshold() > h {
            return;
        }
        let d = Nat::from_limbs(vec![u64::MAX; n]);
        let y = Nat::from_limbs(vec![u64::MAX - 1; h]);
        let a = Nat::from_limbs(vec![0x7654_3210_abcd_0123; h]);
        let b = Nat::from_limbs(vec![u64::MAX; h + 1]);
        let cache = DivisorSpectra::default();
        let (saved, hi, dy, k) =
            Shared::start(a.limbs(), y.limbs(), b.limbs(), d.limbs(), h, &cache).unwrap();
        assert_eq!(Nat::from_limbs(hi), a.mul_schoolbook(&y));
        assert_eq!(dy, fold_limbs(y.mul_schoolbook(&d).limbs(), k));
        let q = Nat::from_limbs(vec![73; h]);
        let (again, len) = cache.product(q.limbs(), d.limbs()).unwrap();
        assert_eq!(again, fold_limbs(q.mul_schoolbook(&d).limbs(), len));
        let sum = saved.finish(q.limbs(), a.limbs());
        assert_eq!(
            Nat::from_limbs(sum),
            b.mul_schoolbook(&y).add(&q.mul_schoolbook(&a))
        );
    }

    #[test]
    fn unequal_grids_decline_sharing() {
        assert!(
            Shared::start(
                &[1],
                &[1],
                &[1],
                &[1; 6000],
                1024,
                &DivisorSpectra::default()
            )
            .is_none()
        );
    }
}
