//! Bounded reuse of pure symbolic transformations. Keys describe evaluated
//! values, never script text, mutable bindings, display strings or addresses.
mod dag;
mod execution;
mod plan;
use crate::{Expr, Rat, cancel, dependencies, diff_node, expand_inner_node, substitute_node};
use dag::{Pool, Root};
pub use execution::Graph;
pub use plan::{AdaptiveGrid, EvaluationPlan, GridMode, LiftedGrid};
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
    replacement: Option<Root>,
    input: Root,
    output: Root,
    continuation: execution::Continuation,
}

impl Entry {
    fn matches(&self, op: Operation<'_>, e: &Expr) -> bool {
        self.kind == op.kind
            && self.variable == op.variable
            && match (&self.replacement, op.replacement) {
                (None, None) => true,
                (Some(r), Some(v)) => r.matches(v),
                _ => false,
            }
            && self.input.matches(e)
    }
}

/// A per-interpreter cache. Each slot checks complete structural equality
/// before use. Collisions can only evict an answer, never change one.
#[derive(Default)]
pub struct SymbolicCache {
    slots: Vec<Option<Box<Entry>>>,
    pool: Pool,
    // A direct-mapped history filters one-off requests without owning trees.
    recent: Vec<u64>,
    #[cfg(test)]
    hits: usize,
}

fn payload(e: &Expr) -> usize {
    fn limbs(r: &Rat) -> usize {
        r.numerator().magnitude().limb_count() + r.denominator().limb_count()
    }
    match e {
        Expr::Num(r) => limbs(r) / 4,
        Expr::Complex(a, b) => (limbs(a) + limbs(b)) / 4,
        Expr::Sym(s) | Expr::Real(s) | Expr::Fun(s, _) => s.len() / 32,
        _ => 0,
    }
}

// Charge actual payloads as well as nodes. Substitution visits ALL function
// arguments (including formal derivative variables), unlike free_symbols.
fn inspect(e: &Expr, depth: usize, budget: &mut usize, var: &str, found: &mut bool) -> bool {
    if depth > 32 || *budget == 0 {
        return false;
    }
    *budget -= 1;
    if let Expr::Sym(s) = e {
        *found |= s == var;
    }
    let extra = payload(e);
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

fn prepare<'a>(e: &Expr, op: Operation<'a>) -> Option<(Operation<'a>, usize, u64)> {
    let mut budget = BUDGET.saturating_sub(op.variable.len() / 32);
    let mut found = false;
    if matches!(
        e,
        Expr::Num(_) | Expr::Real(_) | Expr::Complex(_, _) | Expr::Sym(_)
    ) || !inspect(e, 0, &mut budget, op.variable, &mut found)
    {
        return None;
    }
    let mut key = op;
    if op.kind == Kind::Subs && !found {
        key.variable = "";
        key.replacement = None;
    }
    if let Some(r) = key.replacement {
        if !inspect(r, 0, &mut budget, "", &mut false) {
            return None;
        }
    }
    let mut hash = DefaultHasher::new();
    (key, e).hash(&mut hash);
    let fingerprint = hash.finish();
    Some((key, budget, fingerprint))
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
        self.walk(e, op, false)
    }

    fn walk(&mut self, e: &Expr, op: Operation<'_>, nested: bool) -> Expr {
        if cancel::check() {
            return e.clone();
        }
        let Some((key, budget, fingerprint)) = prepare(e, op) else {
            return uncached(e, op);
        };
        let index = fingerprint as usize % SLOTS;
        if let Some(Some(entry)) = self.slots.get(index) {
            if entry.matches(key, e) {
                #[cfg(test)]
                {
                    self.hits += 1;
                }
                return entry.output.materialize();
            }
        }
        // Admit a recurring key on its second observation. Expensive nested
        // powers and replacement-independent branches may pay off during
        // this very walk. Give them an empty slot without evicting a resident.
        let priority = (nested && matches!(e, Expr::Pow(_, _)) && op.kind != Kind::Subs)
            || (op.kind == Kind::Subs && key.replacement.is_none());
        if self.recent.is_empty() {
            self.recent.resize(2 * SLOTS, 0);
        }
        let history = &mut self.recent[fingerprint as usize % (2 * SLOTS)];
        let repeated = *history == fingerprint && fingerprint != 0;
        *history = fingerprint;
        let admit = repeated || (priority && self.slots.get(index).is_none_or(Option::is_none));
        // Short, novel transforms have little reusable interior work.
        if !admit && BUDGET - budget <= 8 && matches!(op.kind, Kind::Diff | Kind::Subs) {
            return uncached(e, op);
        }
        let mut recurse = |child: &Expr| self.walk(child, op, true);
        let result = match op.kind {
            Kind::Diff => diff_node(e, op.variable, &mut recurse),
            Kind::Subs => substitute_node(e, op.variable, op.replacement.unwrap(), &mut recurse),
            Kind::Expand => self.walk(
                &crate::strip_div(e),
                Operation {
                    kind: Kind::ExpandInner,
                    ..op
                },
                true,
            ),
            Kind::ExpandInner => expand_inner_node(e, &mut recurse),
        };
        // Cap the expanded walk even when the graph is tiny. Larger
        // results qualify only if structural sharing fits the old budget.
        let mut remaining = 8 * BUDGET;
        if admit
            && !cancel::observed()
            && !cancel::check()
            && inspect(&result, 0, &mut remaining, "", &mut false)
        {
            let output = self.pool.intern(&result);
            if 8 * BUDGET - remaining > budget && output.cost(&mut Default::default()) > budget {
                return result;
            }
            let entry = Entry {
                kind: key.kind,
                variable: key.variable.to_owned(),
                replacement: key.replacement.map(|r| self.pool.intern(r)),
                input: self.pool.intern(e),
                output,
                continuation: Default::default(),
            };
            if !cancel::check() {
                if self.slots.is_empty() {
                    self.slots.resize_with(SLOTS, || None);
                }
                self.slots[index] = Some(Box::new(entry));
            }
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
        // The second observation promotes the whole sum. Until then
        // all three copies use the previously retained power.
        let before = cache.hits;
        assert_eq!(cache.diff(&sum, "x"), diff(&sum, "x"));
        assert_eq!(cache.hits, before + 3);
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
    fn scans_do_not_displace_a_recurring_derivative() {
        let mut cache = SymbolicCache::default();
        let x = Expr::sym("x");
        let target = Expr::pow(x.clone(), Expr::num(3));
        cache.diff(&target, "x");
        assert!(cache.slots.is_empty());
        cache.diff(&target, "x");
        assert_eq!(cache.slots.iter().flatten().count(), 1);
        for k in 4..(4 + SLOTS * 4) {
            let e = Expr::pow(x.clone(), Expr::num(k as i64));
            assert_eq!(cache.diff(&e, "x"), diff(&e, "x"));
        }
        assert_eq!(cache.slots.iter().flatten().count(), 1);
        assert_eq!(cache.diff(&target, "x"), diff(&target, "x"));
        assert_eq!(cache.hits, 1);
    }

    #[test]
    fn shared_expansion_fits_without_retaining_three_copies() {
        let mut cache = SymbolicCache::default();
        let base = Expr::Add(vec![Expr::sym("x"), Expr::sym("y"), Expr::sym("z")]);
        let f = Expr::pow(base, Expr::num(4));
        let g = Expr::Add(
            ["sin", "cos", "exp"]
                .iter()
                .map(|n| Expr::Fun(n.to_string(), vec![f.clone()]))
                .collect(),
        );
        let expected = expand(&g);
        assert!(expected.node_count() > BUDGET);
        for _ in 0..2 {
            assert_eq!(cache.expand(&g), expected);
        }
        let hits = cache.hits;
        assert_eq!(cache.expand(&g), expected);
        assert_eq!(cache.hits, hits + 1);
        let entry = cache
            .slots
            .iter()
            .flatten()
            .find(|e| e.kind == Kind::Expand && e.input.matches(&g))
            .unwrap();
        let mut seen = std::collections::HashSet::new();
        let cost = entry.output.cost(&mut seen);
        assert!(cost <= BUDGET);
        eprintln!(
            "expanded nodes={} unique nodes={} weighted units={cost}",
            expected.node_count(),
            seen.len()
        );
        let weak = std::sync::Arc::downgrade(&entry.output);
        cache.clear();
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn cache_round_trips_every_shape_without_rewriting() {
        let x = Expr::sym("x");
        let y = Expr::sym("y");
        let e = Expr::Fun(
            "f".into(),
            vec![
                Expr::Div(Box::new(x.clone()), Box::new(y.clone())),
                Expr::Rel(crate::RelOp::Ne, Box::new(y.clone()), Box::new(x.clone())),
                Expr::Mul(vec![
                    Expr::real("1.250"),
                    Expr::Complex(Rat::zero(), Rat::one()),
                ]),
                Expr::Add(vec![x.clone(), y.clone()]),
                Expr::Pow(Box::new(x), Box::new(y)),
            ],
        );
        let mut pool = Pool::default();
        let root = pool.intern(&e);
        assert!(root.matches(&e));
        assert_eq!(root.materialize(), e);
        assert!(std::sync::Arc::ptr_eq(&root, &pool.intern(&e)));
        assert!(!root.matches(&Expr::Fun("other".into(), vec![])));
    }

    #[test]
    fn collisions_and_evictions_preserve_structural_values() {
        let mut cache = SymbolicCache::default();
        let x = Expr::sym("x");
        for i in (1..=2 * SLOTS).chain(1..=SLOTS) {
            let expr = Expr::Mul(vec![Expr::num(i as i64), x.clone()]);
            for var in ["x", "x", "y", "y"] {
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
