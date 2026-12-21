//! Immutable cache storage. Only admitted expressions are interned.
//! Weak links keep the index from pinning the children of evicted roots.
use super::payload;
use crate::{Expr, RelOp};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Weak};

pub(super) type Root = Arc<Node>;
type Children = Box<[Root]>;

pub(super) enum Node {
    Leaf(Box<Expr>),
    Add(Children),
    Mul(Children),
    Fun(String, Children),
    Pow(Root, Root),
    Div(Root, Root),
    Rel(RelOp, Root, Root),
}

impl Node {
    pub(super) fn matches(&self, e: &Expr) -> bool {
        fn same(nodes: &[Root], args: &[Expr]) -> bool {
            nodes.len() == args.len() && nodes.iter().zip(args).all(|(n, a)| n.matches(a))
        }
        match (self, e) {
            (Self::Leaf(v), e) => v.as_ref() == e,
            (Self::Add(ns), Expr::Add(es)) | (Self::Mul(ns), Expr::Mul(es)) => same(ns, es),
            (Self::Fun(f, ns), Expr::Fun(g, es)) => f == g && same(ns, es),
            (Self::Pow(a, b), Expr::Pow(x, y)) | (Self::Div(a, b), Expr::Div(x, y)) => {
                a.matches(x) && b.matches(y)
            }
            (Self::Rel(op, a, b), Expr::Rel(rel, x, y)) => {
                op == rel && a.matches(x) && b.matches(y)
            }
            _ => false,
        }
    }

    // Rebuild the exact stored shape, without canonicalizing or rounding.
    pub(super) fn materialize(&self) -> Expr {
        fn args(nodes: &[Root]) -> Vec<Expr> {
            nodes.iter().map(|n| n.materialize()).collect()
        }
        match self {
            Self::Leaf(v) => (**v).clone(),
            Self::Add(ns) => Expr::Add(args(ns)),
            Self::Mul(ns) => Expr::Mul(args(ns)),
            Self::Fun(f, ns) => Expr::Fun(f.clone(), args(ns)),
            Self::Pow(a, b) => Expr::Pow(Box::new(a.materialize()), Box::new(b.materialize())),
            Self::Div(a, b) => Expr::Div(Box::new(a.materialize()), Box::new(b.materialize())),
            Self::Rel(op, a, b) => {
                Expr::Rel(*op, Box::new(a.materialize()), Box::new(b.materialize()))
            }
        }
    }

    // Charge each shared subtree once, plus one unit per additional edge.
    pub(super) fn cost(&self, seen: &mut HashSet<*const Self>) -> usize {
        if !seen.insert(self) {
            return 1;
        }
        1 + match self {
            Self::Leaf(e) => payload(e),
            Self::Add(ns) | Self::Mul(ns) | Self::Fun(_, ns) => {
                let text = if let Self::Fun(f, _) = self {
                    f.len() / 32
                } else {
                    0
                };
                text + ns.iter().map(|n| n.cost(seen)).sum::<usize>()
            }
            Self::Pow(a, b) | Self::Div(a, b) | Self::Rel(_, a, b) => a.cost(seen) + b.cost(seen),
        }
    }
}

#[derive(Default)]
pub(super) struct Pool {
    index: HashMap<u64, Weak<Node>>,
}

impl Pool {
    pub(super) fn intern(&mut self, e: &Expr) -> Root {
        let mut h = DefaultHasher::new();
        e.hash(&mut h);
        let key = h.finish();
        if let Some(n) = self.index.get(&key).and_then(Weak::upgrade) {
            if n.matches(e) {
                return n;
            }
        }
        let mut children = |es: &[Expr]| es.iter().map(|a| self.intern(a)).collect();
        let node = Arc::new(match e {
            Expr::Add(es) => Node::Add(children(es)),
            Expr::Mul(es) => Node::Mul(children(es)),
            Expr::Fun(f, es) => Node::Fun(f.clone(), children(es)),
            Expr::Pow(a, b) => Node::Pow(self.intern(a), self.intern(b)),
            Expr::Div(a, b) => Node::Div(self.intern(a), self.intern(b)),
            Expr::Rel(op, a, b) => Node::Rel(*op, self.intern(a), self.intern(b)),
            Expr::Num(_) | Expr::Real(_) | Expr::Complex(_, _) | Expr::Sym(_) => {
                Node::Leaf(Box::new(e.clone()))
            }
        });
        // Dropping the lookup index never invalidates live roots.
        if self.index.len() >= 4096 {
            self.index.clear();
        }
        self.index.insert(key, Arc::downgrade(&node));
        node
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_roots_keep_one_shared_branch_until_the_last_drop() {
        let mut pool = Pool::default();
        let f = Expr::pow(Expr::sym("x"), Expr::num(2));
        let a = pool.intern(&Expr::Fun("sin".into(), vec![f.clone()]));
        let b = pool.intern(&Expr::Fun("cos".into(), vec![f.clone()]));
        let (Node::Fun(_, left), Node::Fun(_, right)) = (&*a, &*b) else {
            panic!()
        };
        assert!(Arc::ptr_eq(&left[0], &right[0]));
        let branch = Arc::downgrade(&left[0]);
        drop(a);
        assert!(branch.upgrade().unwrap().matches(&f));
        drop(b);
        assert!(branch.upgrade().is_none());
    }

    #[test]
    fn bounded_index_and_collisions_cannot_change_live_results() {
        let mut pool = Pool::default();
        let x = Expr::sym("x");
        let root = pool.intern(&x);
        let mut h = DefaultHasher::new();
        let y = Expr::sym("y");
        y.hash(&mut h);
        pool.index.insert(h.finish(), Arc::downgrade(&root));
        assert_eq!(pool.intern(&y).materialize(), y);
        for i in 0..5000 {
            pool.intern(&Expr::num(i));
        }
        assert!(pool.index.len() <= 4096);
        assert_eq!(root.materialize(), x);
    }
}
