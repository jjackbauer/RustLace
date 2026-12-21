//! Convert complete or partial input batches to plan-local indices.
use super::{EvaluationPlan, Rat};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
pub(super) enum Batch<'a> {
    Named(&'a [(&'a str, &'a Rat)]),
    Ordered(&'a [&'a Rat]),
    Changes(&'a [(usize, &'a Rat)]),
}

impl EvaluationPlan {
    /// Names in the order expected by evaluate_ordered. Indices are local
    /// to this compiled plan and remain stable across state resets.
    pub fn input_names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.inputs.iter().map(|(name, _)| name.as_str())
    }

    /// Resolve once during stream setup. Returns None for unknown names.
    pub fn input_index(&self, name: &str) -> Option<usize> {
        self.input_names().position(|s| s == name)
    }

    /// Supply every input in input_names order, including on initialization.
    /// A wrong length or failed evaluation invalidates numeric state.
    pub fn evaluate_ordered(&mut self, values: &[&Rat]) -> Option<Rat> {
        self.evaluate_batch(Batch::Ordered(values))
    }

    /// True when a complete baseline is retained for evaluate_changes.
    /// Large results can be returned successfully without retaining state.
    pub fn can_apply_changes(&self) -> bool {
        self.ready
    }

    /// Assign changed inputs by plan-local index. Omitted inputs retain
    /// their previous values. Requires a retained baseline. Duplicate or
    /// out-of-range indices and evaluation failures invalidate that baseline.
    /// An empty batch returns the current result when the plan is ready.
    pub fn evaluate_changes(&mut self, changes: &[(usize, &Rat)]) -> Option<Rat> {
        self.evaluate_batch(Batch::Changes(changes))
    }

    pub(super) fn prepare(&mut self, batch: Batch<'_>) -> Option<usize> {
        let n = self.inputs.len();
        match batch {
            Batch::Ordered(values) => (values.len() == n).then_some(n),
            Batch::Changes(changes) => {
                if !self.ready || changes.len() > n {
                    return None;
                }
                // Small indices use a mask even on plans with many inputs.
                let mut low = 0u64;
                let mut high = HashSet::new();
                for &(index, _) in changes {
                    if index >= n {
                        return None;
                    }
                    if index < 64 {
                        let bit = 1u64 << index;
                        if low & bit != 0 {
                            return None;
                        }
                        low |= bit;
                    } else if !high.insert(index) {
                        return None;
                    }
                }
                Some(changes.len())
            }
            Batch::Named(args) => {
                if args.len() < n {
                    return None;
                }
                // Only a complete permutation certifies uniqueness of ALL
                // supplied names. With extra names always check duplicates.
                if args.len() == n
                    && self.layout.len() == n
                    && self
                        .inputs
                        .iter()
                        .zip(&self.layout)
                        .all(|((name, _), &j)| args.get(j).is_some_and(|(s, _)| *s == name))
                {
                    return Some(n);
                }
                self.layout.clear();
                if args.len() <= 4 {
                    for (j, (name, _)) in args.iter().enumerate() {
                        if args[..j].iter().any(|(s, _)| s == name) {
                            return None;
                        }
                    }
                    for (name, _) in &self.inputs {
                        self.layout.push(args.iter().position(|(s, _)| *s == name)?);
                    }
                } else {
                    let mut positions = HashMap::with_capacity(args.len());
                    for (j, &(name, _)) in args.iter().enumerate() {
                        if positions.insert(name, j).is_some() {
                            return None;
                        }
                    }
                    for (name, _) in &self.inputs {
                        self.layout.push(*positions.get(name.as_str())?);
                    }
                }
                Some(n)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cancel;
    use crate::{Expr, cache::dag::Pool};
    use std::time::Instant;

    fn sum(n: usize) -> EvaluationPlan {
        let e = Expr::Add((0..n).map(|i| Expr::sym(&format!("x{i}"))).collect());
        EvaluationPlan::build(&Pool::default().intern(&e)).unwrap()
    }

    #[test]
    fn named_accepts_permutations_and_checks_extras_after_cached_layout() {
        let mut p = sum(5);
        let a = Rat::from_i64(2);
        let b = Rat::from_i64(-3);
        let mut args = [("x4", &a), ("x3", &a), ("x2", &b), ("x1", &a), ("x0", &a)];
        for _ in 0..5 {
            assert_eq!(p.evaluate(&args), Some(Rat::from_i64(5)));
            let i = p.input_index("x2").unwrap();
            assert_eq!(p.evaluate_changes(&[(i, &a)]), Some(Rat::from_i64(10)));
            assert_eq!(p.evaluate(&args), Some(Rat::from_i64(5)));
            args.rotate_left(1);
        }
        let mut extra = args.to_vec();
        extra.insert(0, ("unused", &a));
        assert_eq!(p.evaluate(&extra), Some(Rat::from_i64(5)));
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(5)));
        extra.push(("unused", &b));
        assert_eq!(p.evaluate(&extra), None);
        assert!(!p.can_apply_changes());
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(5)));
        args[0] = args[1];
        assert_eq!(p.evaluate(&args), None);
        assert_eq!(p.evaluate_changes(&[]), None);
        assert_eq!(p.input_index("unused"), None);
    }

    #[test]
    fn changes_require_baseline_and_recover_after_invalid_batches() {
        let mut p = sum(70);
        let one = Rat::one();
        let two = Rat::from_i64(2);
        assert_eq!(p.evaluate_changes(&[(1, &one)]), None);
        assert_eq!(p.evaluate_ordered(&[&one; 69]), None);
        for bad in [
            [(0, &one), (0, &two)],
            [(69, &one), (69, &one)],
            [(1, &two), (70, &one)],
        ] {
            assert_eq!(p.evaluate_ordered(&[&one; 70]), Some(Rat::from_i64(70)));
            assert_eq!(
                p.evaluate_changes(&[(69, &two), (0, &two)]),
                Some(Rat::from_i64(72))
            );
            assert_eq!(p.evaluate_changes(&[]), Some(Rat::from_i64(72)));
            assert_eq!(p.last_evaluated(), 0);
            assert_eq!(p.evaluate_changes(&bad), None);
            assert!(!p.can_apply_changes());
            assert_eq!(p.evaluate_changes(&[]), None);
        }
    }

    #[test]
    fn cancelled_or_unretained_batch_requires_a_full_refresh() {
        let mut p = sum(5);
        let one = Rat::one();
        assert!(p.evaluate_ordered(&[&one; 5]).is_some());
        {
            let _guard = cancel::arm(Some(Instant::now()));
            assert_eq!(p.evaluate_changes(&[]), None);
        }
        assert!(!p.can_apply_changes());
        assert!(p.evaluate_ordered(&[&one; 5]).is_some());
        p.limbs = 8193;
        assert_eq!(p.evaluate_changes(&[]), Some(Rat::from_i64(5)));
        assert!(!p.can_apply_changes());
        assert_eq!(p.evaluate_changes(&[]), None);
    }

    #[test]
    fn sparse_stream_matches_full_evaluation_with_repeated_and_hidden_inputs() {
        let e = Expr::Mul(vec![
            Expr::sym("x"),
            Expr::sym("x"),
            Expr::sym("z"),
            Expr::sym("w"),
            Expr::sym("y"),
            Expr::sym("u"),
        ]);
        let root = Pool::default().intern(&e);
        let mut p = EvaluationPlan::build(&root).unwrap();
        let names: Vec<_> = p.input_names().map(String::from).collect();
        let mut values = vec![Rat::one(); names.len()];
        assert_eq!(
            p.evaluate_ordered(&values.iter().collect::<Vec<_>>()),
            Some(Rat::one())
        );
        for i in 0..1024 {
            let k = i % names.len();
            values[k] = Rat::from_i64(((i * 17) % 23) as i64 - 11)
                .div(&Rat::from_i64((i % 7 + 1) as i64))
                .unwrap();
            let expected = names.iter().zip(&values).fold(Rat::one(), |a, (name, v)| {
                if name == "x" {
                    a.mul(v).mul(v)
                } else {
                    a.mul(v)
                }
            });
            assert_eq!(p.evaluate_changes(&[(k, &values[k])]), Some(expected));
        }
    }
}
