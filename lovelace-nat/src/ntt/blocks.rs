//! Fused high products in a common radix. See BlockFusion.lean.
use super::{
    CRT_RANGE, P1, P2, P3, basis, crt_constants, crt_reconstruct, high::three, ntt, pruned,
};
use std::sync::OnceLock;

type Rows = Vec<Vec<u64>>;
#[derive(Default)]
pub(super) struct Cache(OnceLock<Box<[Rows; 3]>>);

#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    width: usize,
    n: usize,
    m: usize,
    b: usize,
    d: usize,
    len: usize,
}

pub(super) fn plan(width: usize, n: usize, budget: usize) -> Option<Plan> {
    if n < 32768 {
        return None;
    }
    // Two lanes per prime need a second wave for three blocks.
    // Even three lanes per prime did not repay the extra cache in trials.
    let limit = if n >= 131072 && budget == 1 { 3 } else { 2 };
    for m in 2..=limit {
        let b = width.div_ceil(m);
        for d in (32..=38).rev() {
            let short = (64 * b).div_ceil(d);
            let len = short + (64 * (m * b + 1)).div_ceil(d) - 1;
            if len > n {
                break;
            }
            let cap = (1u128 << d) - 1;
            if (m * short) as u128 * cap * cap < CRT_RANGE {
                return Some(Plan {
                    width,
                    n,
                    m,
                    b,
                    d,
                    len,
                });
            }
        }
    }
    None
}

impl Plan {
    // Block i starts at limb i*b. Align every product at w-b-1
    // by removing that many low limbs minus i*b from the reciprocal.
    // Padding below v accounts for a negative removal in the last block.
    fn factors(self, v: &[u64]) -> Rows {
        let pad = self.m * self.b + 1 - self.width;
        let mut padded = vec![0; pad];
        padded.extend_from_slice(v);
        (0..self.m)
            .map(|i| basis::split(&padded[(self.m - 1 - i) * self.b..], self.d))
            .collect()
    }

    fn row<const P: u64>(self, x: &Rows, fixed: &Rows) -> Vec<u64> {
        let term = |i: usize| {
            let mut a = pruned::forward(&x[i], self.n, P, 3 * self.m);
            for (v, &y) in a.iter_mut().zip(&fixed[i]) {
                *v *= y;
            }
            a
        };
        // Independent products, reduced once after the join. The maximum
        // sum of three canonical products fits in a single word.
        let mut sum = if self.m == 2 && crate::thread_budget() >= 6 {
            std::thread::scope(|s| {
                let first = s.spawn(|| term(0));
                let mut z = term(1);
                for (a, b) in z.iter_mut().zip(first.join().expect("block worker")) {
                    *a = (*a + b) % P;
                }
                z
            })
        } else {
            let mut z = term(0);
            for i in 1..self.m {
                let f = pruned::forward(&x[i], self.n, P, 3);
                for ((a, b), &c) in z.iter_mut().zip(f).zip(&fixed[i]) {
                    *a += b * c;
                }
            }
            for v in &mut z {
                *v %= P;
            }
            z
        };
        ntt(&mut sum, P, true, 3);
        sum
    }
    fn result(self, rows: [Vec<u64>; 3]) -> Vec<u64> {
        let [a, b, c] = rows;
        let constants = crt_constants();
        let at = |i: usize| crt_reconstruct(a[i], b[i], c[i], constants);
        // Start at a common digit/limb boundary, leaving at least a limb
        // to certify the missing carry. Repack from zero if ambiguous.
        let step = 64 >> self.d.trailing_zeros();
        let start = (self.b * 64 / self.d) / step * step;
        let skip = self.b + 1 - start * self.d / 64;
        let mut packed = basis::pack(self.len - start, self.d, |i| at(start + i));
        let bound = (self.m * (64 * self.b).div_ceil(self.d)) as u64 * ((1u64 << self.d) - 1);
        let discard = if packed.len() >= skip
            && packed[0] > u64::MAX - bound
            && packed[1..skip].iter().all(|&v| v == u64::MAX)
        {
            packed = basis::pack(self.len, self.d, at);
            self.b + 1
        } else {
            skip
        };
        packed.drain(..discard.min(packed.len()));
        packed
    }
}

impl Cache {
    pub(super) fn apply(&self, plan: Plan, x: &[u64], v: &[u64]) -> Vec<u64> {
        let fixed = self.0.get_or_init(|| {
            let factors = plan.factors(v);
            Box::new(three(plan.n, |_, p| {
                factors
                    .iter()
                    .map(|a| pruned::forward(a, plan.n, p, 3))
                    .collect()
            }))
        });
        let digits = x
            .chunks(plan.b)
            .map(|a| basis::split(a, plan.d))
            .collect::<Rows>();
        let rows = three(plan.n, |i, p| match p {
            P1 => plan.row::<P1>(&digits, &fixed[i]),
            P2 => plan.row::<P2>(&digits, &fixed[i]),
            P3 => plan.row::<P3>(&digits, &fixed[i]),
            _ => unreachable!(),
        });
        plan.result(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Nat, PreparedDivisor};

    #[test]
    fn shapes_and_worker_limits() {
        assert!(plan(15573, 32768, 1).is_none());
        assert_eq!(plan(46716, 131072, 6).unwrap().m, 2);
        let p = plan(51906, 131072, 1).unwrap();
        assert_eq!((p.m, p.b, p.d, p.len), (3, 17302, 36, 123039));
        assert!(plan(51906, 131072, 9).is_none());
        assert!(plan(51906, 131072, 6).is_none());
        assert!(plan(56059, 131072, 9).is_none());
    }

    #[test]
    fn omitted_rectangles_match_independent_schoolbook() {
        let mut state = 7u64;
        let mut word = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for (width, m, d) in [
            (257usize, 2usize, 37usize),
            (258, 3, 36),
            (259, 3, 35),
            (260, 3, 38),
            (261, 2, 32),
        ] {
            let b = width.div_ceil(m);
            let len = (64 * b).div_ceil(d) + (64 * (m * b + 1)).div_ceil(d) - 1;
            let p = Plan {
                width,
                n: len.next_power_of_two(),
                m,
                b,
                d,
                len,
            };
            for ones in [true, false] {
                let v: Vec<_> = (0..width)
                    .map(|_| if ones { u64::MAX } else { word() })
                    .collect();
                let cache = Cache::default();
                for w in [width, width - 1] {
                    let x: Vec<_> = (0..w)
                        .map(|_| if ones { u64::MAX } else { word() })
                        .collect();
                    let got = Nat::from_limbs(cache.apply(p, &x, &v));
                    let prod = |a: &[u64], b: &[u64]| {
                        Nat::from_limbs(a.to_vec()).mul_schoolbook(&Nat::from_limbs(b.to_vec()))
                    };
                    let full = prod(&x, &v);
                    let mut kept = full.clone();
                    for (i, chunk) in x.chunks(b).enumerate() {
                        let end = (width - b - 1).saturating_sub(i * b);
                        let mut omitted = vec![0; i * b];
                        omitted.extend(prod(chunk, &v[..end]).to_limbs());
                        kept = kept.sub(&Nat::from_limbs(omitted)).unwrap();
                    }
                    assert_eq!(got.limbs(), &kept.limbs()[width..]);
                    let exact = Nat::from_limbs(full.limbs()[width..].to_vec());
                    assert!(exact == got || exact == got.add_small(1));
                }
            }
        }
    }

    #[test]
    fn ambiguous_guard_replays_lower_coefficients() {
        let p = Plan {
            width: 8,
            n: 32,
            m: 2,
            b: 4,
            d: 32,
            len: 25,
        };
        let rows = [P1, P2, P3].map(|prime| {
            let mut a = vec![0; 32];
            a[7] = (1u64 << 32) % prime;
            a[8] = u64::from(u32::MAX) % prime;
            a[9] = a[8];
            a
        });
        assert_eq!(Nat::from_limbs(p.result(rows)), Nat::from_u64(1));
    }

    #[test]
    fn repeated_exact_division_at_wide_cut() {
        let m = 12000;
        let d = Nat::from_limbs(vec![u64::MAX; m]);
        let plan = PreparedDivisor::new(&d, 2 * m).unwrap();
        let n = Nat::from_limbs(vec![u64::MAX; 2 * m]);
        let mut q = vec![0; m + 1];
        q[0] = 1;
        q[m] = 1;
        assert_eq!(plan.div_rem(&n), (Nat::from_limbs(q), Nat::zero()));
        let mut prev = vec![0; m + 1];
        prev[m] = 1;
        assert_eq!(
            plan.div_rem(&n.sub(&Nat::from_u64(1)).unwrap()),
            (Nat::from_limbs(prev), d.sub(&Nat::from_u64(1)).unwrap())
        );
    }
}
