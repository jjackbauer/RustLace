//! Choose once per known-length affine stream. The inequalities are
//! proved for a normalized cost model in proofs/incremental/Selection.lean.
use super::{EvaluationPlan, LiftedGrid, Rat, cancel};
use lovelace_rational::RationalError;

/// Initial strategy selected for a finite grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridMode {
    /// Submit a complete vector at each point.
    Ordered,
    /// Submit only moving axes after a full first sample.
    Sparse,
    /// Advance an integer difference row.
    Lifted,
}

struct Direct<'a> {
    plan: EvaluationPlan,
    x: Vec<Rat>,
    axes: &'a [(&'a Rat, &'a Rat)],
    moving: Vec<usize>,
    first: bool,
    sparse: bool,
}

enum State<'a> {
    Direct(Box<Direct<'a>>),
    Lifted(LiftedGrid),
}

/// A finite exact stream. Consume with next_value, or pair two grids
/// with next_quotient. The mode is fixed at construction.
pub struct AdaptiveGrid<'a> {
    state: State<'a>,
    remaining: usize,
}

// Bounded by 90,592 units for the lift_grid degree cap.
fn setup(d: usize) -> usize {
    96 * (d + 1) + d * (d + 1) + 128
}

impl EvaluationPlan {
    /// Choose execution for count samples of origin + i * stride, in
    /// input_names order. The first point is i=0. A declined lift falls
    /// back to direct evaluation starting at the original coordinates.
    /// As with lift_grid, after seeding there is no per-sample power preflight.
    /// Use evaluate_ordered when that refusal behavior is required.
    pub fn adaptive_grid<'a>(
        self,
        axes: &'a [(&'a Rat, &'a Rat)],
        count: usize,
    ) -> Option<AdaptiveGrid<'a>> {
        if axes.len() != self.inputs.len() || cancel::check() {
            return None;
        }
        let degree = if count > 3 {
            self.grid_degree(axes).filter(|&d| count > setup(d) / 64)
        } else {
            None
        };
        self.start_grid(axes, count, degree)
    }

    /// Select numerator and denominator together for use with next_quotient.
    /// Axes are in each plan's own input order. Both grids must describe
    /// the same sample indices. A failed seed may leave one side direct.
    /// The power-budget semantics are the same as adaptive_grid.
    pub fn adaptive_quotient<'a>(
        self,
        axes: &'a [(&'a Rat, &'a Rat)],
        divisor: Self,
        other: &'a [(&'a Rat, &'a Rat)],
        count: usize,
    ) -> Option<(AdaptiveGrid<'a>, AdaptiveGrid<'a>)> {
        if axes.len() != self.inputs.len() || other.len() != divisor.inputs.len() || cancel::check()
        {
            return None;
        }
        let pair = if count > 3 {
            self.grid_degree(axes)
                .zip(divisor.grid_degree(other))
                .filter(|&(a, b)| count > a.max(b) && count > (setup(a) + setup(b)) / 128)
        } else {
            None
        };
        Some((
            self.start_grid(axes, count, pair.map(|p| p.0))?,
            divisor.start_grid(other, count, pair.map(|p| p.1))?,
        ))
    }

    fn start_grid<'a>(
        mut self,
        axes: &'a [(&'a Rat, &'a Rat)],
        count: usize,
        degree: Option<usize>,
    ) -> Option<AdaptiveGrid<'a>> {
        if let Some(d) = degree {
            if let Some(grid) = self.seed_grid(axes, d) {
                return Some(AdaptiveGrid {
                    state: State::Lifted(grid),
                    remaining: count,
                });
            }
            if cancel::check() {
                return None;
            }
        }
        let x = axes.iter().map(|(v, _)| (*v).clone()).collect();
        let moving: Vec<_> = axes
            .iter()
            .enumerate()
            .filter_map(|(i, (_, step))| (!step.is_zero()).then_some(i))
            .collect();
        let sparse = count > 1 && 2 * moving.len() + 1 < axes.len();
        let state = State::Direct(Box::new(Direct {
            plan: self,
            x,
            axes,
            moving,
            first: true,
            sparse,
        }));
        Some(AdaptiveGrid {
            state,
            remaining: count,
        })
    }
}

impl Direct<'_> {
    fn sample(&mut self) -> Option<Rat> {
        if !self.first {
            for &j in &self.moving {
                self.x[j] = self.x[j].add(self.axes[j].1);
            }
            if self.sparse && self.plan.can_apply_changes() {
                let changes: Vec<_> = self.moving.iter().map(|&j| (j, &self.x[j])).collect();
                return self.plan.evaluate_changes(&changes);
            }
        }
        self.first = false;
        if let [x] = self.x.as_slice() {
            return self.plan.evaluate_ordered(&[x]);
        }
        self.plan
            .evaluate_ordered(&self.x.iter().collect::<Vec<_>>())
    }
}
impl AdaptiveGrid<'_> {
    /// Strategy chosen for this stream. Sparse mode also sends complete
    /// assignments whenever the plan has evicted its baseline.
    pub fn mode(&self) -> GridMode {
        match &self.state {
            State::Lifted(_) => GridMode::Lifted,
            State::Direct(d) if d.sparse => GridMode::Sparse,
            State::Direct(_) => GridMode::Ordered,
        }
    }
    /// Samples left before exhaustion or terminal failure.
    pub fn remaining(&self) -> usize {
        self.remaining
    }
    /// Emit one sample. Exhaustion, cancellation or arithmetic failure
    /// returns None. A failed stream cannot resume with stale state.
    pub fn next_value(&mut self) -> Option<Rat> {
        if self.remaining == 0 {
            return None;
        }
        let y = match &mut self.state {
            State::Lifted(g) => g.next_value(),
            State::Direct(d) => d.sample(),
        };
        self.remaining = if y.is_some() { self.remaining - 1 } else { 0 };
        y
    }
    /// Pair equal remaining lengths at their current indices. Two lifted
    /// operands stay factored through the final normalization. A zero divisor
    /// consumes one point and reports DivisionByZero. Length mismatch
    /// returns None without consuming either side. Failure stops both.
    pub fn next_quotient(
        &mut self,
        other: &mut AdaptiveGrid<'_>,
    ) -> Option<Result<Rat, RationalError>> {
        if self.remaining == 0 || self.remaining != other.remaining {
            return None;
        }
        let result =
            if let (State::Lifted(a), State::Lifted(b)) = (&mut self.state, &mut other.state) {
                let out = a.next_quotient(b);
                if out.is_some() {
                    self.remaining -= 1;
                    other.remaining -= 1
                }
                out
            } else {
                self.next_value()
                    .zip(other.next_value())
                    .map(|(a, b)| a.checked_div(&b))
            };
        if result.is_none() {
            self.remaining = 0;
            other.remaining = 0
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Expr, cache::dag::Pool};

    fn plan(e: &Expr) -> EvaluationPlan {
        EvaluationPlan::build(&Pool::default().intern(e)).unwrap()
    }
    fn power(k: i64) -> Expr {
        Expr::Pow(Box::new(Expr::sym("x")), Box::new(Expr::num(k)))
    }

    #[test]
    fn strict_threshold_and_finite_length() {
        let x = Rat::from_i64(4);
        let h = Rat::from_i64(-1);
        let axes = [(&x, &h)];
        for n in [0, 1, 6, 9, 10, 64] {
            let mut g = plan(&power(4)).adaptive_grid(&axes, n).unwrap();
            assert_eq!(
                g.mode(),
                if n > 9 {
                    GridMode::Lifted
                } else {
                    GridMode::Ordered
                }
            );
            for i in 0..n {
                assert_eq!(g.remaining(), n - i);
                assert_eq!(g.next_value(), Rat::from_i64(4 - i as i64).pow_i64(4));
            }
            assert_eq!(g.remaining(), 0);
            assert_eq!(g.next_value(), None);
        }
        assert!(plan(&power(4)).adaptive_grid(&[], 5).is_none());
    }

    #[test]
    fn sparse_repeated_edges_and_constant_axes() {
        let expr = Expr::Add(vec![
            Expr::sym("x"),
            Expr::sym("x"),
            Expr::sym("a"),
            Expr::sym("b"),
            Expr::sym("c"),
        ]);
        let one = Rat::one();
        let zero = Rat::zero();
        let axes = [(&zero, &one), (&one, &zero), (&one, &zero), (&one, &zero)];
        let mut g = plan(&expr).adaptive_grid(&axes, 5).unwrap();
        assert_eq!(g.mode(), GridMode::Sparse);
        for i in 0..5 {
            assert_eq!(g.next_value(), Some(Rat::from_i64(3 + 2 * i)))
        }
    }

    #[test]
    fn declined_lift_restarts_at_origin() {
        let zero = Rat::zero();
        let huge = Rat::from_i64(2).pow_i64(65536).unwrap();
        let axes = [(&zero, &huge)];
        let mut g = plan(&Expr::sym("x")).adaptive_grid(&axes, 16).unwrap();
        assert_eq!(g.mode(), GridMode::Ordered);
        assert_eq!(g.next_value(), Some(zero.clone()));
        assert_eq!(g.next_value(), Some(huge.clone()));
        let mut high = plan(&power(257)).adaptive_grid(&axes, 999).unwrap();
        assert_eq!(high.mode(), GridMode::Ordered);
        assert_eq!(high.next_value(), Some(zero.clone()));
    }

    #[test]
    fn mixed_and_factored_quotients_keep_poles_and_positions() {
        let start = Rat::from_i64(-2);
        let step = Rat::one();
        let axes = [(&start, &step)];
        for n in [4, 16, 32] {
            let mut a = plan(&power(8)).adaptive_grid(&axes, n).unwrap();
            let mut b = plan(&power(1)).adaptive_grid(&axes, n).unwrap();
            if n == 16 {
                assert_eq!((a.mode(), b.mode()), (GridMode::Ordered, GridMode::Lifted));
            }
            let mut wrong = plan(&power(1)).adaptive_grid(&axes, n - 1).unwrap();
            assert_eq!(a.next_quotient(&mut wrong), None);
            assert_eq!((a.remaining(), wrong.remaining()), (n, n - 1));
            for i in 0..n {
                let x = Rat::from_i64(i as i64 - 2);
                assert_eq!(
                    a.next_quotient(&mut b),
                    Some(x.pow_i64(8).unwrap().checked_div(&x))
                );
            }
            assert_eq!((a.remaining(), b.remaining()), (0, 0));
        }
    }

    #[test]
    fn cancellation_stops_both_streams() {
        let one = Rat::one();
        let axes = [(&one, &one)];
        for n in [4, 16, 32] {
            let mut a = plan(&power(8)).adaptive_grid(&axes, n).unwrap();
            let mut b = plan(&power(1)).adaptive_grid(&axes, n).unwrap();
            let guard = cancel::arm(Some(std::time::Instant::now()));
            assert_eq!(a.next_quotient(&mut b), None);
            drop(guard);
            assert_eq!((a.remaining(), b.remaining()), (0, 0));
        }
    }

    #[test]
    fn joint_dispatch_amortizes_both_seeds() {
        let one = Rat::one();
        let axes = [(&one, &one)];
        for n in [4, 15, 16, 20, 21] {
            let (mut a, mut b) = plan(&power(11))
                .adaptive_quotient(&axes, plan(&power(3)), &axes, n)
                .unwrap();
            let expected = if n > 15 {
                GridMode::Lifted
            } else {
                GridMode::Ordered
            };
            assert_eq!((a.mode(), b.mode()), (expected, expected));
            for i in 1..=n {
                assert_eq!(
                    a.next_quotient(&mut b),
                    Some(Ok(Rat::from_i64(i as i64).pow_i64(8).unwrap()))
                );
            }
        }
    }
}
