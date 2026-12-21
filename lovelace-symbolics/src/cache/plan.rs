//! A register per unique node. Edges point to later instructions, so taking
//! the least pending index settles every changed parent before its consumers.
use super::dag::{Node, Root};
use crate::{Expr, Rat, cancel};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::Arc,
};

enum Op {
    Literal,
    Input,
    Fold(bool, Vec<usize>),
    Power(usize, i64),
}

struct Register {
    op: Op,
    users: Vec<usize>,
    value: Rat,
    pending: bool,
}

/// Reusable storage for one exact polynomial. Use a separate plan per stream.
/// Callers can drop the original graph or clear its cache after compilation.
#[derive(Default)]
pub struct EvaluationPlan {
    slots: Vec<Register>,
    inputs: Vec<(String, usize)>,
    queue: BinaryHeap<Reverse<usize>>,
    ready: bool,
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
                Op::Fold(matches!(root.as_ref(), Node::Add(_)), args)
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
            Op::Fold(_, args) => args.as_slice(),
            Op::Power(i, _) => std::slice::from_ref(i),
            _ => &[],
        };
        for &i in deps {
            self.slots[i].users.push(id);
        }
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

    /// Same binding rules as Graph::evaluate. Failed runs invalidate the
    /// working state. Large intermediate values are released after use.
    pub fn evaluate(&mut self, bindings: &[(&str, &Rat)]) -> Option<Rat> {
        self.evaluated = 0;
        if cancel::check()
            || bindings
                .iter()
                .enumerate()
                .any(|(i, (s, _))| bindings[..i].iter().any(|(t, _)| s == t))
        {
            return None;
        }
        let result = self.update(bindings);
        if result.is_none() || self.limbs > 8192 {
            self.ready = false;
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

    fn write(&mut self, i: usize, value: Rat) {
        let slot = &mut self.slots[i];
        if self.ready && slot.value == value {
            return;
        }
        self.limbs = self.limbs - size(&slot.value) + size(&value);
        slot.value = value;
        if self.ready {
            let (prefix, later) = self.slots.split_at_mut(i + 1);
            for &j in &prefix[i].users {
                let consumer = &mut later[j - i - 1];
                if !consumer.pending {
                    consumer.pending = true;
                    self.queue.push(Reverse(j));
                }
            }
        }
    }

    fn execute(&mut self, i: usize) -> Option<()> {
        if cancel::check() {
            return None;
        }
        let get = |j: usize| &self.slots[j].value;
        let value = match &self.slots[i].op {
            Op::Input | Op::Literal => return Some(()),
            Op::Power(j, k) => get(*j).pow_i64(*k)?,
            Op::Fold(sum, args) => {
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
        self.evaluated += 1;
        self.write(i, value);
        Some(())
    }

    fn update(&mut self, bindings: &[(&str, &Rat)]) -> Option<Rat> {
        for k in 0..self.inputs.len() {
            let (name, i) = &self.inputs[k];
            let &(_, v) = bindings.iter().find(|(s, _)| *s == name)?;
            if !self.ready || &self.slots[*i].value != v {
                self.write(*i, v.clone());
            }
        }
        if self.ready {
            while let Some(Reverse(i)) = self.queue.pop() {
                self.slots[i].pending = false;
                self.execute(i)?;
            }
        } else {
            for i in 0..self.slots.len() {
                self.execute(i)?;
            }
            self.ready = true;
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
