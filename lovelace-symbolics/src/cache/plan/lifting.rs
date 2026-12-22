//! Integer forward differences on an affine slice of a polynomial DAG.
//! See proofs/incremental/Lifting.lean for the finite scale certificate.
use super::{EvaluationPlan, Op, Rat, cancel};
use lovelace_int::Int;
use lovelace_nat::Nat;
use lovelace_rational::RationalError;

const MAX_DEGREE: usize = 256;
const MAX_BITS: u64 = 65_536;

/// Exact samples for one fixed affine input grid. The only rational
/// normalization after setup occurs when returning a sample.
pub struct LiftedGrid {
    row: Vec<Int>,
    scale: Nat,
}

impl EvaluationPlan {
    /// Consume the plan and start a stream at the supplied origins, in
    /// input_names order. Input j at index i equals origin[j] + i * step[j].
    /// Each new grid needs a fresh plan. Setup evaluates degree + 1 samples,
    /// including for short streams. Use evaluate_ordered for isolated calls.
    ///
    /// Returns None on cancellation, a wrong input count, a failed seed
    /// evaluation, degree bound above 256, or seed numerator or common
    /// denominator above 65,536 bits. Later steps use arbitrary-size integer
    /// additions and do not repeat the seed evaluator's power preflight.
    pub fn lift_grid(mut self, axes: &[(&Rat, &Rat)]) -> Option<LiftedGrid> {
        if axes.len() != self.inputs.len() || cancel::check() {
            return None;
        }
        let d = self.grid_degree(axes)?;
        self.seed_grid(axes, d)
    }

    pub(super) fn grid_degree(&self, axes: &[(&Rat, &Rat)]) -> Option<usize> {
        let mut degrees = vec![0usize; self.slots.len()];
        for ((_, slot), (_, step)) in self.inputs.iter().zip(axes) {
            degrees[*slot] = usize::from(!step.is_zero());
        }
        for (i, slot) in self.slots.iter().enumerate() {
            let d = match &slot.op {
                Op::Input | Op::Literal => continue,
                Op::Fold(true, _, args) => args.iter().map(|&j| degrees[j]).max().unwrap_or(0),
                Op::Product(_, args) | Op::Fold(false, _, args) => args
                    .iter()
                    .try_fold(0usize, |d, &j| d.checked_add(degrees[j]))?,
                Op::Power(j, k) => degrees[*j].checked_mul(usize::try_from(*k).ok()?)?,
            };
            if d > MAX_DEGREE {
                return None;
            }
            degrees[i] = d;
        }
        degrees.last().copied()
    }

    pub(super) fn seed_grid(&mut self, axes: &[(&Rat, &Rat)], d: usize) -> Option<LiftedGrid> {
        // Keep the baseline until representative workloads justify the equality checks.
        self.seed_with::<false>(axes, d)
    }

    fn seed_with<const EARLY: bool>(
        &mut self,
        axes: &[(&Rat, &Rat)],
        d: usize,
    ) -> Option<LiftedGrid> {
        let mut x: Vec<_> = axes.iter().map(|&(start, _)| start.clone()).collect();
        let mut seeds = Vec::with_capacity(d + 1);
        let mut scale = Nat::from_u64(1);
        for i in 0..=d {
            let y = self.evaluate_ordered(&x.iter().collect::<Vec<_>>())?;
            if y.numerator().magnitude().bit_length() > MAX_BITS
                || y.denominator().bit_length() > MAX_BITS
            {
                return None;
            }
            if !y.denominator().is_one() && y.denominator() != &scale {
                scale = scale.lcm(y.denominator());
                if scale.bit_length() > MAX_BITS {
                    return None;
                }
            }
            seeds.push(y);
            if i < d {
                for (v, &(_, h)) in x.iter_mut().zip(axes) {
                    if !h.is_zero() {
                        *v = v.add(h)
                    }
                }
            }
        }
        let mut row = Vec::with_capacity(d + 1);
        for y in seeds {
            if cancel::check() {
                return None;
            }
            row.push(if y.denominator() == &scale {
                y.numerator().clone()
            } else {
                let (q, r) = scale.div_rem(y.denominator())?;
                if !r.is_zero() {
                    return None;
                }
                y.numerator().mul(&Int::from_nat(q))
            });
        }
        differences::<EARLY>(&mut row)?;
        Some(LiftedGrid { row, scale })
    }
}

fn differences<const EARLY: bool>(row: &mut Vec<Int>) -> Option<()> {
    // Descend so every right-hand side belongs to the previous order.
    let d = row.len() - 1;
    for order in 1..=d {
        if cancel::check() {
            return None;
        }
        // If this entire order is constant, every higher order is zero.
        // Retain its first entry, then apply the usual zero trimming.
        if EARLY && row[order..].iter().all(|x| x == &row[order - 1]) {
            row.truncate(order);
            break;
        }
        for j in (order..=d).rev() {
            row[j] = row[j].sub(&row[j - 1]);
        }
    }
    while row.len() > 1 && row.last()?.is_zero() {
        row.pop();
    }
    Some(())
}

#[cfg(test)]
mod triangle;

impl LiftedGrid {
    /// Smallest positive integer clearing the entire sequence.
    pub fn scale(&self) -> &Nat {
        &self.scale
    }
    /// Number of integer additions per advance, after dropping trailing zeros.
    pub fn order(&self) -> usize {
        self.row.len() - 1
    }
    /// Return the current exact sample and advance. Cancellation returns
    /// None without advancing. No lookahead is required after construction.
    pub fn next_value(&mut self) -> Option<Rat> {
        if cancel::check() {
            return None;
        }
        let y = if self.scale.is_one() {
            Rat::from_int(&self.row[0])
        } else {
            Rat::from_parts(self.row[0].clone(), self.scale.clone()).ok()?
        };
        self.advance();
        Some(y)
    }

    /// Emit a quotient of two polynomial streams. A pole returns
    /// Some(Err(DivisionByZero)) and advances both streams, even at 0/0.
    /// Cancellation returns None and leaves both positions unchanged.
    pub fn next_quotient(&mut self, divisor: &mut Self) -> Option<Result<Rat, RationalError>> {
        if cancel::check() {
            return None;
        }
        let b = &divisor.row[0];
        let value = if b.is_zero() {
            Err(RationalError::DivisionByZero)
        } else {
            let mut num = self.row[0].mul(&Int::from_nat(divisor.scale.clone()));
            if b.is_negative() {
                num = num.negate();
            }
            Rat::from_parts(num, self.scale.mul(b.magnitude()))
        };
        self.advance();
        divisor.advance();
        Some(value)
    }

    fn advance(&mut self) {
        // Ascend so the next higher difference still has its old value.
        for j in 0..self.order() {
            self.row[j] = self.row[j].add(&self.row[j + 1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Expr, cache::dag::Pool};
    fn plan(e: &Expr) -> EvaluationPlan {
        EvaluationPlan::build(&Pool::default().intern(e)).unwrap()
    }
    fn power(e: Expr, k: i64) -> Expr {
        Expr::Pow(Box::new(e), Box::new(Expr::num(k)))
    }
    fn r(a: i64, b: i64) -> Rat {
        Rat::from_i64(a).div(&Rat::from_i64(b)).unwrap()
    }
    #[test]
    fn minimal_scale_and_cancelled_degree() {
        let x = Expr::sym("x");
        // x(x-1)/2 takes integer values even with fractional coefficients.
        let e = Expr::Mul(vec![
            Expr::Num(r(1, 2)),
            x.clone(),
            Expr::Add(vec![x.clone(), Expr::num(-1)]),
        ]);
        let mut t = plan(&e).lift_grid(&[(&Rat::zero(), &Rat::one())]).unwrap();
        assert!(t.scale().is_one());
        assert_eq!(t.order(), 2);
        for i in 0..64 {
            assert_eq!(t.next_value(), Some(Rat::from_i64(i * (i - 1) / 2)))
        }
        let e = Expr::Add(vec![
            power(x.clone(), 8),
            Expr::Mul(vec![Expr::num(-1), power(x, 8)]),
            Expr::Num(r(1, 7)),
        ]);
        let mut t = plan(&e).lift_grid(&[(&r(1, 5), &r(-1, 3))]).unwrap();
        assert_eq!(t.order(), 0);
        assert_eq!(t.scale(), r(1, 7).denominator());
        assert_eq!(t.next_value(), Some(r(1, 7)));
    }
    #[test]
    fn mixed_graph_matches_independent_point_evaluation() {
        for k in [0, 1, 2, 5, 9, 16, 32] {
            let x = Expr::sym("x");
            let y = Expr::sym("y");
            let shared = Expr::Add(vec![x.clone(), y.clone(), Expr::Num(r(-2, 7))]);
            let e = Expr::Mul(vec![power(shared.clone(), k), shared, x, y, Expr::num(-2)]);
            let mut p = plan(&e);
            assert_eq!(p.input_names().collect::<Vec<_>>(), ["x", "y"]);
            let (mut a, mut b) = (r(2, 3), r(-3, 5));
            let (dx, dy) = (r(-1, 3), r(2, 5));
            let mut t = plan(&e).lift_grid(&[(&a, &dx), (&b, &dy)]).unwrap();
            for _ in 0..50 {
                let got = t.next_value().unwrap();
                assert_eq!(Some(got.clone()), p.evaluate_ordered(&[&a, &b]));
                assert_eq!(
                    got,
                    a.add(&b)
                        .add(&r(-2, 7))
                        .pow_i64(k + 1)
                        .unwrap()
                        .mul(&a)
                        .mul(&b)
                        .mul(&Rat::from_i64(-2))
                );
                a = a.add(&dx);
                b = b.add(&dy);
            }
        }
    }
    #[test]
    fn refusals_and_constant_axes() {
        let e = power(Expr::sym("x"), 257);
        assert!(plan(&e).lift_grid(&[]).is_none());
        assert!(plan(&e).lift_grid(&[(&Rat::one(), &Rat::one())]).is_none());
        let mut t = plan(&e).lift_grid(&[(&Rat::one(), &Rat::zero())]).unwrap();
        assert_eq!(t.order(), 0);
        let scope = cancel::arm(Some(std::time::Instant::now()));
        assert!(t.next_value().is_none());
        drop(scope);
        assert_eq!(t.next_value(), Some(Rat::one()));
        let big = Rat::from_i64(2).pow_i64(65536).unwrap();
        assert!(
            plan(&Expr::sym("x"))
                .lift_grid(&[(&big, &Rat::zero())])
                .is_none()
        );
    }
    #[test]
    fn quotient_preserves_poles_and_sign() {
        let x = Expr::sym("x");
        let mut top = plan(&x).lift_grid(&[(&r(-2, 3), &r(1, 3))]).unwrap();
        let mut bottom = plan(&x).lift_grid(&[(&r(-2, 5), &r(1, 5))]).unwrap();
        for i in -2..6 {
            assert_eq!(
                top.next_quotient(&mut bottom),
                Some(r(i, 3).checked_div(&r(i, 5)))
            );
        }
    }
}
