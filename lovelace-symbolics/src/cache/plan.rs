//! A register per unique node. Edges point to later instructions, so taking
//! the least pending index settles every changed parent before its consumers.
mod selection;
pub use selection::{AdaptiveGrid, GridMode};
mod bindings;
mod lifting;
pub use lifting::LiftedGrid;
mod product;
use super::dag::{Node, Root};
use crate::{Expr, Rat, cancel};
use bindings::Batch;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::Arc,
};

enum Op {
    Literal,
    Input,
    Fold(bool, Option<usize>, Vec<usize>),
    Product(usize, Vec<usize>),
    Power(usize, i64),
}

impl Op {
    // One visit and one read per operand, as in Incremental.work.
    fn work(&self) -> usize {
        match self {
            Self::Input | Self::Literal => 0,
            Self::Power(..) => 2,
            Self::Fold(_, _, args) | Self::Product(_, args) => 1 + args.len(),
        }
    }
}

// Only remember masks where a measured incremental pass cost at least
// as much as a linear sweep in our model. Re-sample after seven sweeps.
#[derive(Default)]
struct Policy {
    dense: [(u64, u8); 4],
    next: usize,
}

impl Policy {
    fn sweep(&mut self, mask: u64) -> bool {
        for (key, remaining) in &mut self.dense {
            if *key == mask && *remaining > 0 {
                *remaining -= 1;
                return true;
            }
        }
        false
    }

    fn record(&mut self, mask: u64, forecast: usize, full: usize) {
        if forecast >= full {
            self.dense[self.next] = (mask, 7);
            self.next = (self.next + 1) % self.dense.len();
        }
    }
}

struct Register {
    op: Op,
    // Retain the operand position even when a user is already queued.
    users: Vec<(usize, usize)>,
    value: Rat,
    pending: bool,
}

/// Reusable storage for one exact polynomial. Use a separate plan per stream.
/// Callers can drop the original graph or clear its cache after compilation.
#[derive(Default)]
pub struct EvaluationPlan {
    slots: Vec<Register>,
    inputs: Vec<(String, usize)>,
    layout: Vec<usize>,
    queue: BinaryHeap<Reverse<usize>>,
    ready: bool,
    policy: Policy,
    full_work: usize,
    swept: bool,
    // Old operands live only until the end of this update.
    previous: Vec<Option<Rat>>,
    touched: Vec<usize>,
    products: product::Products,
    // One buffer per patchable sum. Each entry is a source slot per changed edge.
    sums: Vec<Vec<usize>>,
    patched: usize,
    evaluated: usize,
    limbs: usize,
}

fn size(v: &Rat) -> usize {
    v.numerator().magnitude().limb_count() + v.denominator().limb_count()
}

impl EvaluationPlan {
    pub(super) fn build(root: &Root) -> Option<Self> {
        let mut plan = Self::default();
        plan.emit(root, &mut HashMap::new())?;
        plan.queue.reserve(plan.slots.len());
        if plan
            .slots
            .iter()
            .any(|s| matches!(&s.op, Op::Fold(_, Some(_), _)) || matches!(s.op, Op::Product(..)))
        {
            plan.previous.resize_with(plan.slots.len(), || None);
            plan.touched.reserve(plan.slots.len());
        }
        Some(plan)
    }

    fn emit(&mut self, root: &Root, ids: &mut HashMap<*const Node, usize>) -> Option<usize> {
        if cancel::check() {
            return None;
        }
        let ptr = Arc::as_ptr(root);
        if let Some(&id) = ids.get(&ptr) {
            return Some(id);
        }
        let mut value = Rat::zero();
        let op = match root.as_ref() {
            Node::Leaf(e) => match e.as_ref() {
                Expr::Num(n) => {
                    value = n.clone();
                    Op::Literal
                }
                Expr::Sym(s) => {
                    self.inputs.push((s.clone(), self.slots.len()));
                    Op::Input
                }
                _ => return None,
            },
            Node::Add(args) | Node::Mul(args) => {
                let args = args
                    .iter()
                    .map(|a| self.emit(a, ids))
                    .collect::<Option<Vec<_>>>()?;
                let sum = matches!(root.as_ref(), Node::Add(_));
                if !sum && args.len() >= 5 {
                    Op::Product(self.products.allocate(args.len()), args)
                } else {
                    let buffer = (sum && args.len() >= 4).then(|| {
                        self.sums.push(Vec::new());
                        self.sums.len() - 1
                    });
                    Op::Fold(sum, buffer, args)
                }
            }
            Node::Pow(base, exp) => {
                let Node::Leaf(e) = exp.as_ref() else {
                    return None;
                };
                let Expr::Num(n) = e.as_ref() else {
                    return None;
                };
                Op::Power(self.emit(base, ids)?, n.to_i64().filter(|k| *k >= 0)?)
            }
            _ => return None,
        };
        let id = self.slots.len();
        let deps = match &op {
            Op::Fold(_, _, args) | Op::Product(_, args) => args.as_slice(),
            Op::Power(i, _) => std::slice::from_ref(i),
            _ => &[],
        };
        for (pos, &i) in deps.iter().enumerate() {
            self.slots[i].users.push((id, pos));
        }
        self.full_work += op.work();
        self.limbs += size(&value);
        self.slots.push(Register {
            op,
            users: Vec::new(),
            value,
            pending: false,
        });
        ids.insert(ptr, id);
        Some(id)
    }

    /// Arithmetic instructions executed during the last evaluation attempt.
    pub fn last_evaluated(&self) -> usize {
        self.evaluated
    }

    /// Whether the latest attempt selected a full pass (including initialization).
    pub fn last_full_pass(&self) -> bool {
        self.swept
    }

    /// Long sums updated by subtracting and replacing changed occurrences.
    pub fn last_patched_sums(&self) -> usize {
        self.patched
    }

    /// Products updated via cached cofactors or guarded exact division.
    pub fn last_patched_products(&self) -> usize {
        self.products.patched
    }

    /// Products evaluated with an already cached group of unchanged factors.
    pub fn last_cofactor_hits(&self) -> usize {
        self.products.hits
    }

    /// Previously displaced cofactors restored after exact validation.
    pub fn last_restored_cofactors(&self) -> usize {
        self.products.restored
    }

    /// Groups widened or narrowed by the adaptive policy.
    pub fn last_regrouped_products(&self) -> usize {
        self.products.regrouped
    }

    /// Long products resolved by a zero factor on the last attempt.
    pub fn last_zero_products(&self) -> usize {
        self.products.zeros
    }

    /// Same binding rules as Graph::evaluate. Failed runs invalidate the
    /// working state. Large intermediate values are released after use.
    pub fn evaluate(&mut self, bindings: &[(&str, &Rat)]) -> Option<Rat> {
        self.evaluate_batch(Batch::Named(bindings))
    }

    fn evaluate_batch(&mut self, batch: Batch<'_>) -> Option<Rat> {
        self.evaluated = 0;
        self.swept = false;
        self.patched = 0;
        self.products.patched = 0;
        self.products.hits = 0;
        self.products.zeros = 0;
        self.products.prepared = false;
        self.products.restored = 0;
        self.products.regrouped = 0;
        let result = if cancel::check() {
            None
        } else {
            self.update(batch)
        };
        for i in self.touched.drain(..) {
            self.previous[i] = None;
        }
        if result.is_none() || self.limbs + self.products.limbs > 8192 {
            self.products.clear();
            for edges in &mut self.sums {
                edges.clear();
            }
            self.ready = false;
            self.policy = Policy::default();
            self.queue.clear();
            self.limbs = 0;
            for slot in &mut self.slots {
                slot.pending = false;
                if !matches!(slot.op, Op::Literal) {
                    slot.value = Rat::zero();
                }
                self.limbs += size(&slot.value);
            }
        }
        result
    }

    fn enqueue_users(&mut self, i: usize) {
        let (prefix, later) = self.slots.split_at_mut(i + 1);
        for &(j, pos) in &prefix[i].users {
            let consumer = &mut later[j - i - 1];
            if let Op::Product(id, args) = &consumer.op {
                if args.len() <= 64 {
                    self.products.mark(*id, pos);
                }
            }
            if let Op::Fold(_, Some(id), _) = consumer.op {
                self.sums[id].push(i);
            }
            if !consumer.pending {
                consumer.pending = true;
                self.queue.push(Reverse(j));
            }
        }
    }

    fn store(&mut self, i: usize, value: Rat, remember: bool) {
        let slot = &mut self.slots[i];
        self.limbs = self.limbs - size(&slot.value) + size(&value);
        let old = std::mem::replace(&mut slot.value, value);
        if remember && !self.previous.is_empty() {
            self.previous[i] = Some(old);
            self.touched.push(i);
        }
    }

    fn execute<const FULL: bool>(&mut self, i: usize) -> Option<()> {
        if cancel::check() {
            return None;
        }
        let get = |j: usize| &self.slots[j].value;
        let value = match &self.slots[i].op {
            Op::Input | Op::Literal => return Some(()),
            Op::Power(j, k) => get(*j).pow_i64(*k)?,
            Op::Product(id, args) => {
                self.products
                    .evaluate(*id, args, &self.slots, &self.previous, get(i), FULL)?
            }
            Op::Fold(_, Some(id), args) if !FULL && 2 * self.sums[*id].len() < args.len() - 1 => {
                // One notification per occurrence, including repeated references.
                let mut acc = get(i).clone();
                for &j in &self.sums[*id] {
                    if cancel::check() {
                        return None;
                    }
                    acc = acc.sub(self.previous[j].as_ref()?).add(get(j));
                }
                self.patched += 1;
                acc
            }
            Op::Fold(sum, _, args) => {
                let mut terms = args.iter().map(|&j| get(j));
                let mut acc = terms
                    .next()
                    .cloned()
                    .unwrap_or_else(|| if *sum { Rat::zero() } else { Rat::one() });
                for v in terms {
                    if cancel::check() {
                        return None;
                    }
                    acc = if *sum { acc.add(v) } else { acc.mul(v) };
                }
                acc
            }
        };
        if let Op::Fold(_, Some(id), _) = self.slots[i].op {
            self.sums[id].clear();
        }
        self.evaluated += 1;
        if FULL || self.slots[i].value != value {
            self.store(i, value, !FULL);
            if !FULL {
                self.enqueue_users(i);
            }
        }
        Some(())
    }

    fn update(&mut self, batch: Batch<'_>) -> Option<Rat> {
        let count = self.prepare(batch)?;
        let tracked = self.inputs.len() <= 64;
        let mut changed = 0u64;
        let mut sign_flip = false;
        for j in 0..count {
            let (k, v) = match batch {
                Batch::Named(args) => (j, args[self.layout[j]].1),
                Batch::Ordered(values) => (j, values[j]),
                Batch::Changes(changes) => changes[j],
            };
            let i = self.inputs[k].1;
            let old = &self.slots[i].value;
            if self.ready && old == v {
                continue;
            }
            if self.ready {
                if tracked {
                    changed |= 1 << k;
                    // Opposite signs can leave even powers unchanged.
                    sign_flip |= old.is_negative() != v.is_negative();
                } else {
                    self.enqueue_users(i);
                }
            }
            self.store(i, v.clone(), self.ready);
        }
        let predict = tracked && changed != 0 && !sign_flip;
        self.swept = !self.ready || (predict && self.policy.sweep(changed));
        if self.swept {
            for i in 0..self.slots.len() {
                self.execute::<true>(i)?;
            }
            self.ready = true;
        } else {
            let mut bits = changed;
            while bits != 0 {
                let k = bits.trailing_zeros() as usize;
                self.enqueue_users(self.inputs[k].1);
                bits &= bits - 1;
            }
            let mut work = 0;
            while let Some(Reverse(i)) = self.queue.pop() {
                self.slots[i].pending = false;
                work += self.slots[i].op.work();
                self.execute::<false>(i)?;
            }
            // A structural visit count misses savings inside sums and products.
            if predict
                && self.patched == 0
                && self.products.patched == 0
                && self.products.zeros == 0
                && !self.products.prepared
            {
                self.policy
                    .record(changed, work + self.evaluated + 1, self.full_work);
            }
        }
        if cancel::check() {
            return None;
        }
        Some(self.slots.last()?.value.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::dag::Pool;
    use std::time::Instant;

    fn power(name: &str, exponent: i64) -> Expr {
        Expr::Pow(Box::new(Expr::sym(name)), Box::new(Expr::num(exponent)))
    }

    #[test]
    fn patches_count_repeated_edges_and_discard_old_values() {
        let x = Expr::sym("x");
        let mut terms = vec![x.clone(), x, Expr::sym("y")];
        terms.extend((1..=4).map(Expr::num));
        let sum = Expr::Add(terms);
        let mut p = EvaluationPlan::build(&Pool::default().intern(&sum)).unwrap();
        let half = Rat::one().div(&Rat::from_i64(2)).unwrap();
        let one = Rat::one();
        for (n, expected) in [(1, 0), (2, 1), (3, 1), (-2, 1)] {
            let v = Rat::from_i64(n).mul(&half);
            assert_eq!(
                p.evaluate(&[("x", &v), ("y", &one)]),
                Some(Rat::from_i64(n + 11))
            );
            assert_eq!(p.last_patched_sums(), expected);
            assert!(p.previous.iter().all(Option::is_none));
        }
        assert_eq!(p.evaluate(&[("x", &half)]), None);
        assert!(p.previous.iter().all(Option::is_none));
        assert_eq!(
            p.evaluate(&[("x", &half), ("y", &one)]),
            Some(Rat::from_i64(12))
        );
        assert!(p.last_full_pass());
        assert_eq!(
            p.evaluate(&[("x", &one), ("y", &half)]),
            Some(Rat::from_i64(12).add(&half))
        );
        // Three occurrences cost six replacements, tying the full fold.
        assert_eq!(p.last_patched_sums(), 0);
    }

    #[test]
    fn nested_sums_match_fresh_evaluation_across_mode_changes() {
        let inner = Expr::Add((1..=6).map(|k| power("x", k)).collect());
        let e = Expr::Add(vec![
            inner.clone(),
            inner,
            Expr::sym("y"),
            power("y", 2),
            power("y", 3),
            power("y", 4),
            power("y", 5),
        ]);
        let mut p = EvaluationPlan::build(&Pool::default().intern(&e)).unwrap();
        for i in 0..128 {
            let x = Rat::from_i64(i % 13 - 6).div(&Rat::from_i64(3)).unwrap();
            let y = Rat::from_i64(if i % 16 < 8 { i % 7 } else { 4 });
            let terms =
                |r: &Rat, n| (1..=n).fold(Rat::zero(), |s, k| s.add(&r.pow_i64(k).unwrap()));
            let a = terms(&x, 6);
            assert_eq!(
                p.evaluate(&[("x", &x), ("y", &y)]),
                Some(a.add(&a).add(&terms(&y, 5)))
            );
        }
    }

    #[test]
    fn policy_separates_masks_and_resamples_after_seven_sweeps() {
        let e = Expr::Add(vec![Expr::sym("x"), power("y", 2), power("y", 3)]);
        let mut p = EvaluationPlan::build(&Pool::default().intern(&e)).unwrap();
        let mut check = |x, y, full, count| {
            let got = p.evaluate(&[("y", &Rat::from_i64(y)), ("x", &Rat::from_i64(x))]);
            assert_eq!(got, Some(Rat::from_i64(x + y * y + y * y * y)));
            assert_eq!((p.last_full_pass(), p.last_evaluated()), (full, count));
        };
        check(1, 1, true, 3);
        check(2, 2, false, 3);
        for i in 3..10 {
            check(i, i, true, 3);
            check(i + 100, i, false, 1);
            check(i + 100, i, false, 0);
        }
        check(10, 10, false, 3);
        check(11, 11, true, 3);
        check(12, -11, false, 3);
    }

    #[test]
    fn same_mask_can_become_sparse_and_recover() {
        let product = Expr::Mul(vec![Expr::sym("x"), Expr::sym("y")]);
        let e = Expr::Add(
            (2..7)
                .map(|k| Expr::Pow(Box::new(product.clone()), Box::new(Expr::num(k))))
                .collect(),
        );
        let mut p = EvaluationPlan::build(&Pool::default().intern(&e)).unwrap();
        let mut check = |x, y| {
            let got = p.evaluate(&[("x", &Rat::from_i64(x)), ("y", &Rat::from_i64(y))]);
            assert_eq!(
                got,
                Some(Rat::from_i64((2..7).map(|k| (x * y).pow(k)).sum()))
            );
            (p.last_full_pass(), p.last_evaluated())
        };
        check(1, 1);
        assert_eq!(check(2, 1), (false, 7));
        check(2, 0);
        for x in 3..10 {
            assert_eq!(check(x, 0), (true, 7));
        }
        assert_eq!(check(10, 0), (false, 1));
        assert_eq!(check(11, 0), (false, 1));
    }

    #[test]
    fn wider_plans_keep_incremental_propagation() {
        let names: Vec<_> = (0..65).map(|i| format!("x{i}")).collect();
        let e = Expr::Add(names.iter().map(|name| power(name, 2)).collect());
        let mut p = EvaluationPlan::build(&Pool::default().intern(&e)).unwrap();
        let one = Rat::one();
        let two = Rat::from_i64(2);
        let mut args: Vec<_> = names.iter().map(|s| (s.as_str(), &one)).collect();
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(65)));
        args[64].1 = &two;
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(68)));
        assert_eq!(p.last_evaluated(), 2);
    }

    #[test]
    fn propagation_stops_at_equal_values_and_merges_shared_paths() {
        let x = power("x", 2);
        let y = power("y", 3);
        let e = Expr::Add(vec![x.clone(), y.clone(), Expr::Mul(vec![x, y])]);
        let mut p = EvaluationPlan::build(&Pool::default().intern(&e)).unwrap();
        for (a, b, count) in [
            (2, 1, 4),
            (-2, 1, 1),
            (-2, 1, 0),
            (3, 1, 3),
            (4, 2, 4),
            (4, 0, 3),
        ] {
            let result = p.evaluate(&[("y", &Rat::from_i64(b)), ("x", &Rat::from_i64(a))]);
            assert_eq!(
                result,
                Some(Rat::from_i64(a * a + b * b * b + a * a * b * b * b))
            );
            assert_eq!(p.last_evaluated(), count);
        }
    }

    #[test]
    fn errors_cannot_publish_partial_registers() {
        let e = Expr::Add(vec![power("x", 2), power("y", i64::MAX)]);
        let mut p = EvaluationPlan::build(&Pool::default().intern(&e)).unwrap();
        let one = Rat::one();
        let two = Rat::from_i64(2);
        let valid = [("x", &one), ("y", &one)];
        assert_eq!(p.evaluate(&valid), Some(two.clone()));
        assert_eq!(p.evaluate(&[("x", &two), ("y", &two)]), None);
        assert_eq!(p.evaluate(&valid), Some(two.clone()));
        assert_eq!(p.evaluate(&[("x", &two)]), None);
        assert_eq!(p.evaluate(&[("x", &one), ("x", &one), ("y", &one)]), None);
        {
            let _guard = cancel::arm(Some(Instant::now()));
            assert_eq!(p.evaluate(&valid), None);
        }
        assert_eq!(p.evaluate(&valid), Some(two));
        assert!(EvaluationPlan::build(&Pool::default().intern(&power("x", -1))).is_none());
    }
}
