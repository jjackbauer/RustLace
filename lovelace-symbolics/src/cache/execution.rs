//! Execute a consumer on a retained result. The graph itself stays immutable.
use super::dag::{Node, Root};
use super::{BUDGET, Kind, Operation, SLOTS, SymbolicCache, inspect, prepare};
use crate::Rat;
use crate::{Expr, cancel, diff_chain, diff_power, diff_product, fold_exact_function};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// An immutable symbolic result. Cloning the handle shares all its nodes.
/// A handle remains valid across cache eviction and explicit cache clears.
#[derive(Clone)]
pub struct Graph {
    root: Root,
    slot: usize,
}

impl Graph {
    /// Compile an exact polynomial for repeated evaluation with changing bindings.
    pub fn compile(&self) -> Option<super::EvaluationPlan> {
        super::EvaluationPlan::build(&self.root)
    }

    /// Convert at an API boundary that requires an owned expression.
    pub fn expression(&self) -> Expr {
        self.root.materialize()
    }
    /// Evaluate a fully bound exact polynomial over rationals. Returns None
    /// for missing or duplicate bindings, unsupported expressions, cancelled
    /// work, or powers outside the rational kernel's limits.
    pub fn evaluate(&self, bindings: &[(&str, &Rat)]) -> Option<Rat> {
        let mut vars = HashMap::new();
        for &(name, value) in bindings {
            if vars.insert(name, value).is_some() {
                return None;
            }
        }
        self.numeric(&|name| vars.get(name).copied())
    }

    fn numeric<'a>(&self, get: &impl Fn(&str) -> Option<&'a Rat>) -> Option<Rat> {
        fn eval<'a>(
            root: &Root,
            get: &impl Fn(&str) -> Option<&'a Rat>,
            memo: &mut HashMap<*const Node, Rat>,
        ) -> Option<Rat> {
            if cancel::check() {
                return None;
            }
            let id = Arc::as_ptr(root);
            if let Node::Leaf(e) = root.as_ref() {
                return match e.as_ref() {
                    Expr::Num(v) => Some(v.clone()),
                    Expr::Sym(s) => get(s).cloned(),
                    _ => None,
                };
            }
            if let Some(result) = memo.get(&id) {
                return Some(result.clone());
            }
            let value = match root.as_ref() {
                Node::Add(args) | Node::Mul(args) => {
                    let sum = matches!(root.as_ref(), Node::Add(_));
                    let mut terms = args.iter().map(|v| eval(v, get, memo));
                    let mut acc = match terms.next() {
                        Some(v) => v?,
                        None if sum => Rat::zero(),
                        None => Rat::one(),
                    };
                    for v in terms {
                        acc = if sum { acc.add(&v?) } else { acc.mul(&v?) };
                    }
                    acc
                }
                Node::Pow(base, exp) => {
                    let Node::Leaf(n) = exp.as_ref() else {
                        return None;
                    };
                    let Expr::Num(n) = n.as_ref() else {
                        return None;
                    };
                    let k = n.to_i64()?;
                    if k < 0 {
                        return None;
                    }
                    eval(base, get, memo)?.pow_i64(k)?
                }
                _ => return None,
            };
            if Arc::strong_count(root) > 1 {
                memo.insert(id, value.clone());
            }
            Some(value)
        }
        eval(&self.root, get, &mut HashMap::new())
    }
}

// Keep at most one recurring consumer per admitted producer. Holding the
// producer slot alone is insufficient: it may have been replaced or cleared.
#[derive(Default)]
pub(super) struct Continuation {
    recent: Option<u64>,
    plan: Option<Box<super::EvaluationPlan>>,
    attempted: bool,
    answer: Option<(String, Option<Root>, Root)>,
}

impl SymbolicCache {
    fn graph(&self, input: &Expr, op: Operation<'_>) -> Option<Graph> {
        if self.slots.is_empty() || cancel::check() {
            return None;
        }
        let (key, _, hash) = prepare(input, op)?;
        let slot = hash as usize % SLOTS;
        let entry = self.slots[slot].as_ref()?;
        entry.matches(key, input).then(|| Graph {
            root: entry.output.clone(),
            slot,
        })
    }

    /// Borrow an admitted expansion through a shared handle.
    pub fn expanded_graph(&self, input: &Expr) -> Option<Graph> {
        self.graph(
            input,
            Operation {
                kind: Kind::Expand,
                variable: "",
                replacement: None,
            },
        )
    }
    /// Look up a previously admitted derivative.
    pub fn derivative_graph(&self, input: &Expr, var: &str) -> Option<Graph> {
        self.graph(
            input,
            Operation {
                kind: Kind::Diff,
                variable: var,
                replacement: None,
            },
        )
    }
    /// Look up a previously admitted substitution.
    pub fn substituted_graph(&self, input: &Expr, var: &str, r: &Expr) -> Option<Graph> {
        self.graph(
            input,
            Operation {
                kind: Kind::Subs,
                variable: var,
                replacement: Some(r),
            },
        )
    }
    /// Differentiate an immutable result, visiting shared branches once.
    pub fn diff_graph(&mut self, g: &Graph, var: &str) -> Expr {
        self.execute(g, var, None)
    }
    /// Substitute directly on a graph. Fully numeric polynomial branches
    /// evaluate with the exact rational kernel.
    pub fn substitute_graph(&mut self, g: &Graph, var: &str, r: &Expr) -> Expr {
        self.execute(g, var, Some(r))
    }

    fn execute(&mut self, graph: &Graph, var: &str, r: Option<&Expr>) -> Expr {
        if cancel::check() {
            return graph.expression();
        }
        let mut remaining = BUDGET.saturating_sub(var.len() / 32);
        let eligible =
            remaining > 0 && r.is_none_or(|v| inspect(v, 0, &mut remaining, "", &mut false));
        let owner = self
            .slots
            .get_mut(graph.slot)
            .and_then(Option::as_mut)
            .filter(|e| eligible && Arc::ptr_eq(&e.output, &graph.root));
        let mut promote = None;
        let mut planned = None;
        if let Some(entry) = owner {
            let next = &mut entry.continuation;
            if let Some((name, replacement, answer)) = &next.answer {
                if name == var
                    && match (replacement, r) {
                        (None, None) => true,
                        (Some(a), Some(b)) => a.matches(b),
                        _ => false,
                    }
                {
                    return answer.materialize();
                }
            }
            if let Some(Expr::Num(value)) = r {
                if next.recent.is_some() && !next.attempted {
                    next.plan = graph.compile().map(Box::new);
                    next.attempted = !cancel::observed();
                }
                if let Some(plan) = &mut next.plan {
                    planned = Some(plan.evaluate(&[(var, value)]));
                }
            }
            let mut hash = DefaultHasher::new();
            (var, r).hash(&mut hash);
            let tag = hash.finish();
            if next.recent.replace(tag) == Some(tag) {
                promote = Some(next);
            }
        }
        let numeric = match r {
            Some(Expr::Num(value)) => {
                planned.unwrap_or_else(|| graph.numeric(&|name| (name == var).then_some(value)))
            }
            _ => None,
        };
        let result = numeric.map(Expr::Num).unwrap_or_else(|| {
            Walk {
                var,
                replacement: r,
                memo: HashMap::new(),
            }
            .visit(&graph.root)
        });
        if cancel::observed() {
            return graph.expression();
        }
        if let Some(next) = promote {
            let mut limit = 8 * BUDGET;
            if !cancel::observed()
                && !cancel::check()
                && inspect(&result, 0, &mut limit, "", &mut false)
            {
                let root = self.pool.intern(&result);
                if root.cost(&mut Default::default()) <= remaining && !cancel::check() {
                    next.answer = Some((var.to_owned(), r.map(|v| self.pool.intern(v)), root));
                }
            }
        }
        result
    }
}

struct Walk<'a> {
    var: &'a str,
    replacement: Option<&'a Expr>,
    // Pointers are used only for identity. The immutable root owns all
    // descendants throughout this walk, so none can be recycled.
    memo: HashMap<*const Node, Expr>,
}

impl Walk<'_> {
    fn visit(&mut self, root: &Root) -> Expr {
        if cancel::check() {
            return Expr::num(0);
        }
        let shared = Arc::strong_count(root) > 1 && !matches!(**root, Node::Leaf(_));
        let id = Arc::as_ptr(root);
        if shared {
            if let Some(value) = self.memo.get(&id) {
                return value.clone();
            }
        }
        let value = match self.replacement {
            Some(r) => self.substitute(root, r),
            None => self.derive(root),
        };
        if shared {
            self.memo.insert(id, value.clone());
        }
        value
    }

    fn substitute(&mut self, node: &Node, r: &Expr) -> Expr {
        match node {
            Node::Leaf(e) if matches!(e.as_ref(),Expr::Sym(s) if s==self.var) => r.clone(),
            Node::Leaf(e) => (**e).clone(),
            Node::Add(args) | Node::Mul(args) => {
                let sum = matches!(node, Node::Add(_));
                let mut acc = Expr::num(if sum { 0 } else { 1 });
                for a in args {
                    let v = self.visit(a);
                    acc = match (acc, v) {
                        (Expr::Num(a), Expr::Num(b)) => {
                            Expr::Num(if sum { a.add(&b) } else { a.mul(&b) })
                        }
                        (a, b) if sum => Expr::add(a, b),
                        (a, b) => Expr::mul(a, b),
                    };
                }
                acc
            }
            Node::Pow(a, b) => Expr::pow(self.visit(a), self.visit(b)),
            Node::Fun(name, args) => {
                let values: Vec<_> = args.iter().map(|a| self.visit(a)).collect();
                fold_exact_function(name, &values)
                    .unwrap_or_else(|| Expr::Fun(name.clone(), values))
            }
            Node::Div(a, b) => Expr::Div(Box::new(self.visit(a)), Box::new(self.visit(b))),
            Node::Rel(op, a, b) => Expr::Rel(*op, Box::new(self.visit(a)), Box::new(self.visit(b))),
        }
    }

    fn derive(&mut self, node: &Node) -> Expr {
        match node {
            Node::Leaf(e) => crate::diff(e, self.var),
            Node::Add(args) => args
                .iter()
                .fold(Expr::num(0), |sum, a| Expr::add(sum, self.visit(a))),
            Node::Mul(args) => diff_product(args, |a| a.materialize(), &mut |a| self.visit(a)),
            Node::Pow(a, b) => match b.as_ref() {
                Node::Leaf(exp) => diff_power(exp, || a.materialize(), || self.visit(a)),
                _ => Expr::num(0),
            },
            Node::Rel(..) => Expr::num(0),
            Node::Div(a, b) => {
                let da = self.visit(a);
                let db = self.visit(b);
                let numerator = Expr::sub(
                    Expr::mul(da, b.materialize()),
                    Expr::mul(a.materialize(), db),
                );
                Expr::div(numerator, Expr::pow(b.materialize(), Expr::num(2)))
            }
            Node::Fun(name, args)
                if args.len() == 1
                    && matches!(
                        name.as_str(),
                        "sin" | "cos" | "exp" | "sqrt" | "log" | "tan"
                    ) =>
            {
                let du = self.visit(&args[0]);
                diff_chain(name, &args[0].materialize(), du)
            }
            // Domain guards and formal derivatives need the original syntax.
            Node::Fun(..) => crate::diff(&node.materialize(), self.var),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RelOp, diff, expand, substitute};
    use std::time::Instant;

    #[test]
    fn graph_and_tree_agree_on_arithmetic_guards_and_formal_nodes() {
        let mut c = SymbolicCache::default();
        let x = Expr::sym("x");
        let y = Expr::sym("y");
        let p = Expr::pow(Expr::add(x.clone(), y.clone()), Expr::num(3));
        let mut inputs = vec![
            x.clone(),
            Expr::num(7),
            Expr::real("1.25"),
            p.clone(),
            Expr::Mul(vec![p.clone(), p.clone(), x.clone()]),
            Expr::Div(Box::new(p.clone()), Box::new(x.clone())),
            Expr::Rel(RelOp::Eq, Box::new(x.clone()), Box::new(y.clone())),
            Expr::derivative(y.clone(), vec!["x".into()]),
            Expr::Pow(Box::new(x.clone()), Box::new(y.clone())),
            Expr::piecewise(
                vec![(
                    Expr::relation(RelOp::Ne, x.clone(), Expr::num(0)),
                    p.clone(),
                )],
                y.clone(),
            ),
        ];
        for name in [
            "exp", "sin", "cos", "tan", "log", "sqrt", "abs", "floor", "unknown",
        ] {
            inputs.push(Expr::Fun(name.into(), vec![p.clone()]));
        }
        for e in inputs {
            let g = Graph {
                root: c.pool.intern(&e),
                slot: 0,
            };
            for var in ["x", "y", "z"] {
                assert_eq!(c.diff_graph(&g, var), diff(&e, var), "{e:?}");
                for r in [Expr::num(0), Expr::num(-2), Expr::num(3), p.clone()] {
                    assert_eq!(
                        c.substitute_graph(&g, var, &r),
                        substitute(&e, var, &r),
                        "{e:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn shared_branch_is_evaluated_once_and_reused() {
        let mut c = SymbolicCache::default();
        let f = Expr::pow(Expr::sym("x"), Expr::num(4));
        let e = Expr::Fun("pair".into(), vec![f.clone(), f]);
        let root = c.pool.intern(&e);
        let r = Expr::num(3);
        let mut walk = Walk {
            var: "x",
            replacement: Some(&r),
            memo: HashMap::new(),
        };
        assert_eq!(walk.visit(&root), substitute(&e, "x", &r));
        assert_eq!(walk.memo.len(), 1);
        assert_eq!(walk.memo.values().next(), Some(&Expr::num(81)));
    }

    #[test]
    fn retained_handles_are_safe_after_clear_and_rebinding() {
        let mut c = SymbolicCache::default();
        let f = Expr::pow(Expr::add(Expr::sym("x"), Expr::num(1)), Expr::num(4));
        for _ in 0..3 {
            c.expand(&f);
        }
        let graph = c.expanded_graph(&f).unwrap();
        let tree = expand(&f);
        for k in [2, 2, 2, 3, 2] {
            let v = Expr::num(k);
            assert_eq!(
                c.substitute_graph(&graph, "x", &v),
                substitute(&tree, "x", &v)
            );
        }
        assert!(
            c.slots[graph.slot]
                .as_ref()
                .unwrap()
                .continuation
                .answer
                .is_some()
        );
        assert_eq!(c.diff_graph(&graph, "x"), diff(&tree, "x"));
        c.clear();
        assert!(c.expanded_graph(&f).is_none());
        assert_eq!(c.diff_graph(&graph, "x"), diff(&tree, "x"));
        assert_eq!(graph.expression(), tree);
    }

    #[test]
    fn exact_evaluation_uses_current_bindings() {
        let mut c = SymbolicCache::default();
        let e = Expr::pow(Expr::add(Expr::sym("x"), Expr::sym("y")), Expr::num(3));
        for _ in 0..3 {
            c.expand(&e);
        }
        let g = c.expanded_graph(&e).unwrap();
        let mut plan = g.compile().unwrap();
        c.clear();
        for i in -8..=8 {
            for j in -8..=8 {
                let a = Rat::from_i64(i).div(&Rat::from_i64(3)).unwrap();
                let b = Rat::from_i64(j);
                let args = [("extra", &a), ("y", &b), ("x", &a)];
                assert_eq!(plan.evaluate(&args), g.evaluate(&args));
            }
        }
        let half = Rat::one().div(&Rat::from_i64(2)).unwrap();
        assert_eq!(g.evaluate(&[("x", &half), ("y", &half)]), Some(Rat::one()));
        assert_eq!(
            g.evaluate(&[("y", &Rat::from_i64(-2)), ("x", &Rat::one())]),
            Some(Rat::from_i64(-1))
        );
        assert_eq!(g.evaluate(&[("x", &half)]), None);
        assert_eq!(
            g.evaluate(&[("x", &half), ("y", &half), ("x", &half)]),
            None
        );
    }

    #[test]
    fn cancellation_does_not_publish_a_partial_result() {
        let mut c = SymbolicCache::default();
        let e = Expr::pow(Expr::sym("x"), Expr::num(3));
        for _ in 0..3 {
            c.diff(&e, "x");
        }
        let graph = c.derivative_graph(&e, "x").unwrap();
        {
            let _guard = cancel::arm(Some(Instant::now()));
            assert!(c.derivative_graph(&e, "x").is_none());
            c.diff_graph(&graph, "x");
            assert!(cancel::observed());
        }
        assert!(
            c.slots[graph.slot]
                .as_ref()
                .unwrap()
                .continuation
                .answer
                .is_none()
        );
        assert_eq!(c.diff_graph(&graph, "x"), diff(&diff(&e, "x"), "x"));
    }
}
