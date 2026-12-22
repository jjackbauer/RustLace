//! Exact division for repeated divisors and partial outputs.
use crate::{Nat, ntt};
use std::ops::Range;

mod lift;
pub(crate) mod project;
pub(crate) mod split;

/// A fixed positive divisor and a reciprocal reusable up to a limb budget.
/// Larger dividends fall back to ordinary division without loss of precision.
/// The first eligible wide division caches six or nine reciprocal transforms for reuse
/// until this plan is dropped. Construction or cyclic recovery caches three divisor
/// spectra per eligible transform length, under 6 MiB of additional words
/// across all lengths. The caches are shared across concurrent calls.
pub struct PreparedDivisor {
    divisor: Nat,
    width: usize,
    reciprocal: Option<Nat>,
    high: ntt::high::HighProduct,
    spectra: ntt::DivisorSpectra,
}

impl PreparedDivisor {
    /// Prepare for dividends up to `width` little-endian 64-bit limbs.
    /// Returns None for zero divisors or an unrepresentable allocation size.
    pub fn new(divisor: &Nat, width: usize) -> Option<Self> {
        if divisor.is_zero() {
            return None;
        }
        let spectra = ntt::DivisorSpectra::default();
        let n = divisor.limb_count();
        let reciprocal = if n <= 1 || width < n {
            None
        } else if (4096..=ntt::MAX_NTT_LIMBS).contains(&n)
            && (4096..=ntt::MAX_NTT_LIMBS).contains(&(width - n))
        {
            Some(lift::reciprocal(divisor, width, &spectra)?)
        } else {
            let mut scale = Vec::new();
            scale.try_reserve_exact(width.checked_add(1)?).ok()?;
            scale.resize(width, 0);
            scale.push(1);
            Some(Nat::from_limbs(scale).div_rem(divisor)?.0)
        };
        Some(Self {
            divisor: divisor.clone(),
            width,
            reciprocal,
            high: Default::default(),
            spectra,
        })
    }

    /// Compute the exact quotient and remainder, with at most two corrections
    /// on the reciprocal path.
    pub fn div_rem(&self, value: &Nat) -> (Nat, Nat) {
        if let Some(inv) = &self.reciprocal {
            if value.limb_count() <= self.width {
                // S = B^width, B = 2^64. Flooring S/D loses < 1 in
                // value/D because value < S. Dropping the low m-1 limbs
                // loses < 1 more since D >= B^(m-1). Both errors round down.
                let skip = self.divisor.limb_count() - 1;
                let top = Nat::from_limbs(value.limbs().get(skip..).unwrap_or_default().to_vec());
                // Avoid recursive multiplication overhead for medium products.
                let product = |x: &Nat, y: &Nat| {
                    if x.limb_count().max(y.limb_count()) <= 256 {
                        x.mul_schoolbook(y)
                    } else {
                        x.mul(y)
                    }
                };
                let width = self.width - skip;
                let mut q = Nat::from_limbs(
                    self.high
                        .estimate(top.limbs(), inv.limbs(), width, self.divisor.limbs()[skip])
                        .unwrap_or_else(|| {
                            let full = product(&top, inv);
                            full.limbs().get(width..).unwrap_or_default().to_vec()
                        }),
                );
                let mut r =
                    residual(&self.spectra, &self.divisor, value, &q).unwrap_or_else(|| {
                        value
                            .sub(&product(&q, &self.divisor))
                            .expect("lower reciprocal")
                    });
                for _ in 0..2 {
                    if r < self.divisor {
                        break;
                    }
                    q.increment();
                    r = r.sub(&self.divisor).expect("remainder at least divisor");
                }
                debug_assert!(r < self.divisor);
                return (q, r);
            }
        }
        value.div_rem(&self.divisor).expect("positive divisor")
    }
}

// For reciprocal seeds, prepared estimates and split blocks, 0 <= value - q*d < 3d.
// The cyclic modulus exceeds that bound, so the modular difference
// is already the full residual before correction.
fn residual(spectra: &ntt::DivisorSpectra, d: &Nat, value: &Nat, q: &Nat) -> Option<Nat> {
    if q.limb_count().min(d.limb_count()) < crate::ntt_threshold()
        || q.limb_count().max(d.limb_count()) <= 256
    {
        return None;
    }
    let (product, k) = spectra.product(q.limbs(), d.limbs())?;
    folded_difference(value, product, k)
}

fn folded_difference(value: &Nat, product: Vec<u64>, k: usize) -> Option<Nat> {
    let p = Nat::from_limbs(product);
    let n = Nat::from_limbs(ntt::fold_limbs(value.limbs(), k));
    if n >= p {
        n.sub(&p)
    } else {
        let modulus = Nat::from_limbs(vec![u64::MAX; k]);
        modulus.sub(&p.sub(&n)?)
    }
}

impl Nat {
    /// Exact decimal digit of the integer quotient, with units at position 0.
    /// Uses a sparse plan when decimal digits are already available. For a
    /// dense plan or binary-only input, use the existing limb divider.
    pub fn quotient_digit(&self, divisor: &Nat, position: usize) -> Option<u8> {
        if divisor.is_zero() {
            return None;
        }
        if let Some(decimal) = self.decimal.get() {
            let digits = decimal.as_bytes();
            if position >= digits.len() {
                return Some(0);
            }
            if divisor.is_one() {
                return Some(digits[digits.len() - 1 - position] - b'0');
            }
            if divisor.to_u64().is_some() {
                let plan = QuotientDigitPlan::new(10, digits.len(), divisor, position)?;
                // A small slice is cheaper than materializing a whole quotient.
                // Dense scans over decimal text lose to the native limb path.
                if plan.required().len() <= 19 || self.limbs_cache.get().is_none() {
                    return plan
                        .evaluate(|i| Some(u64::from(digits[digits.len() - 1 - i] - b'0')))
                        .map(|v| v as u8);
                }
            }
        }
        let q = self.div_rem(divisor)?.0;
        if position < 19 {
            let scale = 10u64.pow(position as u32);
            return Some((q.div_small(scale * 10).1 / scale) as u8);
        }
        Some(
            q.as_decimal_str()
                .bytes()
                .rev()
                .nth(position)
                .map_or(0, |b| b - b'0'),
        )
    }

    /// Exact decimal digits of self / divisor after skipping `offset` fractional
    /// places. The first place has offset zero. Terminating tails yield zeros.
    /// The iterator is infinite. Returns None for division by zero.
    pub fn fractional_digits<'a>(
        &self,
        divisor: &'a Nat,
        mut offset: u64,
    ) -> Option<impl Iterator<Item = u8> + 'a> {
        let mut rem = self.div_rem(divisor)?.1;
        // A single-limb residue product always fits in two limbs.
        let mut small = divisor.to_u64().map(|d| {
            let d = u128::from(d);
            let mut r = u128::from(rem.to_u64().expect("remainder below single-limb divisor"));
            let mut p = 10u128;
            while offset != 0 {
                if offset & 1 != 0 {
                    r = r * p % d;
                }
                offset >>= 1;
                if offset != 0 {
                    p = p * p % d;
                }
            }
            (r, d)
        });
        let mut power = Nat::from_u64(10);
        // Jump to (self * 10^offset) mod divisor by repeated squaring.
        while offset != 0 && !rem.is_zero() {
            if offset & 1 != 0 {
                rem = rem.mul(&power).div_rem(divisor)?.1;
            }
            offset >>= 1;
            if offset != 0 {
                power = power.mul(&power).div_rem(divisor)?.1;
            }
        }
        Some(std::iter::from_fn(move || {
            if let Some((r, d)) = &mut small {
                let t = *r * 10;
                *r = t % *d;
                return Some((t / *d) as u8);
            }
            if rem.is_zero() {
                return Some(0);
            }
            let (digit, next) = rem.mul_small(10).div_rem(divisor)?;
            rem = next;
            Some(digit.to_u64().expect("decimal digit") as u8)
        }))
    }
}

/// Exact one-digit plan for floor(A / D) on all padded base-b inputs of
/// `width` digits. A source must be stable and use units at position zero.
pub struct QuotientDigitPlan {
    base: u64,
    reduced: Nat,
    reads: Range<usize>,
    shortcut: bool,
}

impl QuotientDigitPlan {
    /// Prepare the quotient position (zero = units). Rejects base < 2 or D = 0.
    pub fn new(base: u64, width: usize, divisor: &Nat, position: usize) -> Option<Self> {
        if base < 2 || divisor.is_zero() {
            return None;
        }
        let empty = || Self {
            base,
            reduced: Nat::from_u64(1),
            reads: 0..0,
            shortcut: false,
        };
        if position >= width {
            return Some(empty());
        }
        // Decimal machine-word case: strip factors of ten, then count the
        // remaining 2s or 5s. Each additional power of ten absorbs one.
        if let (10, Some(mut d)) = (base, divisor.to_u64()) {
            if d.ilog10() as usize >= width - position {
                return Some(empty());
            }
            let mut start = position;
            while d % 10 == 0 {
                d /= 10;
                start += 1;
            }
            let factor = if d % 2 == 0 { 2 } else { 5 };
            let mut left = d;
            let mut end = start + 1;
            while end < width && left % factor == 0 {
                left /= factor;
                end += 1;
            }
            if left != 1 {
                end = width;
            }
            return Some(Self {
                base,
                reduced: Nat::from_u64(d),
                reads: start..end,
                shortcut: d >= 10,
            });
        }
        let mut reduced = divisor.clone();
        let mut start = position;
        // Absorb powers of the base in D into the position.
        loop {
            let (q, r) = reduced.div_small(base);
            if r != 0 {
                break;
            }
            start += 1;
            if start == width {
                return Some(empty());
            }
            reduced = q;
        }
        let radix = Nat::from_u64(base);
        let shortcut = reduced >= radix;
        // A target beyond the greatest legal dividend is constant zero.
        if shortcut
            && width - start < reduced.bit_length() as usize
            && reduced >= radix.pow((width - start) as u64)
        {
            return Some(empty());
        }
        // Weight b^j is silent at the high end exactly when divisible by
        // b^(start+1) * reduced. Peel one base factor per step, stopping
        // permanently if the remaining cofactor is coprime to the base.
        let mut end = start + 1;
        let mut left = reduced.clone();
        while end < width && !left.is_one() {
            let g = left.gcd(&radix);
            if g.is_one() {
                end = width;
                break;
            }
            left = left.div_rem(&g)?.0;
            end += 1;
        }
        Some(Self {
            base,
            reduced,
            reads: start..end,
            shortcut,
        })
    }

    /// Unique minimum fixed set and optimal worst-case read count (its length).
    pub fn required(&self) -> Range<usize> {
        self.reads.clone()
    }

    /// Whether some inputs can finish before the worst-case read count.
    pub fn allows_early_exit(&self) -> bool {
        self.shortcut
    }

    /// Read high to low. A missing or out-of-range requested digit returns None.
    /// If only the units digit of the reduced problem remains and the prefix
    /// is zero, a multi-digit reduced divisor forces the answer to zero.
    pub fn evaluate(&self, mut read: impl FnMut(usize) -> Option<u64>) -> Option<u64> {
        if let Some(d) = self.reduced.to_u64() {
            let mut r = 0u128;
            for j in self.reads.clone().rev() {
                if self.shortcut && j == self.reads.start && r == 0 {
                    return Some(0);
                }
                let digit = read(j)?;
                if digit >= self.base {
                    return None;
                }
                let t = r * u128::from(self.base) + u128::from(digit);
                if j == self.reads.start {
                    return Some((t / u128::from(d)) as u64);
                }
                r = t % u128::from(d);
            }
            return Some(0);
        }
        let mut rem = Nat::zero();
        for j in self.reads.clone().rev() {
            if j == self.reads.start && rem.is_zero() {
                return Some(0);
            }
            let digit = read(j)?;
            if digit >= self.base {
                return None;
            }
            let (q, r) = rem
                .mul_small(self.base)
                .add_small(digit)
                .div_rem(&self.reduced)?;
            if j == self.reads.start {
                return q.to_u64();
            }
            rem = r;
        }
        Some(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_division_switches_transform_lengths_and_fallback() {
        let d = Nat::from_limbs(vec![u64::MAX - 18; 1500]);
        let plan = PreparedDivisor::new(&d, 4600).unwrap();
        let r = d.sub(&Nat::from_u64(1)).unwrap();
        // k=2048, k=4096, no shortening, and both lengths again.
        for size in [1500, 3000, 2100, 1499, 2999] {
            let q = Nat::from_limbs(vec![u64::MAX - 29; size]);
            let n = q.mul(&d).add(&r);
            assert_eq!(plan.div_rem(&n), (q, r.clone()));
        }
    }

    #[test]
    fn high_product_shared_plan_matches_knuth_and_handles_fallbacks() {
        let mut state = 0x9bdf_ad45_3521_22e1u64;
        let mut make = |n| {
            (0..n)
                .map(|_| {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    state
                })
                .collect::<Vec<_>>()
        };
        for lead in [1, 2, u64::MAX] {
            let mut limbs = make(1030);
            limbs[1029] = lead;
            let d = Nat::from_limbs(limbs);
            let plan = PreparedDivisor::new(&d, 2060).unwrap();
            let values = [2060, 2059, 2040, 2061].map(|w| Nat::from_limbs(make(w)));
            std::thread::scope(|scope| {
                for n in &values {
                    let (p, d) = (&plan, &d);
                    scope.spawn(move || assert_eq!(p.div_rem(n), n.div_rem_knuth(d).unwrap()));
                }
            });
            let q = Nat::from_limbs(make(1030));
            let exact = q.mul(&d);
            for n in [
                exact.add_small(1),
                exact.sub(&Nat::from_u64(1)).unwrap(),
                exact,
            ] {
                assert_eq!(plan.div_rem(&n), n.div_rem_knuth(&d).unwrap());
            }
        }
    }

    #[test]
    fn cyclic_prepared_division_needs_both_corrections() {
        // T = B^1024, d = 2T + floor(T/3). For this exact multiple
        // the two floor errors together drop the estimate by two.
        let mut limbs = vec![u64::MAX / 3; 1024];
        limbs.push(2);
        let d = Nat::from_limbs(limbs);
        let plan = PreparedDivisor::new(&d, 2050).unwrap();
        let q = plan
            .reciprocal
            .as_ref()
            .unwrap()
            .sub(&Nat::from_u64(2))
            .unwrap();
        let n = q.mul(&d);
        let high =
            Nat::from_limbs(n.limbs()[1024..].to_vec()).mul(plan.reciprocal.as_ref().unwrap());
        let estimate = Nat::from_limbs(high.limbs()[1026..].to_vec());
        assert_eq!(estimate.add_small(2), q);
        if crate::ntt_threshold() <= 1025 {
            assert_eq!(residual(&plan.spectra, &d, &n, &estimate), Some(d.add(&d)));
        }
        assert_eq!(plan.div_rem(&n), (q.clone(), Nat::zero()));
        for value in [
            n.add_small(1),
            n.sub(&Nat::from_u64(1)).unwrap(),
            Nat::from_limbs(vec![u64::MAX; 2050]),
            Nat::from_limbs(vec![1; 2051]),
        ] {
            assert_eq!(plan.div_rem(&value), value.div_rem_knuth(&d).unwrap());
        }
    }

    #[test]
    fn cyclic_residual_wraps_negative_residue_difference() {
        // Place q*d just below 2M and n just above it. Both factors
        // must have enough digits for the linear transform to exceed 2k.
        let modulus = Nat::from_limbs(vec![u64::MAX; 2048]);
        let twice = modulus.add(&modulus);
        let d = Nat::from_limbs(vec![1; 1025]);
        let (q, r) = twice.div_rem_knuth(&d).unwrap();
        assert!(!r.is_zero());
        if crate::ntt_threshold() <= 1025 {
            assert_eq!(
                residual(&ntt::DivisorSpectra::default(), &d, &twice.add_small(1), &q),
                Some(r.add_small(1))
            );
        }
    }

    #[test]
    fn prepared_matches_long_division_across_sizes_and_boundaries() {
        assert!(PreparedDivisor::new(&Nat::zero(), 4).is_none());
        let mut seed = 789u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed
        };
        for m in [1, 2, 3, 12, 53, 128, 260] {
            for top in [1, u64::MAX, next()] {
                let mut limbs: Vec<_> = (0..m).map(|_| next()).collect();
                limbs[m - 1] = top;
                let d = Nat::from_limbs(limbs);
                for width in [m - 1, m, m * 2] {
                    let p = PreparedDivisor::new(&d, width).unwrap();
                    let random = Nat::from_limbs((0..width).map(|_| next()).collect());
                    let multiple = d.mul(&Nat::from_u64(113));
                    for v in [
                        random,
                        Nat::zero(),
                        d.clone(),
                        multiple.clone(),
                        multiple.add_small(1),
                        multiple.sub(&Nat::from_u64(1)).unwrap(),
                        Nat::from_limbs(vec![u64::MAX; width]),
                        Nat::from_limbs(vec![1; width + 1]),
                    ] {
                        assert_eq!(p.div_rem(&v), v.div_rem_knuth(&d).unwrap());
                    }
                }
            }
        }
    }

    #[test]
    fn windows_match_long_division_and_zero_pad() {
        let a = Nat::from_u64(137);
        assert!(a.fractional_digits(&Nat::zero(), 0).is_none());
        for d in [
            Nat::from_u64(8),
            Nat::from_u64(97),
            Nat::from_u64(u64::MAX),
            Nat::from_limbs(vec![9, 7]),
        ] {
            for k in [0, 1, 7, 64, 193] {
                let r = a.mul_pow10(k).div_rem(&d).unwrap().1;
                let expected = r.mul_pow10(20).div_rem(&d).unwrap().0;
                let text: String = a
                    .fractional_digits(&d, k as u64)
                    .unwrap()
                    .take(20)
                    .map(|d| char::from(b'0' + d))
                    .collect();
                assert_eq!(text, format!("{:0>20}", expected.to_decimal()));
            }
        }
        assert_eq!(
            Nat::from_u64(1)
                .fractional_digits(&Nat::from_u64(7), u64::MAX)
                .unwrap()
                .next(),
            Some(8)
        );
    }

    #[test]
    fn exhaustive_answers_and_minimum_read_sets() {
        for b in (2u64..=7).chain([10]) {
            let width = 3;
            let limit = b.pow(width);
            for d in 1..=limit + 1 {
                for i in 0..=width {
                    let p =
                        QuotientDigitPlan::new(b, width as usize, &Nat::from_u64(d), i as usize)
                            .unwrap();
                    let digit = |a: u64| a / d / b.pow(i) % b;
                    let mut essential = [false; 3];
                    let mut min = usize::MAX;
                    let mut max = 0;
                    for a in 0..limit {
                        let mut reads = 0;
                        let result = p.evaluate(|j| {
                            reads += 1;
                            Some(a / b.pow(j as u32) % b)
                        });
                        assert_eq!(result, Some(digit(a)));
                        min = min.min(reads);
                        max = max.max(reads);
                        for (j, needed) in essential.iter_mut().enumerate() {
                            let w = b.pow(j as u32);
                            *needed |= a / w % b != 0 && digit(a) != digit(a - w);
                        }
                    }
                    assert_eq!(p.required().len(), max);
                    assert_eq!(p.allows_early_exit(), min < max);
                    for (j, needed) in essential.into_iter().enumerate() {
                        assert_eq!(p.required().contains(&j), needed);
                    }
                }
            }
        }
    }

    #[test]
    fn automatic_decimal_dispatch_matches_full_quotient() {
        let a = Nat::from_decimal("831047592386502198457236850235672145").unwrap();
        for d in [1, 2, 3, 10, 99, 125, 1000, u64::MAX] {
            let divisor = Nat::from_u64(d);
            let q = a.div_rem(&divisor).unwrap().0.to_decimal();
            for i in 0..40 {
                let expected = q.bytes().rev().nth(i).map_or(0, |d| d - b'0');
                for input in [&a, &Nat::from_limbs(a.to_limbs())] {
                    assert_eq!(input.quotient_digit(&divisor, i), Some(expected));
                }
            }
        }
    }

    #[test]
    fn decimal_plan_reads_only_essential_positions() {
        let d = Nat::from_u64(125);
        let plan = QuotientDigitPlan::new(10, 8, &d, 1).unwrap();
        assert_eq!(plan.required(), 1..5);
        let mut reads = vec![];
        assert_eq!(
            plan.evaluate(|j| {
                reads.push(j);
                Some(0)
            }),
            Some(0)
        );
        assert_eq!(reads, [4, 3, 2]);
        assert_eq!(plan.evaluate(|_| Some(10)), None);
        assert_eq!(plan.evaluate(|_| None), None);
        assert!(QuotientDigitPlan::new(1, 8, &d, 1).is_none());
        assert!(QuotientDigitPlan::new(10, 8, &Nat::zero(), 1).is_none());
        let large = Nat::from_limbs(vec![5, 2]);
        let a = large.mul_small(73);
        let text = a.as_decimal_str().as_bytes();
        let plan = QuotientDigitPlan::new(10, text.len(), &large, 1).unwrap();
        assert_eq!(
            plan.evaluate(|i| Some((text[text.len() - 1 - i] - b'0') as u64)),
            Some(7)
        );
    }
}
