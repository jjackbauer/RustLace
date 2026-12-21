//! Bounded reuse of pure symbolic transformations. Keys describe evaluated
//! values, never script text, mutable bindings, display strings or addresses.
use crate::{Expr, Rat, cancel, dependencies, diff_node, expand_inner_node, substitute_node};
use std::hash::{DefaultHasher, Hash, Hasher};

const SLOTS: usize = 128;
const BUDGET: usize = 256;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Kind {
    Diff,
    Subs,
    Expand,
    ExpandInner,
}

#[derive(Clone, Copy, Hash)]
struct Operation<'a> {
    kind: Kind,
    variable: &'a str,
    replacement: Option<&'a Expr>,
}

struct Entry {
    kind: Kind,
    variable: String,
    replacement: Option<Expr>,
    input: Expr,
    output: Expr,
}

impl Entry {
    fn matches(&self, op: Operation<'_>, e: &Expr) -> bool {
        self.kind == op.kind
            && self.variable == op.variable
            && self.replacement.as_ref() == op.replacement
            && self.input == *e
    }
}

/// A per-interpreter cache. Each slot checks complete structural equality
/// before use. Collisions can only evict an answer, never change one.
#[derive(Default)]
pub struct SymbolicCache {
    slots: Vec<Option<Box<Entry>>>,
    #[cfg(test)]
    hits: usize,
}

// Charge actual payloads as well as nodes. Substitution visits ALL function
// arguments (including formal derivative variables), unlike free_symbols.
fn inspect(e: &Expr, depth: usize, budget: &mut usize, var: &str, found: &mut bool) -> bool {
    fn limbs(r: &Rat) -> usize {
        r.numerator().magnitude().limb_count() + r.denominator().limb_count()
    }
    if depth > 32 || *budget == 0 {
        return false;
    }
    *budget -= 1;
    let extra = match e {
        Expr::Num(r) => limbs(r) / 4,
        Expr::Complex(a, b) => (limbs(a) + limbs(b)) / 4,
        Expr::Sym(s) => {
            *found |= s == var;
            s.len() / 32
        }
        Expr::Real(s) | Expr::Fun(s, _) => s.len() / 32,
        _ => 0,
    };
    if extra > *budget {
        return false;
    }
    *budget -= extra;
    let mut child = |v: &Expr| inspect(v, depth + 1, budget, var, found);
    match e {
        Expr::Add(v) | Expr::Mul(v) | Expr::Fun(_, v) => v.iter().all(child),
        Expr::Div(a, b) | Expr::Pow(a, b) | Expr::Rel(_, a, b) => child(a) && child(b),
        _ => true,
    }
}

impl SymbolicCache {
    /// Discard retained inputs and outputs.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Differentiate with reuse of identical subtrees.
    pub fn diff(&mut self, e: &Expr, var: &str) -> Expr {
        self.apply(
            e,
            Operation {
                kind: Kind::Diff,
                variable: var,
                replacement: None,
            },
        )
    }

    /// Differentiate in column order, preserving polynomial zero pruning.
    pub fn gradient(&mut self, e: &Expr, names: &[&str]) -> Vec<Expr> {
        dependencies::gradient_with(e, names, |v, name| self.diff(v, name))
    }

    /// Substitute while reusing branches independent of the replacement.
    pub fn substitute(&mut self, e: &Expr, var: &str, replacement: &Expr) -> Expr {
        self.apply(
            e,
            Operation {
                kind: Kind::Subs,
                variable: var,
                replacement: Some(replacement),
            },
        )
    }

    /// Expand, keeping raw and quotient-normalized inputs in separate slots.
    pub fn expand(&mut self, e: &Expr) -> Expr {
        self.apply(
            e,
            Operation {
                kind: Kind::Expand,
                variable: "",
                replacement: None,
            },
        )
    }

    fn apply(&mut self, e: &Expr, op: Operation<'_>) -> Expr {
        if cancel::check() {
            return e.clone();
        }
        let mut budget = BUDGET.saturating_sub(op.variable.len() / 32);
        let mut found = false;
        if matches!(
            e,
            Expr::Num(_) | Expr::Real(_) | Expr::Complex(_, _) | Expr::Sym(_)
        ) || !inspect(e, 0, &mut budget, op.variable, &mut found)
        {
            return uncached(e, op);
        }
        let mut key = op;
        if op.kind == Kind::Subs && !found {
            key.variable = "";
            key.replacement = None;
        }
        if let Some(r) = key.replacement {
            if !inspect(r, 0, &mut budget, "", &mut false) {
                return uncached(e, op);
            }
        }
        let mut hash = DefaultHasher::new();
        (key, e).hash(&mut hash);
        let index = hash.finish() as usize % SLOTS;
        if let Some(Some(entry)) = self.slots.get(index) {
            if entry.matches(key, e) {
                #[cfg(test)]
                {
                    self.hits += 1;
                }
                return entry.output.clone();
            }
        }
        let mut recurse = |child: &Expr| self.apply(child, op);
        let result = match op.kind {
            Kind::Diff => diff_node(e, op.variable, &mut recurse),
            Kind::Subs => substitute_node(e, op.variable, op.replacement.unwrap(), &mut recurse),
            Kind::Expand => self.apply(
                &crate::strip_div(e),
                Operation {
                    kind: Kind::ExpandInner,
                    ..op
                },
            ),
            Kind::ExpandInner => expand_inner_node(e, &mut recurse),
        };
        if !cancel::observed()
            && !cancel::check()
            && inspect(&result, 0, &mut budget, "", &mut false)
        {
            if self.slots.is_empty() {
                self.slots.resize_with(SLOTS, || None);
            }
            self.slots[index] = Some(Box::new(Entry {
                kind: key.kind,
                variable: key.variable.to_owned(),
                replacement: key.replacement.cloned(),
                input: e.clone(),
                output: result.clone(),
            }));
        }
        result
    }
}

fn uncached(e: &Expr, op: Operation<'_>) -> Expr {
    match op.kind {
        Kind::Diff => crate::diff(e, op.variable),
        Kind::Subs => crate::substitute(e, op.variable, op.replacement.unwrap()),
        Kind::Expand => crate::expand(e),
        Kind::ExpandInner => crate::expand_inner(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diff, expand, substitute};

    #[test]
    fn reuses_subtrees_during_one_walk_and_across_calls() {
        let mut cache = SymbolicCache::default();
        let f = Expr::pow(Expr::add(Expr::sym("x"), Expr::sym("y")), Expr::num(3));
        let sum = Expr::Add(vec![f.clone(), f.clone(), f]);
        assert_eq!(cache.diff(&sum, "x"), diff(&sum, "x"));
        assert!(cache.hits >= 2);
        let hits = cache.hits;
        assert_eq!(cache.diff(&sum, "x"), diff(&sum, "x"));
        assert_eq!(cache.hits, hits + 1);
        cache.clear();
        assert!(cache.slots.is_empty());
        // A sum of identical terms is combined by strip_div before expansion.
        // Keep the repeated subtree in separate function arguments instead.
        let args = Expr::Fun("pair".into(), vec![sum.clone(), sum]);
        assert_eq!(cache.expand(&args), expand(&args));
        assert!(cache.hits > 0);
    }

    #[test]
    fn only_omit_replacement_for_structurally_independent_nodes() {
        let mut cache = SymbolicCache::default();
        let y = Expr::pow(Expr::sym("y"), Expr::num(2));
        for n in 2..5 {
            assert_eq!(cache.substitute(&y, "x", &Expr::num(n)), y);
        }
        assert_eq!(cache.hits, 2);
        let derivative = Expr::derivative(y, vec!["x".into()]);
        for n in 2..5 {
            let r = Expr::num(n);
            assert_eq!(
                cache.substitute(&derivative, "x", &r),
                substitute(&derivative, "x", &r)
            );
        }
    }

    #[test]
    fn collisions_and_evictions_preserve_structural_values() {
        let mut cache = SymbolicCache::default();
        let x = Expr::sym("x");
        for i in (1..=2 * SLOTS).chain(1..=SLOTS) {
            let expr = Expr::Mul(vec![Expr::num(i as i64), x.clone()]);
            for var in ["x", "y"] {
                assert_eq!(cache.diff(&expr, var), diff(&expr, var));
                assert_eq!(
                    cache.substitute(&expr, var, &Expr::num(2)),
                    substitute(&expr, var, &Expr::num(2))
                );
            }
        }
        assert_eq!(cache.slots.len(), SLOTS);
    }

    #[test]
    fn oversized_inputs_and_cancelled_answers_are_not_retained() {
        let mut cache = SymbolicCache::default();
        let big = Expr::Fun("q".repeat(9000), vec![Expr::sym("x")]);
        assert_eq!(cache.diff(&big, "x"), diff(&big, "x"));
        assert!(cache.slots.is_empty());
        let e = Expr::pow(Expr::sym("x"), Expr::num(3));
        {
            let _guard = cancel::arm(Some(std::time::Instant::now()));
            assert_eq!(cache.diff(&e, "x"), e);
            assert!(cache.slots.is_empty());
        }
        assert_eq!(cache.diff(&e, "x"), diff(&e, "x"));
        let _guard = cancel::arm(Some(std::time::Instant::now()));
        assert_eq!(cache.diff(&e, "x"), e);
        assert_eq!(cache.hits, 0);
    }

    #[test]
    fn formal_and_quotient_nodes_follow_the_same_rules() {
        let mut cache = SymbolicCache::default();
        let x = Expr::sym("x");
        for e in [
            Expr::Div(Box::new(x.clone()), Box::new(Expr::sym("y"))),
            Expr::Fun("abs".into(), vec![x.clone()]),
            Expr::Fun("floor".into(), vec![x.clone()]),
            Expr::Add(vec![Expr::real("0.5"), x.clone()]),
        ] {
            for _ in 0..2 {
                assert_eq!(cache.expand(&e), expand(&e));
                assert_eq!(
                    cache.gradient(&e, &["x", "z", "x"]),
                    dependencies::gradient(&e, &["x", "z", "x"])
                );
                assert_eq!(cache.substitute(&e, "x", &x), substitute(&e, "x", &x));
            }
        }
    }
}
